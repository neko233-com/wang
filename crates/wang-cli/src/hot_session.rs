//! One explicit, owner-trusted stdio session. There is no package loader,
//! watcher, network server, or second execution owner here.
use std::fmt;
use std::io::{self, BufRead, Read, Write};
use std::marker::PhantomData;

use serde::{de, Deserialize, Deserializer};
use serde_json::{json, Value};
use wang_core::host::Host;
use wang_core::interp::verified::{Generation, PreparedSource, Scalar, TrustedSnapshot, VerifiedHotSession};
use wang_core::Diagnostic;

const FORMAT: &str = "wang-hot-session/1";
const MAX_FRAME: usize = 1024 * 1024; // includes LF (or CRLF)
const MAX_FRAMES: usize = 128;
const MAX_PARAMS: usize = 32;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Op {
    Open,
    Call,
    Prepare,
    Commit,
    Discard,
    Quit,
}

#[derive(Default)]
enum Field<T> {
    #[default]
    Missing,
    Present(T),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Field<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self::Present)
    }
}

// Read fields directly rather than buffering the whole request in a tagged
// enum's intermediate data model. Even rejected frames use bounded collectors.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    format: String,
    op: Op,
    #[serde(default)]
    snapshot: Field<Object<WireSnapshot>>,
    #[serde(default)]
    symbol: Field<String>,
    #[serde(default)]
    args: Field<Bounded<Object<Arg>, MAX_PARAMS>>,
    #[serde(default)]
    ticket: Field<u32>,
}

enum Frame {
    Open(WireSnapshot),
    Call { symbol: String, args: Bounded<Object<Arg>, MAX_PARAMS> },
    Prepare(WireSnapshot),
    Commit(u32),
    Discard(u32),
    Quit,
}

impl Request {
    fn frame(self) -> Option<Frame> {
        use Field::{Missing, Present};
        Some(match (self.op, self.snapshot, self.symbol, self.args, self.ticket) {
            (Op::Open, Present(Object(snapshot)), Missing, Missing, Missing) => Frame::Open(snapshot),
            (Op::Call, Missing, Present(symbol), Present(args), Missing) => Frame::Call { symbol, args },
            (Op::Prepare, Present(Object(snapshot)), Missing, Missing, Missing) => Frame::Prepare(snapshot),
            (Op::Commit, Missing, Missing, Missing, Present(ticket)) => Frame::Commit(ticket),
            (Op::Discard, Missing, Missing, Missing, Present(ticket)) => Frame::Discard(ticket),
            (Op::Quit, Missing, Missing, Missing, Missing) => Frame::Quit,
            _ => return None,
        })
    }
}

impl Frame {
    fn op(&self) -> &'static str {
        match self {
            Self::Open(_) => "open",
            Self::Call { .. } => "call",
            Self::Prepare(_) => "prepare",
            Self::Commit(_) => "commit",
            Self::Discard(_) => "discard",
            Self::Quit => "quit",
        }
    }
}

// Serde's derived structs can also accept sequences. The wire format accepts
// actual JSON objects for nested records as well as the envelope.
struct Object<T>(T);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Object<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Map<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> de::Visitor<'de> for Map<T> {
            type Value = Object<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a JSON object")
            }

            fn visit_map<A: de::MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                T::deserialize(de::value::MapAccessDeserializer::new(map)).map(Object)
            }
        }
        deserializer.deserialize_map(Map(PhantomData))
    }
}

// Bound live collection storage before deriving/deserializing all elements.
struct Bounded<T, const N: usize>(Vec<T>);

impl<'de, T: Deserialize<'de>, const N: usize> Deserialize<'de> for Bounded<T, N> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Sequence<T, const N: usize>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const N: usize> de::Visitor<'de> for Sequence<T, N> {
            type Value = Bounded<T, N>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "a JSON array with at most {N} elements")
            }

            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut values = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(N));
                while values.len() < N {
                    match seq.next_element()? {
                        Some(value) => values.push(value),
                        None => return Ok(Bounded(values)),
                    }
                }
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("too many hot session array elements"));
                }
                Ok(Bounded(values))
            }
        }
        deserializer.deserialize_seq(Sequence::<T, N>(PhantomData))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireSnapshot {
    manifest: String,
    files: Bounded<Object<WireFile>, 1024>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireFile {
    name: String,
    source: String,
}

impl WireSnapshot {
    fn trusted(self) -> Result<TrustedSnapshot, Failure> {
        let files = self.files.0.into_iter().map(|Object(f)| (f.name, f.source)).collect();
        TrustedSnapshot::new(self.manifest, files).map_err(Failure::Diagnostics)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Arg {
    kind: String,
    value: ArgValue,
}

enum ArgValue {
    Flag(bool),
    Text(String),
    OtherScalar,
}

impl<'de> Deserialize<'de> for ArgValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Atomic;
        impl<'de> de::Visitor<'de> for Atomic {
            type Value = ArgValue;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a scalar argument payload")
            }

            fn visit_bool<E: de::Error>(self, v: bool) -> Result<Self::Value, E> { Ok(ArgValue::Flag(v)) }
            fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> { Ok(ArgValue::Text(v.into())) }
            fn visit_string<E: de::Error>(self, v: String) -> Result<Self::Value, E> { Ok(ArgValue::Text(v)) }
            fn visit_u64<E: de::Error>(self, _: u64) -> Result<Self::Value, E> { Ok(ArgValue::OtherScalar) }
            fn visit_i64<E: de::Error>(self, _: i64) -> Result<Self::Value, E> { Ok(ArgValue::OtherScalar) }
            fn visit_f64<E: de::Error>(self, _: f64) -> Result<Self::Value, E> { Ok(ArgValue::OtherScalar) }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> { Ok(ArgValue::OtherScalar) }
        }
        deserializer.deserialize_any(Atomic)
    }
}

impl Arg {
    fn scalar(self) -> Result<Scalar, Failure> {
        let arg = || Failure::Code("E_SESSION_ARGUMENT");
        match (self.kind.as_str(), self.value) {
            ("bool", ArgValue::Flag(v)) => Ok(Scalar::Bool(v)),
            ("i64", ArgValue::Text(s)) if s.len() <= 20 => {
                let i = s.parse::<i64>().map_err(|_| arg())?;
                if i.to_string() != s {
                    return Err(arg());
                }
                Ok(Scalar::I64(i))
            }
            _ => Err(arg()),
        }
    }
}

// The checked graph rejects all ambient capabilities. Also remove Host's
// default stdio and process reads; VM diagnostics go through the reply only.
struct PreviewHost;

impl Host for PreviewHost {
    fn print(&mut self, _text: &str) {}
    fn eprint(&mut self, _text: &str) {}
    fn now_ms(&mut self) -> i64 { 0 }
    fn sleep_ms(&mut self, _ms: u64) {}
    fn read_line(&mut self) -> Option<String> { None }
    fn args(&self) -> Vec<String> { Vec::new() }
    fn env(&self, _key: &str) -> Option<String> { None }
}

type Session = VerifiedHotSession<PreviewHost>;

#[derive(Default)]
struct Worker {
    session: Option<Session>,
    pending: Option<(u32, PreparedSource)>,
    last_ticket: u32,
}

enum Failure {
    Code(&'static str),
    Diagnostics(Vec<Diagnostic>),
}

fn bounded(text: &str, max_bytes: usize) -> &str {
    let mut end = max_bytes.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

impl Failure {
    fn reply(self) -> Value {
        match self {
            Self::Code(code) => json!({"ok":false, "code":code}),
            Self::Diagnostics(diags) => {
                let omitted = diags.len().saturating_sub(16);
                let rows: Vec<_> = diags.into_iter().take(16).map(|d| {
                    let file = d.file.as_ref().map(|f| f.display_path());
                    json!({
                        "code":d.code.as_deref(),
                        "message":bounded(&d.message, 1024),
                        "file":file.as_deref().map(|path| bounded(path, 1024)),
                        "span":file.as_ref().and(d.span).map(|s| json!({"start":s.start, "end":s.end})),
                    })
                }).collect();
                json!({"ok":false, "diagnostics":rows, "omitted":omitted})
            }
        }
    }
}

fn generation(g: Generation) -> Value {
    let revision = g.revision.into_iter().map(|b| format!("{b:02x}")).collect::<String>();
    json!({"number":g.number, "revision":revision})
}

fn installed(session: &Session) -> Value {
    json!({
        "ok":true,
        "generation":generation(session.generation()),
        "symbols":session.symbols().collect::<Vec<_>>(),
    })
}

fn result_scalar(value: Option<Scalar>) -> Result<Value, Failure> {
    Ok(match value {
        None => Value::Null,
        Some(Scalar::Bool(v)) => json!({"kind":"bool", "value":v}),
        Some(Scalar::I64(v)) => json!({"kind":"i64", "value":v.to_string()}),
        // Preview intake rejects every other return channel before execution.
        _ => return Err(Failure::Code("E_SESSION_RESULT")),
    })
}

impl Worker {
    fn session(&mut self) -> Result<&mut Session, Failure> {
        self.session.as_mut().ok_or(Failure::Code("E_HOT_SESSION_NOT_OPEN"))
    }

    fn take_pending(&mut self, ticket: u32) -> Result<PreparedSource, Failure> {
        if !self.pending.as_ref().is_some_and(|(held, _)| *held == ticket) {
            return Err(Failure::Code("E_HOT_SESSION_TICKET"));
        }
        Ok(self.pending.take().expect("matching pending proposal").1)
    }

    fn respond(&mut self, frame: Frame) -> Result<Value, Failure> {
        match frame {
            Frame::Open(snapshot) => {
                if self.session.is_some() {
                    return Err(Failure::Code("E_HOT_SESSION_ALREADY_OPEN"));
                }
                let session = Session::open_preview_worker(PreviewHost, snapshot.trusted()?)
                    .map_err(Failure::Diagnostics)?;
                let reply = installed(&session);
                self.session = Some(session);
                Ok(reply)
            }
            Frame::Call { symbol, args } => {
                let session = self.session()?;
                let args = args.0.into_iter().map(|Object(arg)| arg.scalar()).collect::<Result<Vec<_>, _>>()?;
                let result = session.call(&symbol, args).map_err(Failure::Diagnostics)?;
                Ok(json!({"ok":true, "generation":generation(session.generation()),
                    "value":result_scalar(result)?}))
            }
            Frame::Prepare(snapshot) => {
                if self.pending.is_some() {
                    return Err(Failure::Code("E_HOT_SESSION_PENDING"));
                }
                let prepared = self.session()?.prepare(snapshot.trusted()?)
                    .map_err(Failure::Diagnostics)?;
                self.last_ticket = self.last_ticket.checked_add(1)
                    .ok_or(Failure::Code("E_HOT_SESSION_LIMIT"))?;
                self.pending = Some((self.last_ticket, prepared));
                Ok(json!({"ok":true, "ticket":self.last_ticket}))
            }
            Frame::Commit(ticket) => {
                let prepared = self.take_pending(ticket)?;
                let session = self.session()?;
                session.commit(prepared).map_err(Failure::Diagnostics)?;
                Ok(installed(session))
            }
            Frame::Discard(ticket) => {
                drop(self.take_pending(ticket)?);
                Ok(json!({"ok":true}))
            }
            Frame::Quit => Ok(json!({"ok":true})),
        }
    }
}

fn send(output: &mut impl Write, value: Value) -> io::Result<()> {
    writeln!(output, "{value}")?;
    output.flush()
}

fn refuse(output: &mut impl Write, code: &str) -> io::Result<i32> {
    send(output, json!({"format":FORMAT, "ok":false, "code":code}))?;
    Ok(2)
}

pub(crate) fn serve(mut input: impl BufRead, mut output: impl Write) -> io::Result<i32> {
    let mut worker = Worker::default();
    let mut line = Vec::with_capacity(MAX_FRAME);
    for count in 0..=MAX_FRAMES {
        line.clear();
        let size = input.by_ref().take(MAX_FRAME as u64).read_until(b'\n', &mut line)?;
        if size == 0 {
            return Ok(0);
        }
        if count == MAX_FRAMES {
            return refuse(&mut output, "E_HOT_SESSION_LIMIT");
        }
        if line.last() != Some(&b'\n') || line.iter().find(|b| !b.is_ascii_whitespace()) != Some(&b'{') {
            return refuse(&mut output, "E_HOT_SESSION_FRAME");
        }
        let Ok(request) = serde_json::from_slice::<Request>(&line) else {
            return refuse(&mut output, "E_HOT_SESSION_FRAME");
        };
        if request.format != FORMAT {
            return refuse(&mut output, "E_HOT_SESSION_VERSION");
        }
        let Some(frame) = request.frame() else {
            return refuse(&mut output, "E_HOT_SESSION_FRAME");
        };
        let op = frame.op();
        let mut reply = worker.respond(frame).unwrap_or_else(Failure::reply);
        reply["format"] = json!(FORMAT);
        reply["op"] = json!(op);
        send(&mut output, reply)?;
        if op == "quit" {
            return Ok(0);
        }
    }
    unreachable!("the first extra frame is refused")
}

pub(crate) fn run(trusted_stdio: bool) -> i32 {
    if !trusted_stdio {
        eprintln!("wang hot-session requires --trusted-stdio for owner-trusted source");
        return 2;
    }
    match serve(io::stdin().lock(), io::stdout().lock()) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("hot session I/O failed: {error}");
            2
        }
    }
}
