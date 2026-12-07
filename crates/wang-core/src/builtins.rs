use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::host::Host;
use crate::interp::{RuntimeError, SendValue, Vm};
use crate::logging::{self, Level};
use crate::source::Span;
use crate::value::{values_equal, FnValue, Obj, Value};
use base64::Engine as _;
use flate2::write::{GzDecoder, GzEncoder, ZlibDecoder, ZlibEncoder};
use flate2::Compression;
use hmac::{Hmac, Mac};
use serde_json::{Map as JsonMap, Value as JsonValue};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha512};

type R<T> = Result<T, RuntimeError>;

fn err(module: usize, span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(module, span, message)
}

/// Shared channel state. Payloads are converted to `SendValue` so a channel can
/// carry values between scheduler workers without sharing `Rc` heaps.
struct ChannelState {
    queue: VecDeque<SendValue>,
    capacity: usize,
    closed: bool,
}

struct ChannelSlot {
    state: Mutex<ChannelState>,
    ready: Condvar,
}

fn channel_table() -> &'static Mutex<HashMap<i64, Arc<ChannelSlot>>> {
    static TABLE: OnceLock<Mutex<HashMap<i64, Arc<ChannelSlot>>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn channel_waker() -> &'static (Mutex<()>, Condvar) {
    static WAKE: OnceLock<(Mutex<()>, Condvar)> = OnceLock::new();
    WAKE.get_or_init(|| (Mutex::new(()), Condvar::new()))
}

fn next_channel_id() -> i64 {
    static NEXT: AtomicI64 = AtomicI64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn channel_slot(id: i64) -> Option<Arc<ChannelSlot>> {
    channel_table()
        .lock()
        .expect("channel table poisoned")
        .get(&id)
        .cloned()
}

fn handle_id(value: &Value, expected: &str) -> Option<i64> {
    let Value::Obj(object) = value else {
        return None;
    };
    let object = object.borrow();
    if object.name != expected {
        return None;
    }
    object.fields.iter().find_map(|(name, value)| {
        if name != "id" {
            return None;
        }
        match value {
            Value::Int(id) => Some(*id),
            _ => None,
        }
    })
}

fn handle_object(name: &str, id: i64, capacity: i64) -> Value {
    Value::obj(crate::value::Obj {
        key: name.to_string(),
        name: name.to_string(),
        fields: vec![
            ("id".to_string(), Value::Int(id)),
            ("capacity".to_string(), Value::Int(capacity)),
        ],
    })
}

fn wake_channel_waiters() {
    let (lock, cv) = channel_waker();
    let _guard = lock.lock().expect("channel waker poisoned");
    cv.notify_all();
}

fn wait_channel_change() {
    let (lock, cv) = channel_waker();
    let guard = lock.lock().expect("channel waker poisoned");
    let _ = cv.wait_timeout(guard, std::time::Duration::from_millis(2));
}

fn channel_send_value<H: Host>(
    vm: &mut Vm<H>,
    module: usize,
    span: Span,
    id: i64,
    value: Value,
) -> R<()> {
    let slot = channel_slot(id)
        .ok_or_else(|| err(module, span, format!("unknown channel id {id}")))?;
    let payload = SendValue::from_value(&value)
        .map_err(|message| err(module, span, message))?;
    let mut state = slot.state.lock().expect("channel poisoned");
    if state.closed {
        return Err(err(module, span, "channel is closed for send"));
    }
    let capacity = state.capacity.max(1);
    while state.queue.len() >= capacity && !state.closed {
        if vm.is_cancelled() {
            return Err(err(module, span, "coroutine cancelled"));
        }
        let (next, _) = slot
            .ready
            .wait_timeout(state, std::time::Duration::from_millis(5))
            .expect("channel poisoned");
        state = next;
    }
    if state.closed {
        return Err(err(module, span, "channel is closed for send"));
    }
    state.queue.push_back(payload);
    drop(state);
    slot.ready.notify_all();
    wake_channel_waiters();
    Ok(())
}

fn channel_try_recv_value(id: i64) -> Option<SendValue> {
    let slot = channel_slot(id)?;
    let mut state = slot.state.lock().expect("channel poisoned");
    let value = state.queue.pop_front();
    if value.is_some() {
        drop(state);
        slot.ready.notify_all();
        wake_channel_waiters();
    }
    value
}

fn channel_recv_value<H: Host>(
    vm: &mut Vm<H>,
    module: usize,
    span: Span,
    id: i64,
) -> R<Value> {
    let slot = channel_slot(id)
        .ok_or_else(|| err(module, span, format!("unknown channel id {id}")))?;
    loop {
        vm.check_cancelled(module, span)?;
        {
            let mut state = slot.state.lock().expect("channel poisoned");
            if let Some(value) = state.queue.pop_front() {
                drop(state);
                slot.ready.notify_all();
                wake_channel_waiters();
                return Ok(value.into_value());
            }
            if state.closed {
                return Err(err(module, span, "channel is closed for receive"));
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            // The WebAssembly runtime is single-threaded. Let queued
            // coroutines run; if none of them can produce a value, fail
            // instead of freezing the browser tab.
            vm.drain_coroutines();
            if let Some(value) = channel_try_recv_value(id) {
                return Ok(value.into_value());
            }
            {
                let state = slot.state.lock().expect("channel poisoned");
                if state.closed {
                    return Err(err(module, span, "channel is closed for receive"));
                }
            }
            return Err(err(
                module,
                span,
                "channel receive would block on the single-threaded WebAssembly runtime",
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let state = slot.state.lock().expect("channel poisoned");
            let _ = slot
                .ready
                .wait_timeout(state, std::time::Duration::from_millis(5))
                .expect("channel poisoned");
        }
    }
}

fn channel_close(module: usize, span: Span, id: i64) -> R<()> {
    let slot = channel_slot(id)
        .ok_or_else(|| err(module, span, format!("unknown channel id {id}")))?;
    let mut state = slot.state.lock().expect("channel poisoned");
    state.closed = true;
    drop(state);
    slot.ready.notify_all();
    wake_channel_waiters();
    Ok(())
}

fn channel_len(id: i64) -> Option<usize> {
    let slot = channel_slot(id)?;
    let state = slot.state.lock().expect("channel poisoned");
    Some(state.queue.len())
}

fn channel_is_closed(id: i64) -> Option<bool> {
    let slot = channel_slot(id)?;
    let state = slot.state.lock().expect("channel poisoned");
    Some(state.closed)
}

fn channel_ready(id: i64) -> Option<bool> {
    let slot = channel_slot(id)?;
    let state = slot.state.lock().expect("channel poisoned");
    Some(!state.queue.is_empty() || state.closed)
}

fn channel_capacity(id: i64) -> Option<usize> {
    let slot = channel_slot(id)?;
    let state = slot.state.lock().expect("channel poisoned");
    Some(state.capacity)
}

/// State of one launched task. The cancellation flag is shared with the worker
/// VM so `cancel()` can interrupt at the next cooperative checkpoint.
pub(crate) struct TaskSlot {
    done: Mutex<bool>,
    finished: Condvar,
    flag: Arc<AtomicBool>,
}

fn task_table() -> &'static Mutex<HashMap<i64, Arc<TaskSlot>>> {
    static TABLE: OnceLock<Mutex<HashMap<i64, Arc<TaskSlot>>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn next_task_id() -> i64 {
    static NEXT: AtomicI64 = AtomicI64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

fn token_table() -> &'static Mutex<HashMap<i64, Arc<AtomicBool>>> {
    static TABLE: OnceLock<Mutex<HashMap<i64, Arc<AtomicBool>>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn create_task_state(flag: Option<Arc<AtomicBool>>) -> (i64, Arc<AtomicBool>) {
    let id = next_task_id();
    let flag = flag.unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
    let slot = Arc::new(TaskSlot {
        done: Mutex::new(false),
        finished: Condvar::new(),
        flag: flag.clone(),
    });
    task_table()
        .lock()
        .expect("task table poisoned")
        .insert(id, slot);
    (id, flag)
}

pub(crate) fn task_finish(id: i64) {
    if let Some(slot) = task_table()
        .lock()
        .expect("task table poisoned")
        .get(&id)
        .cloned()
    {
        let mut done = slot.done.lock().expect("task state poisoned");
        if !*done {
            *done = true;
            drop(done);
            slot.finished.notify_all();
        }
    }
}

fn task_slot(id: i64, module: usize, span: Span) -> R<Arc<TaskSlot>> {
    task_table()
        .lock()
        .expect("task table poisoned")
        .get(&id)
        .cloned()
        .ok_or_else(|| err(module, span, format!("unknown task id {id}")))
}

fn task_is_done(id: i64) -> bool {
    task_table()
        .lock()
        .expect("task table poisoned")
        .get(&id)
        .map(|slot| *slot.done.lock().expect("task state poisoned"))
        .unwrap_or(true)
}

fn task_is_cancelled(id: i64) -> bool {
    task_table()
        .lock()
        .expect("task table poisoned")
        .get(&id)
        .map(|slot| slot.flag.load(Ordering::Relaxed))
        .unwrap_or(true)
}

fn task_cancel(id: i64) -> bool {
    let slot = task_table()
        .lock()
        .expect("task table poisoned")
        .get(&id)
        .cloned();
    match slot {
        Some(slot) if !*slot.done.lock().expect("task state poisoned") => {
            slot.flag.store(true, Ordering::SeqCst);
            true
        }
        _ => false,
    }
}

fn task_join<H: Host>(vm: &mut Vm<H>, id: i64, module: usize, span: Span) -> R<bool> {
    let slot = task_slot(id, module, span)?;
    #[cfg(target_arch = "wasm32")]
    {
        vm.drain_coroutines();
        let done = *slot.done.lock().expect("task state poisoned");
        if !done {
            return Err(err(
                module,
                span,
                "task.join would block on the single-threaded WebAssembly runtime",
            ));
        }
        return Ok(!slot.flag.load(Ordering::Relaxed));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        vm.grow_scheduler();
        let mut done = slot.done.lock().expect("task state poisoned");
        while !*done {
            done = slot.finished.wait(done).expect("task state poisoned");
        }
        Ok(!slot.flag.load(Ordering::Relaxed))
    }
}

pub(crate) fn task_object(id: i64) -> Value {
    Value::obj(Obj {
        key: "Task".to_string(),
        name: "Task".to_string(),
        fields: vec![("id".to_string(), Value::Int(id))],
    })
}

pub(crate) fn token_flag_value(value: &Value) -> Option<Arc<AtomicBool>> {
    let id = handle_id(value, "CancellationToken")?;
    token_table()
        .lock()
        .expect("token table poisoned")
        .get(&id)
        .cloned()
}

fn token_object(id: i64) -> Value {
    Value::obj(Obj {
        key: "CancellationToken".to_string(),
        name: "CancellationToken".to_string(),
        fields: vec![("id".to_string(), Value::Int(id))],
    })
}

fn token_flag(id: i64, module: usize, span: Span) -> R<Arc<AtomicBool>> {
    token_table()
        .lock()
        .expect("token table poisoned")
        .get(&id)
        .cloned()
        .ok_or_else(|| err(module, span, format!("unknown cancellation token id {id}")))
}

fn call_task_method<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    receiver: &Value,
    module: usize,
    span: Span,
) -> R<Value> {
    let id = handle_id(receiver, "Task")
        .ok_or_else(|| err(module, span, "expected a Task receiver"))?;
    match name {
        "cancel" => Ok(Value::Bool(task_cancel(id))),
        "join" | "await" => Ok(Value::Bool(task_join(vm, id, module, span)?)),
        "isDone" => Ok(Value::Bool(task_is_done(id))),
        "isCompleted" => Ok(Value::Bool(task_is_done(id) && !task_is_cancelled(id))),
        "isCancelled" => Ok(Value::Bool(task_is_cancelled(id))),
        _ => Err(err(module, span, format!("Task has no method `{name}`"))),
    }
}

fn call_token_method(
    name: &str,
    receiver: &Value,
    module: usize,
    span: Span,
) -> R<Value> {
    let id = handle_id(receiver, "CancellationToken")
        .ok_or_else(|| err(module, span, "expected a CancellationToken receiver"))?;
    let flag = token_flag(id, module, span)?;
    match name {
        "cancel" => {
            flag.store(true, Ordering::SeqCst);
            Ok(Value::Void)
        }
        "isCancelled" => Ok(Value::Bool(flag.load(Ordering::Relaxed))),
        "throwIfCancelled" => {
            if flag.load(Ordering::Relaxed) {
                Err(err(module, span, "cancellation token was cancelled"))
            } else {
                Ok(Value::Void)
            }
        }
        _ => Err(err(
            module,
            span,
            format!("CancellationToken has no method `{name}`"),
        )),
    }
}

fn new_token() -> Value {
    let id = next_task_id();
    token_table()
        .lock()
        .expect("token table poisoned")
        .insert(id, Arc::new(AtomicBool::new(false)));
    token_object(id)
}

fn call_channel_method<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    receiver: Value,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    let id = handle_id(&receiver, "Channel")
        .ok_or_else(|| err(module, span, "expected a Channel receiver"))?;
    match name {
        "send" | "sendBlocking" => {
            let value = arg(&args, 0, module, span)?.clone();
            channel_send_value(vm, module, span, id, value)?;
            Ok(Value::Void)
        }
        "trySend" => {
            let value = arg(&args, 0, module, span)?.clone();
            match channel_send_value(vm, module, span, id, value) {
                Ok(()) => Ok(Value::Bool(true)),
                Err(_) => Ok(Value::Bool(false)),
            }
        }
        "receive" | "recv" => channel_recv_value(vm, module, span, id),
        "tryReceive" | "tryRecv" => {
            Ok(channel_try_recv_value(id)
                .map(SendValue::into_value)
                .unwrap_or(Value::Void))
        }
        "receiveOr" => {
            let fallback = arg(&args, 0, module, span)?.clone();
            Ok(channel_try_recv_value(id)
                .map(SendValue::into_value)
                .unwrap_or(fallback))
        }
        "close" => {
            channel_close(module, span, id)?;
            Ok(Value::Void)
        }
        "isClosed" | "isClosedForSend" | "isClosedForReceive" => Ok(Value::Bool(
            channel_is_closed(id)
                .ok_or_else(|| err(module, span, format!("unknown channel id {id}")))?,
        )),
        "len" | "size" => Ok(Value::Int(
            channel_len(id)
                .ok_or_else(|| err(module, span, format!("unknown channel id {id}")))?
                as i64,
        )),
        "capacity" => Ok(Value::Int(
            channel_capacity(id)
                .ok_or_else(|| err(module, span, format!("unknown channel id {id}")))?
                as i64,
        )),
        _ => Err(err(module, span, format!("Channel has no method `{name}`"))),
    }
}

fn channel_create(capacity: i64) -> Value {
    let id = next_channel_id();
    let slot = Arc::new(ChannelSlot {
        state: Mutex::new(ChannelState {
            queue: VecDeque::new(),
            capacity: capacity.max(1) as usize,
            closed: false,
        }),
        ready: Condvar::new(),
    });
    channel_table()
        .lock()
        .expect("channel table poisoned")
        .insert(id, slot);
    handle_object("Channel", id, capacity.max(1))
}

fn channel_select<H: Host>(
    vm: &mut Vm<H>,
    value: &Value,
    module: usize,
    span: Span,
) -> R<Value> {
    let _ = &vm;
    let Value::Array(items) = value else {
        return Err(err(module, span, "channel.select expects an array of channels"));
    };
    let ids: Vec<i64> = items
        .borrow()
        .iter()
        .map(|item| {
            handle_id(item, "Channel")
                .ok_or_else(|| err(module, span, "channel.select expects channels"))
        })
        .collect::<Result<_, _>>()?;
    if ids.is_empty() {
        return Err(err(module, span, "channel.select needs at least one channel"));
    }
    loop {
        for (index, id) in ids.iter().enumerate() {
            if channel_ready(*id).unwrap_or(false) {
                return Ok(Value::Int(index as i64));
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            vm.drain_coroutines();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            wait_channel_change();
        }
    }
}

/// Zero value for a declared field type, used by `reflect.new`.
fn default_value_of(ty: &crate::types::Type) -> Value {
    use crate::types::Type;
    match ty {
        Type::Bool => Value::Bool(false),
        Type::Int(_) | Type::UInt(_) | Type::LitInt(_) => Value::Int(0),
        Type::Float(_) | Type::LitFloat(_) => Value::Float(0.0),
        Type::Str => Value::str(""),
        Type::Json => Value::json(JsonValue::Null),
        Type::Array(_) => Value::array(Vec::new()),
        Type::List(_) => Value::list(Vec::new()),
        Type::Map(_, _) => Value::map(Vec::new()),
        Type::Set(_) => Value::set(Vec::new()),
        Type::Queue(_) => Value::queue(std::collections::VecDeque::new()),
        Type::ReadOnlyList(_) => Value::list(Vec::new()),
        Type::ReadOnlyMap(_, _) => Value::map(Vec::new()),
        Type::ReadOnlySet(_) => Value::set(Vec::new()),
        _ => Value::Void,
    }
}

#[cfg(not(target_arch = "wasm32"))]
thread_local! {
    static WORKER_ID: std::cell::Cell<i64> = const { std::cell::Cell::new(1) };
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn set_worker_thread_id(id: i64) {
    WORKER_ID.with(|slot| slot.set(id));
}

#[cfg(not(target_arch = "wasm32"))]
fn thread_id() -> i64 {
    WORKER_ID.with(|slot| slot.get())
}

#[cfg(target_arch = "wasm32")]
fn thread_id() -> i64 {
    0
}

fn emit_log<H: Host>(vm: &mut Vm<H>, level: Level, line: &str) {
    if line.is_empty() {
        return;
    }
    if level >= Level::Warn {
        vm.host().eprint(line);
    } else {
        vm.host().print(line);
    }
}

fn uuid_string<H: Host>(vm: &mut Vm<H>, v7: bool) -> String {
    let mut bytes = [0u8; 16];
    for chunk in bytes.chunks_mut(8) {
        let value = vm.random_u64().to_le_bytes();
        chunk.copy_from_slice(&value);
    }
    if v7 {
        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let stamp = millis.to_be_bytes();
        bytes[..6].copy_from_slice(&stamp[2..]);
        bytes[6] = (bytes[6] & 0x0f) | 0x70;
    } else {
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
    }
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let text = hex::encode(bytes);
    format!(
        "{}-{}-{}-{}-{}",
        &text[..8],
        &text[8..12],
        &text[12..16],
        &text[16..20],
        &text[20..]
    )
}

fn arg(args: &[Value], index: usize, module: usize, span: Span) -> R<Value> {
    args.get(index)
        .cloned()
        .ok_or_else(|| err(module, span, format!("missing argument #{}", index + 1)))
}

fn as_str(value: &Value, module: usize, span: Span) -> R<String> {
    match value {
        Value::Str(s) => Ok(s.to_string()),
        other => Err(err(
            module,
            span,
            format!("expected `string`, found `{}`", other.type_name()),
        )),
    }
}

fn as_i64(value: &Value, module: usize, span: Span) -> R<i64> {
    value.as_i64().ok_or_else(|| {
        err(
            module,
            span,
            format!("expected an integer, found `{}`", value.type_name()),
        )
    })
}

fn hmac_sha256_bytes(key: &[u8], message: &[u8]) -> Result<Vec<u8>, String> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).map_err(|e| e.to_string())?;
    mac.update(message);
    Ok(mac.finalize().into_bytes().to_vec())
}

fn pbkdf2_sha256_hex(password: &[u8], salt: &[u8], iterations: u32) -> Result<String, String> {
    if iterations == 0 {
        return Err("iterations must be greater than zero".to_string());
    }
    let mut block_salt = salt.to_vec();
    block_salt.extend_from_slice(&1u32.to_be_bytes());
    let mut u = hmac_sha256_bytes(password, &block_salt)?;
    let mut out = u.clone();
    for _ in 1..iterations {
        u = hmac_sha256_bytes(password, &u)?;
        for (slot, byte) in out.iter_mut().zip(u.iter()) {
            *slot ^= *byte;
        }
    }
    Ok(hex::encode(out))
}

fn http_request_line(request: &str) -> (&str, &str) {
    let line = request.lines().next().unwrap_or_default();
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let target = parts.next().unwrap_or_default();
    (method, target)
}

fn http_request_method(request: &str) -> String {
    http_request_line(request).0.to_string()
}

fn http_request_path(request: &str) -> String {
    http_request_line(request)
        .1
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .to_string()
}

fn http_request_query(request: &str) -> String {
    let target = http_request_line(request).1;
    target
        .split_once('?')
        .map(|(_, query)| query.split('#').next().unwrap_or_default().to_string())
        .unwrap_or_default()
}

fn http_request_header(request: &str, name: &str) -> String {
    let wanted = name.to_ascii_lowercase();
    for line in request.lines().skip(1) {
        if line.is_empty() {
            break;
        }
        if let Some((key, value)) = line.split_once(':') {
            if key.trim().eq_ignore_ascii_case(&wanted) {
                return value.trim().to_string();
            }
        }
    }
    String::new()
}

fn http_response_text(status: i64, content_type: &str, body: &str) -> String {
    let reason = match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        409 => "Conflict",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "OK",
    };
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn as_f64(value: &Value, module: usize, span: Span) -> R<f64> {
    value.as_f64().ok_or_else(|| {
        err(
            module,
            span,
            format!("expected a number, found `{}`", value.type_name()),
        )
    })
}

fn as_bool(value: &Value, module: usize, span: Span) -> R<bool> {
    match value {
        Value::Bool(b) => Ok(*b),
        other => Err(err(
            module,
            span,
            format!("expected `bool`, found `{}`", other.type_name()),
        )),
    }
}

fn as_fn(value: &Value, module: usize, span: Span) -> R<Rc<FnValue>> {
    match value {
        Value::Fn(f) => Ok(f.clone()),
        other => Err(err(
            module,
            span,
            format!(
                "expected a function reference, found `{}`",
                other.type_name()
            ),
        )),
    }
}

fn call_fn_bool<H: Host>(vm: &mut Vm<H>, f: &FnValue, args: Vec<Value>, span: Span) -> R<bool> {
    let value = vm.call_function(f.module, &f.name, args, span)?;
    as_bool(&value, f.module, span)
}

fn as_json(value: &Value, module: usize, span: Span) -> R<Rc<RefCell<JsonValue>>> {
    match value {
        Value::Json(v) => Ok(v.clone()),
        other => Err(err(
            module,
            span,
            format!("expected `json`, found `{}`", other.type_name()),
        )),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn serve_http<H: Host>(
    vm: &mut Vm<H>,
    port: u16,
    handler: &str,
    module: usize,
    span: Span,
) -> R<Value> {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind(("0.0.0.0", port)).map_err(|e| {
        err(
            module,
            span,
            format!("http.serve: cannot bind port {}: {}", port, e),
        )
    })?;
    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(stream) => stream,
            Err(_) => continue,
        };
        let mut raw = Vec::new();
        let mut buf = [0u8; 4096];
        let header_end = loop {
            match stream.read(&mut buf) {
                Ok(0) => break None,
                Ok(n) => {
                    raw.extend_from_slice(&buf[..n]);
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        break Some(pos + 4);
                    }
                    if raw.len() > 1024 * 1024 {
                        break None;
                    }
                }
                Err(_) => break None,
            }
        };
        let Some(header_end) = header_end else {
            continue;
        };
        let header_text = String::from_utf8_lossy(&raw[..header_end]).to_string();
        let content_length = header_text
            .lines()
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                if key.eq_ignore_ascii_case("content-length") {
                    value.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0);
        let mut body = raw[header_end..].to_vec();
        while body.len() < content_length {
            match stream.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => body.extend_from_slice(&buf[..n]),
                Err(_) => break,
            }
        }
        body.truncate(content_length);
        let request = format!("{}{}", header_text, String::from_utf8_lossy(&body));
        let response = match vm.run_function(module, handler, vec![Value::str(request)]) {
            Ok(value) => value.display(),
            Err(diagnostics) => {
                let message = diagnostics
                    .iter()
                    .map(|d| d.message.as_str())
                    .collect::<Vec<_>>()
                    .join("; ");
                format!("HTTP/1.1 500 Internal Server Error\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{}", message)
            }
        };
        let response = if response.starts_with("HTTP/") {
            response
        } else {
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\n\r\n{}",
                response.len(),
                response
            )
        };
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.flush();
    }
    Ok(Value::Void)
}

pub fn call_builtin<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> Result<Value, RuntimeError> {
    match name {
        "io.print" | "io.println" | "io.eprintln" => {
            let value = arg(&args, 0, module, span)?;
            let mut text = value.display();
            if name != "io.print" {
                text.push('\n');
            }
            if name == "io.eprintln" {
                vm.host().eprint(&text);
            } else {
                vm.host().print(&text);
            }
            Ok(Value::Void)
        }
        "io.read_line" => Ok(Value::str(vm.host().read_line().unwrap_or_default())),
        "io.flush" => Ok(Value::Void),
        "math.abs" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.abs(),
        )),
        "math.sqrt" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.sqrt(),
        )),
        "math.floor" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.floor(),
        )),
        "math.ceil" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.ceil(),
        )),
        "math.round" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.round(),
        )),
        "math.sin" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.sin(),
        )),
        "math.cos" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.cos(),
        )),
        "math.tan" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.tan(),
        )),
        "math.log" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.ln(),
        )),
        "math.exp" => Ok(Value::Float(
            as_f64(&arg(&args, 0, module, span)?, module, span)?.exp(),
        )),
        "math.atan2" => {
            let a = as_f64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_f64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Float(a.atan2(b)))
        }
        "math.pow" => {
            let a = as_f64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_f64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Float(a.powf(b)))
        }
        "math.min" => {
            let a = as_f64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_f64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Float(a.min(b)))
        }
        "math.max" => {
            let a = as_f64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_f64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Float(a.max(b)))
        }
        "math.iabs" => Ok(Value::Int(
            as_i64(&arg(&args, 0, module, span)?, module, span)?.wrapping_abs(),
        )),
        "math.imin" => {
            let a = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_i64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Int(a.min(b)))
        }
        "math.imax" => {
            let a = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let b = as_i64(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::Int(a.max(b)))
        }
        "math.pi" => Ok(Value::Float(std::f64::consts::PI)),
        "math.random" => Ok(Value::Float(vm.random_f64())),
        "time.now_ms" => Ok(Value::Int(vm.host().now_ms())),
        "time.sleep_ms" => {
            let ms = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            // The browser VM has no blocking sleep. Use the call as a
            // cooperative yield point for deferred `go` tasks instead.
            #[cfg(target_arch = "wasm32")]
            vm.drain_coroutines();
            vm.host().sleep_ms(ms.max(0) as u64);
            Ok(Value::Void)
        }
        "thread.id" => Ok(Value::Int(thread_id())),
        "thread.available_parallelism" => Ok(Value::Int(vm.available_parallelism() as i64)),
        "thread.yield_now" => {
            #[cfg(target_arch = "wasm32")]
            vm.drain_coroutines();
            #[cfg(not(target_arch = "wasm32"))]
            std::thread::yield_now();
            Ok(Value::Void)
        }
        "channel.create" | "channel.buffered" => {
            let capacity = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            Ok(channel_create(capacity))
        }
        "channel.rendezvous" => {
            let capacity = args
                .first()
                .map(|value| as_i64(value, module, span))
                .transpose()?
                .unwrap_or(0);
            Ok(channel_create(capacity))
        }
        "channel.unlimited" => Ok(channel_create(1_000_000)),
        "channel.select" => {
            let channels = arg(&args, 0, module, span)?;
            channel_select(vm, &channels, module, span)
        }
        "task.launch" => {
            let function = arg(&args, 0, module, span)?;
            let rest = args.iter().skip(1).cloned().collect();
            vm.launch_task(module, function, rest, None, span)
        }
        "task.launch_with" => {
            let token = arg(&args, 0, module, span)?;
            let function = arg(&args, 1, module, span)?;
            let rest = args.iter().skip(2).cloned().collect();
            vm.launch_task(module, function, rest, Some(token), span)
        }
        "task.cancel" => call_task_method(vm, "cancel", &arg(&args, 0, module, span)?, module, span),
        "task.join" => call_task_method(vm, "join", &arg(&args, 0, module, span)?, module, span),
        "task.is_done" => {
            call_task_method(vm, "isDone", &arg(&args, 0, module, span)?, module, span)
        }
        "task.is_cancelled" => {
            call_task_method(vm, "isCancelled", &arg(&args, 0, module, span)?, module, span)
        }
        "cancel.token" | "cancellation.token" => Ok(new_token()),
        "cancel.cancel" | "cancellation.cancel" => {
            call_token_method("cancel", &arg(&args, 0, module, span)?, module, span)
        }
        "cancel.is_cancelled" | "cancellation.is_cancelled" => {
            call_token_method("isCancelled", &arg(&args, 0, module, span)?, module, span)
        }
        "random.int" => {
            let min = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let max = as_i64(&arg(&args, 1, module, span)?, module, span)?;
            if max <= min {
                return Ok(Value::Int(min));
            }
            let range = (max - min) as u64;
            Ok(Value::Int(min + (vm.random_u64() % range) as i64))
        }
        "random.float" => Ok(Value::Float(vm.random_f64())),
        "len" => {
            let value = arg(&args, 0, module, span)?;
            match value {
                Value::Str(s) => Ok(Value::Int(s.chars().count() as i64)),
                Value::Array(items) => Ok(Value::Int(items.borrow().len() as i64)),
                Value::List(items) => Ok(Value::Int(items.borrow().len() as i64)),
                Value::Map(map) => Ok(Value::Int(map.borrow().len() as i64)),
                Value::Set(set) => Ok(Value::Int(set.borrow().len() as i64)),
                Value::Queue(queue) => Ok(Value::Int(queue.borrow().len() as i64)),
                Value::Json(json) => {
                    let json = json.borrow();
                    Ok(Value::Int(
                        json.as_array()
                            .map(|a| a.len())
                            .or_else(|| json.as_object().map(|o| o.len()))
                            .or_else(|| json.as_str().map(|s| s.chars().count()))
                            .unwrap_or(0) as i64,
                    ))
                }
                other => Err(err(
                    module,
                    span,
                    format!("`len` does not support `{}`", other.type_name()),
                )),
            }
        }
        "to_string" => Ok(Value::str(arg(&args, 0, module, span)?.display())),
        "parse_i32" => {
            let s = as_str(&arg(&args, 0, module, span)?, module, span)?;
            s.trim()
                .parse::<i32>()
                .map(|v| Value::Int(v as i64))
                .map_err(|_| err(module, span, format!("cannot parse `{}` as i32", s)))
        }
        "parse_i64" => {
            let s = as_str(&arg(&args, 0, module, span)?, module, span)?;
            s.trim()
                .parse::<i64>()
                .map(Value::Int)
                .map_err(|_| err(module, span, format!("cannot parse `{}` as i64", s)))
        }
        "parse_f64" => {
            let s = as_str(&arg(&args, 0, module, span)?, module, span)?;
            s.trim()
                .parse::<f64>()
                .map(Value::Float)
                .map_err(|_| err(module, span, format!("cannot parse `{}` as f64", s)))
        }
        "panic" => Err(err(
            module,
            span,
            as_str(&arg(&args, 0, module, span)?, module, span)?,
        )),
        "assert" => {
            let ok = as_bool(&arg(&args, 0, module, span)?, module, span)?;
            if ok {
                Ok(Value::Void)
            } else {
                Err(err(module, span, "assertion failed"))
            }
        }
        "assert_eq" => {
            let a = arg(&args, 0, module, span)?;
            let b = arg(&args, 1, module, span)?;
            if values_equal(&a, &b) {
                Ok(Value::Void)
            } else {
                Err(err(
                    module,
                    span,
                    format!("assertion failed: `{}` != `{}`", a.display(), b.display()),
                ))
            }
        }
        "assert_ne" => {
            let a = arg(&args, 0, module, span)?;
            let b = arg(&args, 1, module, span)?;
            if !values_equal(&a, &b) {
                Ok(Value::Void)
            } else {
                Err(err(
                    module,
                    span,
                    format!("assertion failed: `{}` == `{}`", a.display(), b.display()),
                ))
            }
        }
        "reflect.type_of" => {
            let value = arg(&args, 0, module, span)?;
            Ok(Value::str(value.type_name()))
        }
        "reflect.is_type" => {
            let value = arg(&args, 0, module, span)?;
            let target = as_str(&arg(&args, 1, module, span)?, module, span)?;
            if target == "any" || value.type_name() == target {
                return Ok(Value::Bool(true));
            }
            if let (Value::Obj(obj), Some(project)) = (&value, vm.project()) {
                let obj = obj.borrow();
                let is_interface = project.interfaces.values().any(|def| def.name == target);
                if is_interface {
                    if let Some(def) = project.structs.get(&obj.key) {
                        return Ok(Value::Bool(def.implements.iter().any(|implemented| {
                            project
                                .interfaces
                                .get(implemented)
                                .map(|interface| interface.name == target)
                                .unwrap_or(false)
                        })));
                    }
                }
            }
            Ok(Value::Bool(false))
        }
        "reflect.kind" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let kind = vm
                .project()
                .map(|p| p.reflection.kind_of(&target).to_string())
                .unwrap_or_default();
            Ok(Value::str(kind))
        }
        "reflect.fields" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let fields = vm
                .project()
                .map(|p| p.reflection.fields_of(&target))
                .unwrap_or_default();
            Ok(Value::array(fields.into_iter().map(Value::str).collect()))
        }
        "reflect.annotations" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let annos = vm
                .project()
                .map(|p| p.reflection.annotation_names(&target))
                .unwrap_or_default();
            Ok(Value::array(annos.into_iter().map(Value::str).collect()))
        }
        "reflect.has" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let anno = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let has = vm
                .project()
                .map(|p| p.reflection.has(&target, &anno))
                .unwrap_or(false);
            Ok(Value::Bool(has))
        }
        "reflect.get" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let anno = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let key = as_str(&arg(&args, 2, module, span)?, module, span)?;
            let value = vm
                .project()
                .map(|p| p.reflection.get(&target, &anno, &key))
                .unwrap_or_default();
            Ok(Value::str(value))
        }
        "reflect.field_type" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let field = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let ty = vm
                .project()
                .map(|p| p.reflection.field_type_of(&target, &field))
                .unwrap_or_default();
            Ok(Value::str(ty))
        }
        "reflect.field_annotations" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let field = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let annos = vm
                .project()
                .map(|p| p.reflection.field_annotations(&target, &field))
                .unwrap_or_default();
            Ok(Value::array(annos.into_iter().map(Value::str).collect()))
        }
        "reflect.field_get" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let field = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let anno = as_str(&arg(&args, 2, module, span)?, module, span)?;
            let key = as_str(&arg(&args, 3, module, span)?, module, span)?;
            let value = vm
                .project()
                .map(|p| p.reflection.field_get(&target, &field, &anno, &key))
                .unwrap_or_default();
            Ok(Value::str(value))
        }
        // Dynamic construction for mappers and ORMs. Every field starts at its
        // zero value; callers fill the object with `reflect.field_set`.
        "reflect.new" => {
            let target = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let Some(project) = vm.project() else {
                return Err(err(module, span, "reflect.new needs a loaded project"));
            };
            let def = project
                .structs
                .values()
                .find(|s| s.name == target)
                .ok_or_else(|| err(module, span, format!("unknown type `{}`", target)))?;
            let fields: Vec<(String, Value)> = def
                .fields
                .iter()
                .map(|(name, ty, _)| (name.clone(), default_value_of(ty)))
                .collect();
            Ok(Value::obj(crate::value::Obj {
                key: def.key.clone(),
                name: def.name.clone(),
                fields,
            }))
        }
        "reflect.field_set" => {
            let obj = arg(&args, 0, module, span)?;
            let field = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let value = arg(&args, 2, module, span)?;
            let Value::Obj(handle) = &obj else {
                return Err(err(module, span, "reflect.field_set expects an object"));
            };
            let class_name = handle.borrow().name.clone();
            if let Some(project) = vm.project() {
                if let Some(def) = project
                    .structs
                    .values()
                    .find(|def| def.name == class_name.as_str())
                {
                    if def.readonly_fields.iter().any(|name| *name == field) {
                        return Err(err(module, span, format!("field `{field}` is readonly")));
                    }
                }
            }
            let mut borrowed = handle.borrow_mut();
            match borrowed.fields.iter_mut().find(|(name, _)| *name == field) {
                Some(slot) => {
                    slot.1 = value;
                    Ok(Value::Bool(true))
                }
                None => Ok(Value::Bool(false)),
            }
        }
        name if name.starts_with("sys.") => {
            #[cfg(not(target_arch = "wasm32"))]
            {
                sys_call_native(vm, name, &args, module, span)
            }
            #[cfg(target_arch = "wasm32")]
            {
                sys_call_wasm(vm, name, &args, module, span)
            }
        }
        "fs.read_to_string" => fs_call(vm, "read_to_string", &args, module, span),
        "fs.write_string" => fs_call(vm, "write_string", &args, module, span),
        "fs.exists" => fs_call(vm, "exists", &args, module, span),
        "fs.remove" => fs_call(vm, "remove", &args, module, span),
        "fs.create_dir_all" => fs_call(vm, "create_dir_all", &args, module, span),
        "fs.list_dir" => fs_call(vm, "list_dir", &args, module, span),
        "fs.cwd" => fs_call(vm, "cwd", &args, module, span),
        "fs.canonicalize" => fs_call(vm, "canonicalize", &args, module, span),
        "os.getenv" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(vm.host().env(&key).unwrap_or_default()))
        }
        "os.args" => Ok(Value::array(
            vm.host().args().into_iter().map(Value::str).collect(),
        )),
        "os.platform" => Ok(Value::str(std::env::consts::OS)),
        "net.tcp_listen" | "net.tcp_accept" | "net.tcp_connect" | "net.tcp_send"
        | "net.tcp_send_hex" | "net.tcp_recv" | "net.tcp_recv_hex" | "net.udp_bind"
        | "net.udp_send" | "net.udp_recv" | "net.close" | "net.set_timeout" | "net.local_addr"
        | "net.peer_addr" => net_call(vm, name, &args, module, span),
        "ws.connect" | "ws.listen" | "ws.accept" | "ws.send" | "ws.recv" | "ws.close" => {
            net_call(vm, name, &args, module, span)
        }
        "log.configure" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let level_text = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let level = Level::parse(&level_text)
                .ok_or_else(|| err(module, span, format!("unknown log level `{}`", level_text)))?;
            let max_bytes = as_i64(&arg(&args, 2, module, span)?, module, span)?;
            let max_files = as_i64(&arg(&args, 3, module, span)?, module, span)?;
            #[cfg(target_arch = "wasm32")]
            if !path.is_empty() {
                return Err(err(
                    module,
                    span,
                    "log file sink is not available in the WebAssembly runtime",
                ));
            }
            let path = if path.is_empty() {
                None
            } else {
                Some(std::path::PathBuf::from(path))
            };
            logging::configure(path, level, max_bytes, max_files, false)
                .map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "log.set_level" => {
            let level_text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let level = Level::parse(&level_text)
                .ok_or_else(|| err(module, span, format!("unknown log level `{}`", level_text)))?;
            logging::set_level(level).map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "log.set_format" => {
            let format = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let json = match format.as_str() {
                "json" => true,
                "text" => false,
                other => {
                    return Err(err(
                        module,
                        span,
                        format!("unknown log format `{}` (use text or json)", other),
                    ))
                }
            };
            logging::set_json(json).map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "log.level" => Ok(Value::str(logging::level_name())),
        "log.flush" => Ok(Value::Void),
        "log.trace" | "log.debug" | "log.info" | "log.warn" | "log.error" => {
            let level = match name {
                "log.trace" => Level::Trace,
                "log.debug" => Level::Debug,
                "log.info" => Level::Info,
                "log.warn" => Level::Warn,
                _ => Level::Error,
            };
            let message = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let line = logging::record(level, &message, None).map_err(|e| err(module, span, e))?;
            emit_log(vm, level, &line);
            Ok(Value::Void)
        }
        "log.info_fields" | "log.event" => {
            let (level, message, fields) = if name == "log.info_fields" {
                (
                    Level::Info,
                    as_str(&arg(&args, 0, module, span)?, module, span)?,
                    arg(&args, 1, module, span)?,
                )
            } else {
                let level_text = as_str(&arg(&args, 0, module, span)?, module, span)?;
                let level = Level::parse(&level_text).ok_or_else(|| {
                    err(module, span, format!("unknown log level `{}`", level_text))
                })?;
                (
                    level,
                    as_str(&arg(&args, 1, module, span)?, module, span)?,
                    arg(&args, 2, module, span)?,
                )
            };
            let line = logging::record(level, &message, Some(&fields))
                .map_err(|e| err(module, span, e))?;
            emit_log(vm, level, &line);
            Ok(Value::Void)
        }
        "json.parse" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let value: JsonValue = serde_json::from_str(&text)
                .map_err(|e| err(module, span, format!("invalid json: {}", e)))?;
            Ok(Value::json(value))
        }
        "json.stringify" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let text = serde_json::to_string(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize json: {}", e)))?;
            Ok(Value::str(text))
        }
        "json.pretty" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let text = serde_json::to_string_pretty(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize json: {}", e)))?;
            Ok(Value::str(text))
        }
        "json.get" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let path = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            let found = json_get(&json.borrow(), &segments)
                .cloned()
                .unwrap_or(JsonValue::Null);
            Ok(Value::json(found))
        }
        "json.has" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let path = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            let guard = json.borrow();
            Ok(Value::Bool(json_get(&guard, &segments).is_some()))
        }
        "json.set" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let path = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let new_value = as_json(&arg(&args, 2, module, span)?, module, span)?;
            let value = new_value.borrow().clone();
            let segments = parse_json_path(&path);
            json_set(&mut json.borrow_mut(), &segments, value).map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "json.remove" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let path = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            json_remove(&mut json.borrow_mut(), &segments).map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "json.as_string" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            let value = match &*json {
                JsonValue::String(s) => s.clone(),
                JsonValue::Null => String::new(),
                JsonValue::Bool(b) => b.to_string(),
                JsonValue::Number(n) => n.to_string(),
                other => serde_json::to_string(other).unwrap_or_default(),
            };
            Ok(Value::str(value))
        }
        "json.as_i64" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            if let Some(v) = json.as_i64() {
                Ok(Value::Int(v))
            } else if let Some(v) = json.as_f64() {
                Ok(Value::Int(v as i64))
            } else if let Some(s) = json.as_str() {
                s.trim()
                    .parse::<i64>()
                    .map(Value::Int)
                    .map_err(|_| err(module, span, format!("cannot parse `{}` as i64", s)))
            } else {
                Err(err(module, span, "json value is not a number"))
            }
        }
        "json.as_f64" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            if let Some(v) = json.as_f64() {
                Ok(Value::Float(v))
            } else if let Some(s) = json.as_str() {
                s.trim()
                    .parse::<f64>()
                    .map(Value::Float)
                    .map_err(|_| err(module, span, format!("cannot parse `{}` as f64", s)))
            } else {
                Err(err(module, span, "json value is not a number"))
            }
        }
        "json.as_bool" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            if let Some(v) = json.as_bool() {
                Ok(Value::Bool(v))
            } else if let Some(v) = json.as_i64() {
                Ok(Value::Bool(v != 0))
            } else {
                Err(err(module, span, "json value is not a bool"))
            }
        }
        "json.type" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            let ty = match &*json {
                JsonValue::Null => "null",
                JsonValue::Bool(_) => "bool",
                JsonValue::Number(n) if n.is_i64() || n.is_u64() => "int",
                JsonValue::Number(_) => "float",
                JsonValue::String(_) => "string",
                JsonValue::Array(_) => "array",
                JsonValue::Object(_) => "object",
            };
            Ok(Value::str(ty))
        }
        "json.len" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            let len = match &*json {
                JsonValue::Array(a) => a.len(),
                JsonValue::Object(o) => o.len(),
                JsonValue::String(s) => s.chars().count(),
                _ => 0,
            };
            Ok(Value::Int(len as i64))
        }
        "json.keys" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let json = json.borrow();
            let keys = match &*json {
                JsonValue::Object(o) => o.keys().cloned().collect::<Vec<_>>(),
                JsonValue::Array(a) => (0..a.len()).map(|i| i.to_string()).collect(),
                _ => Vec::new(),
            };
            Ok(Value::array(keys.into_iter().map(Value::str).collect()))
        }
        "json.array" => Ok(Value::json(JsonValue::Array(Vec::new()))),
        "json.object" => Ok(Value::json(JsonValue::Object(JsonMap::new()))),
        "json.null" => Ok(Value::json(JsonValue::Null)),
        "json.from_string" => Ok(Value::json(JsonValue::String(as_str(
            &arg(&args, 0, module, span)?,
            module,
            span,
        )?))),
        "json.from_i64" => Ok(Value::json(JsonValue::from(as_i64(
            &arg(&args, 0, module, span)?,
            module,
            span,
        )?))),
        "json.from_f64" => Ok(Value::json(JsonValue::from(as_f64(
            &arg(&args, 0, module, span)?,
            module,
            span,
        )?))),
        "json.from_bool" => Ok(Value::json(JsonValue::Bool(as_bool(
            &arg(&args, 0, module, span)?,
            module,
            span,
        )?))),
        "json.push" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let value = as_json(&arg(&args, 1, module, span)?, module, span)?;
            let value = value.borrow().clone();
            let mut json = json.borrow_mut();
            match &mut *json {
                JsonValue::Array(items) => {
                    items.push(value);
                    Ok(Value::Void)
                }
                _ => Err(err(module, span, "json.push requires an array")),
            }
        }
        "json.put" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let key = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let value = as_json(&arg(&args, 2, module, span)?, module, span)?;
            let value = value.borrow().clone();
            let mut json = json.borrow_mut();
            match &mut *json {
                JsonValue::Object(obj) => {
                    obj.insert(key, value);
                    Ok(Value::Void)
                }
                _ => Err(err(module, span, "json.put requires an object")),
            }
        }
        "yaml.parse" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let yaml: serde_yaml::Value = serde_yaml::from_str(&text)
                .map_err(|e| err(module, span, format!("invalid yaml: {}", e)))?;
            let json = serde_json::to_value(yaml)
                .map_err(|e| err(module, span, format!("cannot convert yaml: {}", e)))?;
            Ok(Value::json(json))
        }
        "yaml.stringify" => {
            let json = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let text = serde_yaml::to_string(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize yaml: {}", e)))?;
            Ok(Value::str(text))
        }
        "list.new" => Ok(Value::list(Vec::new())),
        "map.new" => Ok(Value::map(Vec::new())),
        "set.new" => Ok(Value::set(Vec::new())),
        "queue.new" => Ok(Value::queue(std::collections::VecDeque::new())),
        "gc.collect" => {
            let stats = crate::value::collect_cycles();
            Ok(Value::Int(stats.collected as i64))
        }
        "uuid.new" | "uuid.v7" => Ok(Value::str(uuid_string(vm, name == "uuid.v7"))),
        "mock.set" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let value = arg(&args, 1, module, span)?;
            vm.mock_set(&key, value);
            Ok(Value::Void)
        }
        "mock.get" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            match vm.mock_get(&key) {
                Some(Value::Str(value)) => Ok(Value::Str(value)),
                Some(_) => Err(RuntimeError::new(
                    module,
                    span,
                    format!("mock value `{}` is not a string", key),
                )),
                None => Err(RuntimeError::new(
                    module,
                    span,
                    format!("mock value `{}` is not registered", key),
                )),
            }
        }
        "mock.get_i64" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            match vm.mock_get(&key) {
                Some(Value::Int(value)) => Ok(Value::Int(value)),
                Some(_) => Err(RuntimeError::new(
                    module,
                    span,
                    format!("mock value `{}` is not an integer", key),
                )),
                None => Err(RuntimeError::new(
                    module,
                    span,
                    format!("mock value `{}` is not registered", key),
                )),
            }
        }
        "mock.get_bool" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            match vm.mock_get(&key) {
                Some(Value::Bool(value)) => Ok(Value::Bool(value)),
                Some(_) => Err(RuntimeError::new(
                    module,
                    span,
                    format!("mock value `{}` is not a bool", key),
                )),
                None => Err(RuntimeError::new(
                    module,
                    span,
                    format!("mock value `{}` is not registered", key),
                )),
            }
        }
        "mock.has" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::Bool(vm.mock_get(&key).is_some()))
        }
        "mock.clear" => {
            vm.mock_clear();
            Ok(Value::Void)
        }
        "crypto.sha256" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(hex::encode(Sha256::digest(text.as_bytes()))))
        }
        // SHA-1 exists for wire protocols that still mandate it (MySQL
        // mysql_native_password, some legacy signatures). It is not a safe
        // choice for new password storage; use pbkdf2_sha256 for that.
        "crypto.sha1" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(hex::encode(Sha1::digest(text.as_bytes()))))
        }
        "crypto.sha512" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(hex::encode(Sha512::digest(text.as_bytes()))))
        }
        "crypto.hmac_sha256" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let text = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let bytes = hmac_sha256_bytes(key.as_bytes(), text.as_bytes())
                .map_err(|e| err(module, span, format!("crypto.hmac_sha256: {}", e)))?;
            Ok(Value::str(hex::encode(bytes)))
        }
        "crypto.pbkdf2_sha256" => {
            let password = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let salt = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let iterations = as_i64(&arg(&args, 2, module, span)?, module, span)?;
            if iterations <= 0 || iterations > u32::MAX as i64 {
                return Err(err(
                    module,
                    span,
                    "crypto.pbkdf2_sha256: iterations must be between 1 and 4294967295",
                ));
            }
            let text = pbkdf2_sha256_hex(password.as_bytes(), salt.as_bytes(), iterations as u32)
                .map_err(|e| err(module, span, format!("crypto.pbkdf2_sha256: {}", e)))?;
            Ok(Value::str(text))
        }
        // Hex-in / hex-out crypto for binary wire protocols (Postgres SCRAM,
        // MySQL native password). Inputs are raw bytes, not UTF-8 text.
        "crypto.sha1_hex" | "crypto.sha256_hex" => {
            let encoded = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let bytes = hex::decode(encoded.trim())
                .map_err(|e| err(module, span, format!("{}: {}", name, e)))?;
            if name == "crypto.sha1_hex" {
                Ok(Value::str(hex::encode(Sha1::digest(&bytes))))
            } else {
                Ok(Value::str(hex::encode(Sha256::digest(&bytes))))
            }
        }
        "crypto.hmac_sha256_hex" => {
            let key_hex = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let msg_hex = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let key = hex::decode(key_hex.trim())
                .map_err(|e| err(module, span, format!("crypto.hmac_sha256_hex: {}", e)))?;
            let msg = hex::decode(msg_hex.trim())
                .map_err(|e| err(module, span, format!("crypto.hmac_sha256_hex: {}", e)))?;
            let mut mac = Hmac::<Sha256>::new_from_slice(&key)
                .map_err(|e| err(module, span, format!("crypto.hmac_sha256_hex: {}", e)))?;
            mac.update(&msg);
            Ok(Value::str(hex::encode(mac.finalize().into_bytes())))
        }
        "crypto.pbkdf2_sha256_hex" => {
            let password_hex = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let salt_hex = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let iterations = as_i64(&arg(&args, 2, module, span)?, module, span)?;
            if iterations <= 0 || iterations > u32::MAX as i64 {
                return Err(err(
                    module,
                    span,
                    "crypto.pbkdf2_sha256_hex: iterations must be between 1 and 4294967295",
                ));
            }
            let password = hex::decode(password_hex.trim())
                .map_err(|e| err(module, span, format!("crypto.pbkdf2_sha256_hex: {}", e)))?;
            let salt = hex::decode(salt_hex.trim())
                .map_err(|e| err(module, span, format!("crypto.pbkdf2_sha256_hex: {}", e)))?;
            let text = pbkdf2_sha256_hex(&password, &salt, iterations as u32)
                .map_err(|e| err(module, span, format!("crypto.pbkdf2_sha256_hex: {}", e)))?;
            Ok(Value::str(text))
        }
        "crypto.base64_encode" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(
                base64::engine::general_purpose::STANDARD.encode(text.as_bytes()),
            ))
        }
        "crypto.base64_decode" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text.as_bytes())
                .map_err(|e| err(module, span, format!("crypto.base64_decode: {}", e)))?;
            Ok(Value::str(String::from_utf8_lossy(&bytes).to_string()))
        }
        "crypto.hex_encode" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(hex::encode(text.as_bytes())))
        }
        "crypto.hex_decode" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let bytes = hex::decode(text.trim())
                .map_err(|e| err(module, span, format!("crypto.hex_decode: {}", e)))?;
            Ok(Value::str(String::from_utf8_lossy(&bytes).to_string()))
        }
        "compress.gzip_base64" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
            encoder
                .write_all(text.as_bytes())
                .map_err(|e| err(module, span, format!("compress.gzip_base64: {}", e)))?;
            let bytes = encoder
                .finish()
                .map_err(|e| err(module, span, format!("compress.gzip_base64: {}", e)))?;
            Ok(Value::str(
                base64::engine::general_purpose::STANDARD.encode(bytes),
            ))
        }
        "compress.gunzip_base64" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text.as_bytes())
                .map_err(|e| err(module, span, format!("compress.gunzip_base64: {}", e)))?;
            let mut decoder = GzDecoder::new(Vec::new());
            decoder
                .write_all(&bytes)
                .map_err(|e| err(module, span, format!("compress.gunzip_base64: {}", e)))?;
            let out = decoder
                .finish()
                .map_err(|e| err(module, span, format!("compress.gunzip_base64: {}", e)))?;
            Ok(Value::str(String::from_utf8_lossy(&out).to_string()))
        }
        "compress.zlib_base64" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
            encoder
                .write_all(text.as_bytes())
                .map_err(|e| err(module, span, format!("compress.zlib_base64: {}", e)))?;
            let bytes = encoder
                .finish()
                .map_err(|e| err(module, span, format!("compress.zlib_base64: {}", e)))?;
            Ok(Value::str(
                base64::engine::general_purpose::STANDARD.encode(bytes),
            ))
        }
        "compress.unzlib_base64" => {
            let text = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(text.as_bytes())
                .map_err(|e| err(module, span, format!("compress.unzlib_base64: {}", e)))?;
            let mut decoder = ZlibDecoder::new(Vec::new());
            decoder
                .write_all(&bytes)
                .map_err(|e| err(module, span, format!("compress.unzlib_base64: {}", e)))?;
            let out = decoder
                .finish()
                .map_err(|e| err(module, span, format!("compress.unzlib_base64: {}", e)))?;
            Ok(Value::str(String::from_utf8_lossy(&out).to_string()))
        }
        "http.serve" => {
            #[cfg(target_arch = "wasm32")]
            {
                return Err(err(
                    module,
                    span,
                    "`http.serve` is not available in the WebAssembly runtime",
                ));
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let port = as_i64(&arg(&args, 0, module, span)?, module, span)?;
                if !(1..=65535).contains(&port) {
                    return Err(err(module, span, "http.serve: port must be in 1..=65535"));
                }
                let handler = as_str(&arg(&args, 1, module, span)?, module, span)?;
                serve_http(vm, port as u16, &handler, module, span)
            }
        }
        "http.method" => {
            let request = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(http_request_method(&request)))
        }
        "http.path" => {
            let request = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(http_request_path(&request)))
        }
        "http.query" => {
            let request = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::str(http_request_query(&request)))
        }
        "http.header" => {
            let request = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let name = as_str(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::str(http_request_header(&request, &name)))
        }
        "http.response" => {
            let status = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let content_type = as_str(&arg(&args, 1, module, span)?, module, span)?;
            let body = as_str(&arg(&args, 2, module, span)?, module, span)?;
            Ok(Value::str(http_response_text(status, &content_type, &body)))
        }
        "http.get" | "http.post" => {
            #[cfg(target_arch = "wasm32")]
            {
                return Err(err(
                    module,
                    span,
                    "`http` is not available in the WebAssembly runtime",
                ));
            }
            #[cfg(not(target_arch = "wasm32"))]
            {
                let url = as_str(&arg(&args, 0, module, span)?, module, span)?;
                let request = if name == "http.post" {
                    let body = as_str(&arg(&args, 1, module, span)?, module, span)?;
                    ureq::post(&url)
                        .set("content-type", "text/plain; charset=utf-8")
                        .send_string(&body)
                } else {
                    ureq::get(&url).call()
                };
                let response = match request {
                    Ok(response) => response,
                    Err(ureq::Error::Status(_, response)) => response,
                    Err(e) => {
                        return Err(err(module, span, format!("{} failed: {}", name, e)));
                    }
                };
                let status = response.status();
                let mut headers = JsonMap::new();
                for header in response.headers_names() {
                    let values = response.all(&header).join(", ");
                    headers.insert(header, JsonValue::String(values));
                }
                let body = response
                    .into_string()
                    .map_err(|e| err(module, span, format!("{}: cannot read body: {}", name, e)))?;
                let mut object = JsonMap::new();
                object.insert("status".to_string(), JsonValue::from(status));
                object.insert("headers".to_string(), JsonValue::Object(headers));
                object.insert("body".to_string(), JsonValue::String(body));
                Ok(Value::json(JsonValue::Object(object)))
            }
        }
        other => Err(err(module, span, format!("unknown builtin `{}`", other))),
    }
}

pub fn call_method<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    receiver: Value,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> Result<Value, RuntimeError> {
    match receiver {
        Value::Str(text) => call_string_method(name, text, args, module, span),
        Value::Array(items) => call_list_method(vm, name, items, args, module, span, false),
        Value::List(items) => call_list_method(vm, name, items, args, module, span, true),
        Value::Map(map) => call_map_method(name, map, args, module, span),
        Value::Set(set) => call_set_method(name, set, args, module, span),
        Value::Queue(queue) => call_queue_method(name, queue, args, module, span),
        Value::Json(json) => call_json_method(vm, name, json, args, module, span),
        Value::Obj(object) => {
            let kind = object.borrow().name.clone();
            match kind.as_str() {
                "Channel" => {
                    call_channel_method(vm, name, Value::Obj(object), args, module, span)
                }
                "Task" => call_task_method(vm, name, &Value::Obj(object), module, span),
                "CancellationToken" => {
                    call_token_method(name, &Value::Obj(object), module, span)
                }
                _ => Err(err(
                    module,
                    span,
                    format!("`{kind}` has no builtin method `{name}`"),
                )),
            }
        }
        other => {
            let _ = vm;
            Err(err(
                module,
                span,
                format!("`{}` has no methods", other.type_name()),
            ))
        }
    }
}

fn call_string_method(
    name: &str,
    text: Rc<str>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(text.chars().count() as i64)),
        "contains" => {
            let needle = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::Bool(text.contains(&needle)))
        }
        "starts_with" => {
            let needle = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::Bool(text.starts_with(&needle)))
        }
        "ends_with" => {
            let needle = as_str(&arg(&args, 0, module, span)?, module, span)?;
            Ok(Value::Bool(text.ends_with(&needle)))
        }
        "substr" => {
            let start = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let len = as_i64(&arg(&args, 1, module, span)?, module, span)?;
            if start < 0 || len < 0 {
                return Err(err(
                    module,
                    span,
                    "substr start and length must be non-negative",
                ));
            }
            let chars: Vec<char> = text.chars().collect();
            let start = start as usize;
            if start > chars.len() {
                return Err(err(module, span, "substr start is out of bounds"));
            }
            let end = (start + len as usize).min(chars.len());
            Ok(Value::str(chars[start..end].iter().collect::<String>()))
        }
        "split" => {
            let sep = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let parts: Vec<Value> = if sep.is_empty() {
                text.chars().map(|c| Value::str(c.to_string())).collect()
            } else {
                text.split(&sep).map(Value::str).collect()
            };
            Ok(Value::array(parts))
        }
        "trim" => Ok(Value::str(text.trim())),
        "to_upper" => Ok(Value::str(text.to_uppercase())),
        "to_lower" => Ok(Value::str(text.to_lowercase())),
        "to_int" => text
            .trim()
            .parse::<i32>()
            .map(|v| Value::Int(v as i64))
            .map_err(|_| err(module, span, format!("cannot parse `{}` as i32", text))),
        "to_i64" => text
            .trim()
            .parse::<i64>()
            .map(Value::Int)
            .map_err(|_| err(module, span, format!("cannot parse `{}` as i64", text))),
        "to_f64" => text
            .trim()
            .parse::<f64>()
            .map(Value::Float)
            .map_err(|_| err(module, span, format!("cannot parse `{}` as f64", text))),
        "replace" => {
            let from = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let to = as_str(&arg(&args, 1, module, span)?, module, span)?;
            Ok(Value::str(text.replace(&from, &to)))
        }
        "index_of" => {
            let needle = as_str(&arg(&args, 0, module, span)?, module, span)?;
            match text.find(&needle) {
                Some(byte_index) => Ok(Value::Int(text[..byte_index].chars().count() as i64)),
                None => Ok(Value::Int(-1)),
            }
        }
        _ => Err(err(
            module,
            span,
            format!("string has no method `{}`", name),
        )),
    }
}

fn call_list_method<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    items: Rc<RefCell<Vec<Value>>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
    make_list: bool,
) -> R<Value> {
    let make = |values: Vec<Value>| {
        if make_list {
            Value::list(values)
        } else {
            Value::array(values)
        }
    };
    match name {
        "where" | "any" | "all" | "count" | "first" | "map" => {
            let predicate = args.first().map(|v| as_fn(v, module, span)).transpose()?;
            let snapshot = items.borrow().clone();
            match name {
                "where" => {
                    let predicate = predicate.ok_or_else(|| {
                        err(module, span, "`where` expects one predicate function")
                    })?;
                    let mut out = Vec::new();
                    for item in snapshot {
                        if call_fn_bool(vm, &predicate, vec![item.clone()], span)? {
                            out.push(item);
                        }
                    }
                    Ok(make(out))
                }
                "map" => {
                    let transform = predicate
                        .ok_or_else(|| err(module, span, "`map` expects one transform function"))?;
                    let mut out = Vec::new();
                    for item in snapshot {
                        out.push(vm.call_function(
                            transform.module,
                            &transform.name,
                            vec![item],
                            span,
                        )?);
                    }
                    Ok(make(out))
                }
                "any" => {
                    let predicate = predicate
                        .ok_or_else(|| err(module, span, "`any` expects one predicate function"))?;
                    for item in snapshot {
                        if call_fn_bool(vm, &predicate, vec![item], span)? {
                            return Ok(Value::Bool(true));
                        }
                    }
                    Ok(Value::Bool(false))
                }
                "all" => {
                    let predicate = predicate
                        .ok_or_else(|| err(module, span, "`all` expects one predicate function"))?;
                    for item in snapshot {
                        if !call_fn_bool(vm, &predicate, vec![item], span)? {
                            return Ok(Value::Bool(false));
                        }
                    }
                    Ok(Value::Bool(true))
                }
                "count" => {
                    if let Some(predicate) = predicate {
                        let mut count = 0i64;
                        for item in snapshot {
                            if call_fn_bool(vm, &predicate, vec![item], span)? {
                                count += 1;
                            }
                        }
                        Ok(Value::Int(count))
                    } else {
                        Ok(Value::Int(snapshot.len() as i64))
                    }
                }
                "first" => {
                    if let Some(predicate) = predicate {
                        for item in snapshot {
                            if call_fn_bool(vm, &predicate, vec![item.clone()], span)? {
                                return Ok(item);
                            }
                        }
                        Err(err(module, span, "`first` found no matching element"))
                    } else {
                        snapshot
                            .into_iter()
                            .next()
                            .ok_or_else(|| err(module, span, "`first` on an empty list"))
                    }
                }
                _ => unreachable!(),
            }
        }
        "len" => Ok(Value::Int(items.borrow().len() as i64)),
        "push" => {
            items.borrow_mut().push(arg(&args, 0, module, span)?);
            Ok(Value::Void)
        }
        "pop" => {
            let mut items = items.borrow_mut();
            items
                .pop()
                .ok_or_else(|| err(module, span, "pop from empty list"))
        }
        "get" => {
            let index = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let items = items.borrow();
            if index < 0 || index as usize >= items.len() {
                return Err(err(module, span, "get index out of bounds"));
            }
            Ok(items[index as usize].clone())
        }
        "set" => {
            let index = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let value = arg(&args, 1, module, span)?;
            let mut items = items.borrow_mut();
            if index < 0 || index as usize >= items.len() {
                return Err(err(module, span, "set index out of bounds"));
            }
            items[index as usize] = value;
            Ok(Value::Void)
        }
        "insert" => {
            let index = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let value = arg(&args, 1, module, span)?;
            let mut items = items.borrow_mut();
            if index < 0 || index as usize > items.len() {
                return Err(err(module, span, "insert index out of bounds"));
            }
            items.insert(index as usize, value);
            Ok(Value::Void)
        }
        "remove" => {
            let index = as_i64(&arg(&args, 0, module, span)?, module, span)?;
            let mut items = items.borrow_mut();
            if index < 0 || index as usize >= items.len() {
                return Err(err(module, span, "remove index out of bounds"));
            }
            Ok(items.remove(index as usize))
        }
        "clear" => {
            items.borrow_mut().clear();
            Ok(Value::Void)
        }
        "contains" => {
            let needle = arg(&args, 0, module, span)?;
            let found = items.borrow().iter().any(|v| values_equal(v, &needle));
            Ok(Value::Bool(found))
        }
        "join" => {
            let sep = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let items = items.borrow();
            let parts: Vec<String> = items.iter().map(|v| v.display()).collect();
            Ok(Value::str(parts.join(&sep)))
        }
        _ => Err(err(module, span, format!("list has no method `{}`", name))),
    }
}

fn call_map_method(
    name: &str,
    map: Rc<RefCell<Vec<(Value, Value)>>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(map.borrow().len() as i64)),
        "set" => {
            let key = arg(&args, 0, module, span)?;
            let value = arg(&args, 1, module, span)?;
            let mut map = map.borrow_mut();
            if let Some((_, slot)) = map.iter_mut().find(|(k, _)| values_equal(k, &key)) {
                *slot = value;
            } else {
                map.push((key, value));
            }
            Ok(Value::Void)
        }
        "get" => {
            let key = arg(&args, 0, module, span)?;
            let map = map.borrow();
            map.iter()
                .find(|(k, _)| values_equal(k, &key))
                .map(|(_, v)| v.clone())
                .ok_or_else(|| err(module, span, format!("key `{}` not found", key.display())))
        }
        "get_or" => {
            let key = arg(&args, 0, module, span)?;
            let fallback = arg(&args, 1, module, span)?;
            let map = map.borrow();
            Ok(map
                .iter()
                .find(|(k, _)| values_equal(k, &key))
                .map(|(_, v)| v.clone())
                .unwrap_or(fallback))
        }
        "has" => {
            let key = arg(&args, 0, module, span)?;
            let found = map.borrow().iter().any(|(k, _)| values_equal(k, &key));
            Ok(Value::Bool(found))
        }
        "remove" => {
            let key = arg(&args, 0, module, span)?;
            let mut map = map.borrow_mut();
            if let Some(pos) = map.iter().position(|(k, _)| values_equal(k, &key)) {
                Ok(map.remove(pos).1)
            } else {
                Err(err(
                    module,
                    span,
                    format!("key `{}` not found", key.display()),
                ))
            }
        }
        "clear" => {
            map.borrow_mut().clear();
            Ok(Value::Void)
        }
        "keys" => Ok(Value::array(
            map.borrow().iter().map(|(k, _)| k.clone()).collect(),
        )),
        "values" => Ok(Value::array(
            map.borrow().iter().map(|(_, v)| v.clone()).collect(),
        )),
        _ => Err(err(module, span, format!("map has no method `{}`", name))),
    }
}

fn call_set_method(
    name: &str,
    set: Rc<RefCell<Vec<Value>>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(set.borrow().len() as i64)),
        "add" => {
            let value = arg(&args, 0, module, span)?;
            let mut set = set.borrow_mut();
            if !set.iter().any(|v| values_equal(v, &value)) {
                set.push(value);
                Ok(Value::Bool(true))
            } else {
                Ok(Value::Bool(false))
            }
        }
        "has" => {
            let value = arg(&args, 0, module, span)?;
            Ok(Value::Bool(
                set.borrow().iter().any(|v| values_equal(v, &value)),
            ))
        }
        "remove" => {
            let value = arg(&args, 0, module, span)?;
            let mut set = set.borrow_mut();
            if let Some(pos) = set.iter().position(|v| values_equal(v, &value)) {
                set.remove(pos);
                Ok(Value::Bool(true))
            } else {
                Ok(Value::Bool(false))
            }
        }
        "clear" => {
            set.borrow_mut().clear();
            Ok(Value::Void)
        }
        "values" => Ok(Value::array(set.borrow().clone())),
        _ => Err(err(module, span, format!("set has no method `{}`", name))),
    }
}

fn call_queue_method(
    name: &str,
    queue: Rc<RefCell<std::collections::VecDeque<Value>>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "len" => Ok(Value::Int(queue.borrow().len() as i64)),
        "push" | "enqueue" => {
            queue.borrow_mut().push_back(arg(&args, 0, module, span)?);
            Ok(Value::Void)
        }
        "pop" | "dequeue" => queue
            .borrow_mut()
            .pop_front()
            .ok_or_else(|| err(module, span, "pop from empty queue")),
        "peek" => queue
            .borrow()
            .front()
            .cloned()
            .ok_or_else(|| err(module, span, "peek on empty queue")),
        "clear" => {
            queue.borrow_mut().clear();
            Ok(Value::Void)
        }
        _ => Err(err(module, span, format!("queue has no method `{}`", name))),
    }
}

fn call_json_method<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    json: Rc<RefCell<JsonValue>>,
    args: Vec<Value>,
    module: usize,
    span: Span,
) -> R<Value> {
    // Convenience aliases for the free `json.*` functions.
    match name {
        "stringify" => {
            let text = serde_json::to_string(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize json: {}", e)))?;
            Ok(Value::str(text))
        }
        "pretty" => {
            let text = serde_json::to_string_pretty(&*json.borrow())
                .map_err(|e| err(module, span, format!("cannot serialize json: {}", e)))?;
            Ok(Value::str(text))
        }
        "get" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            let found = json_get(&json.borrow(), &segments)
                .cloned()
                .unwrap_or(JsonValue::Null);
            Ok(Value::json(found))
        }
        "has" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            Ok(Value::Bool(json_get(&json.borrow(), &segments).is_some()))
        }
        "set" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let new_value = as_json(&arg(&args, 1, module, span)?, module, span)?;
            let value = new_value.borrow().clone();
            let segments = parse_json_path(&path);
            json_set(&mut json.borrow_mut(), &segments, value).map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "push" => {
            let value = as_json(&arg(&args, 0, module, span)?, module, span)?;
            let value = value.borrow().clone();
            let mut json = json.borrow_mut();
            match &mut *json {
                JsonValue::Array(items) => {
                    items.push(value);
                    Ok(Value::Void)
                }
                _ => Err(err(module, span, "json.push requires an array")),
            }
        }
        "put" => {
            let key = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let value = as_json(&arg(&args, 1, module, span)?, module, span)?;
            let value = value.borrow().clone();
            let mut json = json.borrow_mut();
            match &mut *json {
                JsonValue::Object(obj) => {
                    obj.insert(key, value);
                    Ok(Value::Void)
                }
                _ => Err(err(module, span, "json.put requires an object")),
            }
        }
        "remove" => {
            let path = as_str(&arg(&args, 0, module, span)?, module, span)?;
            let segments = parse_json_path(&path);
            json_remove(&mut json.borrow_mut(), &segments).map_err(|e| err(module, span, e))?;
            Ok(Value::Void)
        }
        "as_string" | "as_i64" | "as_f64" | "as_bool" | "type_name" | "len" | "keys" => {
            let mut all = vec![Value::Json(json.clone())];
            all.extend(args);
            let builtin = match name {
                "type_name" => "json.type",
                "as_string" => "json.as_string",
                "as_i64" => "json.as_i64",
                "as_f64" => "json.as_f64",
                "as_bool" => "json.as_bool",
                "len" => "json.len",
                "keys" => "json.keys",
                _ => unreachable!(),
            };
            call_builtin(vm, builtin, all, module, span)
        }
        _ => Err(err(module, span, format!("json has no method `{}`", name))),
    }
}

fn parse_json_path(path: &str) -> Vec<JsonPath> {
    let mut result = Vec::new();
    let mut current = String::new();
    let chars: Vec<char> = path.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '.' => {
                if !current.is_empty() {
                    result.push(JsonPath::Key(std::mem::take(&mut current)));
                }
                i += 1;
            }
            '[' => {
                if !current.is_empty() {
                    result.push(JsonPath::Key(std::mem::take(&mut current)));
                }
                i += 1;
                let mut number = String::new();
                while i < chars.len() && chars[i] != ']' {
                    number.push(chars[i]);
                    i += 1;
                }
                if i < chars.len() {
                    i += 1;
                }
                if let Ok(index) = number.trim().parse::<usize>() {
                    result.push(JsonPath::Index(index));
                }
            }
            c => {
                current.push(c);
                i += 1;
            }
        }
    }
    if !current.is_empty() {
        if let Ok(index) = current.parse::<usize>() {
            result.push(JsonPath::Index(index));
        } else {
            result.push(JsonPath::Key(current));
        }
    }
    result
}

enum JsonPath {
    Key(String),
    Index(usize),
}

fn json_get<'a>(value: &'a JsonValue, path: &[JsonPath]) -> Option<&'a JsonValue> {
    let mut current = value;
    for segment in path {
        current = match segment {
            JsonPath::Key(key) => current.get(key)?,
            JsonPath::Index(index) => current.get(*index)?,
        };
    }
    Some(current)
}

fn json_set(value: &mut JsonValue, path: &[JsonPath], new_value: JsonValue) -> Result<(), String> {
    if path.is_empty() {
        *value = new_value;
        return Ok(());
    }
    match &path[0] {
        JsonPath::Key(key) => {
            if !value.is_object() {
                *value = JsonValue::Object(JsonMap::new());
            }
            let obj = value.as_object_mut().unwrap();
            if path.len() == 1 {
                obj.insert(key.clone(), new_value);
                Ok(())
            } else {
                let child = obj.entry(key.clone()).or_insert(JsonValue::Null);
                json_set(child, &path[1..], new_value)
            }
        }
        JsonPath::Index(index) => {
            if !value.is_array() {
                *value = JsonValue::Array(Vec::new());
            }
            let array = value.as_array_mut().unwrap();
            while array.len() <= *index {
                array.push(JsonValue::Null);
            }
            if path.len() == 1 {
                array[*index] = new_value;
                Ok(())
            } else {
                json_set(&mut array[*index], &path[1..], new_value)
            }
        }
    }
}

fn json_remove(value: &mut JsonValue, path: &[JsonPath]) -> Result<(), String> {
    if path.is_empty() {
        return Err("cannot remove the root json value".to_string());
    }
    if path.len() == 1 {
        match &path[0] {
            JsonPath::Key(key) => {
                if let Some(obj) = value.as_object_mut() {
                    obj.remove(key);
                    Ok(())
                } else {
                    Err("json path parent is not an object".to_string())
                }
            }
            JsonPath::Index(index) => {
                if let Some(array) = value.as_array_mut() {
                    if *index < array.len() {
                        array.remove(*index);
                        Ok(())
                    } else {
                        Err("json array index out of bounds".to_string())
                    }
                } else {
                    Err("json path parent is not an array".to_string())
                }
            }
        }
    } else {
        let child = match &path[0] {
            JsonPath::Key(key) => value.get_mut(key),
            JsonPath::Index(index) => value.get_mut(*index),
        };
        match child {
            Some(child) => json_remove(child, &path[1..]),
            None => Ok(()),
        }
    }
}

// ============================================================================
// `sys.*` — sandboxed filesystem / OS primitives backing the `fs` and `os`
// official packages. These are the low-level Rust hooks; the Wang-facing
// API lives in `stdlib/fs.wang` and `stdlib/os.wang`.
//
// Every call returns a JSON envelope:
//   { "ok": bool, "kind": string, "message": string, "path": string, "value": json }
// `kind` is one of: "" (success), NotFound, PermissionDenied, AlreadyExists,
// InvalidPath, SandboxViolation, IoError, Unsupported.
// ============================================================================

#[cfg(not(target_arch = "wasm32"))]
#[allow(dead_code)]
trait HostFs: Send + Sync {
    fn read_text(&self, path: &str) -> Result<String, String>;
    fn write_text(&self, path: &str, text: &str) -> Result<(), String>;
}

#[cfg(not(target_arch = "wasm32"))]
struct SysState {
    root: PathBuf,
    cap_read: bool,
    cap_write: bool,
    cap_delete: bool,
    cap_traverse: bool,
    streams: HashMap<i64, StreamSlot>,
    locks: HashMap<i64, LockSlot>,
    #[allow(dead_code)]
    host_fs: Option<Arc<dyn HostFs>>,
    next_id: i64,
}

#[cfg(not(target_arch = "wasm32"))]
enum StreamSlot {
    Reader(File),
    Writer(File),
    Append(File),
}

#[cfg(not(target_arch = "wasm32"))]
struct LockSlot {
    path: String,
    #[allow(dead_code)]
    file: Option<File>,
}

#[cfg(not(target_arch = "wasm32"))]
fn sys_state() -> &'static Mutex<SysState> {
    static SYS: OnceLock<Mutex<SysState>> = OnceLock::new();
    SYS.get_or_init(|| {
        let root = std::env::var("WANG_SANDBOX")
            .ok()
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .or_else(|| std::env::current_dir().ok())
            .unwrap_or_else(|| PathBuf::from("."));
        Mutex::new(SysState {
            root,
            cap_read: true,
            cap_write: true,
            cap_delete: false,
            cap_traverse: true,
            streams: HashMap::new(),
            locks: HashMap::new(),
            host_fs: None,
            next_id: 1,
        })
    })
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
enum Cap {
    Read,
    Write,
    Delete,
    Traverse,
}

#[cfg(not(target_arch = "wasm32"))]
struct SysErr {
    kind: &'static str,
    message: String,
    path: String,
}

#[cfg(not(target_arch = "wasm32"))]
impl From<RuntimeError> for SysErr {
    fn from(e: RuntimeError) -> Self {
        SysErr {
            kind: "InvalidPath",
            message: e.message,
            path: String::new(),
        }
    }
}

fn json_obj(pairs: Vec<(&str, JsonValue)>) -> JsonValue {
    let mut map = JsonMap::new();
    for (key, value) in pairs {
        map.insert(key.to_string(), value);
    }
    JsonValue::Object(map)
}

fn sys_ok(value: JsonValue) -> Value {
    Value::json(json_obj(vec![
        ("ok", JsonValue::Bool(true)),
        ("kind", JsonValue::String(String::new())),
        ("message", JsonValue::String(String::new())),
        ("path", JsonValue::String(String::new())),
        ("value", value),
    ]))
}

fn sys_err_value(kind: &str, message: String, path: String) -> Value {
    Value::json(json_obj(vec![
        ("ok", JsonValue::Bool(false)),
        ("kind", JsonValue::String(kind.to_string())),
        ("message", JsonValue::String(message)),
        ("path", JsonValue::String(path)),
        ("value", JsonValue::Null),
    ]))
}

#[cfg(not(target_arch = "wasm32"))]
fn map_io_err(e: &std::io::Error, path: &str) -> SysErr {
    use std::io::ErrorKind::*;
    let kind = match e.kind() {
        NotFound => "NotFound",
        PermissionDenied => "PermissionDenied",
        AlreadyExists => "AlreadyExists",
        _ => "IoError",
    };
    SysErr {
        kind,
        message: e.to_string(),
        path: path.to_string(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn clean_extended(p: &Path) -> PathBuf {
    let s = p.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        p.to_path_buf()
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn canonical_root(root: &Path) -> PathBuf {
    clean_extended(&fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf()))
}

#[cfg(windows)]
fn component_eq(a: &Component, b: &Component) -> bool {
    let a = a.as_os_str().to_string_lossy();
    let b = b.as_os_str().to_string_lossy();
    a.eq_ignore_ascii_case(&b)
}

#[cfg(not(windows))]
fn component_eq(a: &Component, b: &Component) -> bool {
    a == b
}

#[cfg(not(target_arch = "wasm32"))]
fn path_starts_with(child: &Path, root: &Path) -> bool {
    let mut child = child.components();
    let mut root = root.components();
    loop {
        match root.next() {
            None => return true,
            Some(rc) => match child.next() {
                None => return false,
                Some(cc) => {
                    if !component_eq(&cc, &rc) {
                        return false;
                    }
                }
            },
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn lexical_normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in p.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn resolve(
    state: &SysState,
    input: &str,
    follow: bool,
) -> Result<PathBuf, SysErr> {
    let raw = input.trim().to_string();
    if raw.is_empty() {
        return Err(SysErr {
            kind: "InvalidPath",
            message: "empty path".to_string(),
            path: raw.clone(),
        });
    }
    // Strip the Windows extended-length prefix before normalization; the
    // prefix alone must not be able to bypass containment checks.
    let cleaned = raw.strip_prefix(r"\\?\").unwrap_or(raw.as_str());
    let p = Path::new(cleaned);
    let candidate = if p.is_absolute() {
        p.to_path_buf()
    } else {
        state.root.join(cleaned)
    };
    let normalized = lexical_normalize(&candidate);
    let root_canon = canonical_root(&state.root);
    if !path_starts_with(&normalized, &root_canon) {
        return Err(SysErr {
            kind: "SandboxViolation",
            message: format!("path `{raw}` escapes the sandbox root"),
            path: raw.clone(),
        });
    }
    if follow {
        if normalized.exists() {
            let real = clean_extended(&fs::canonicalize(&normalized).map_err(|e| map_io_err(&e, &raw))?);
            if !path_starts_with(&real, &root_canon) {
                return Err(SysErr {
                    kind: "SandboxViolation",
                    message: format!("symlink `{raw}` escapes the sandbox root"),
                    path: raw.clone(),
                });
            }
            return Ok(real);
        }
    } else {
        let root_lexical = lexical_normalize(&state.root);
        let mut ancestor = normalized.parent();
        while let Some(a) = ancestor {
            // Stop once the lexical ancestor leaves the root; parents of the
            // root are legitimately outside the sandbox and must not be checked.
            if !path_starts_with(a, &root_lexical) {
                break;
            }
            if a.exists() {
                let real_a = clean_extended(&fs::canonicalize(a).map_err(|e| map_io_err(&e, &raw))?);
                if !path_starts_with(&real_a, &root_canon) {
                    return Err(SysErr {
                        kind: "SandboxViolation",
                        message: format!("ancestor of `{raw}` escapes the sandbox root"),
                        path: raw.clone(),
                    });
                }
                break;
            }
            ancestor = a.parent();
        }
    }
    Ok(normalized)
}

#[cfg(not(target_arch = "wasm32"))]
fn require_cap(state: &SysState, cap: Cap, path: &str) -> Result<(), SysErr> {
    let allowed = match cap {
        Cap::Read => state.cap_read,
        Cap::Write => state.cap_write,
        Cap::Delete => state.cap_delete,
        Cap::Traverse => state.cap_traverse,
    };
    if allowed {
        Ok(())
    } else {
        let name = match cap {
            Cap::Read => "read",
            Cap::Write => "write",
            Cap::Delete => "delete",
            Cap::Traverse => "traverse",
        };
        Err(SysErr {
            kind: "PermissionDenied",
            message: format!("operation requires the `{name}` capability"),
            path: path.to_string(),
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn stat_value(path: &Path, follow: bool) -> Result<JsonValue, SysErr> {
    let raw = path.to_string_lossy().to_string();
    let meta = if follow {
        fs::metadata(path)
    } else {
        fs::symlink_metadata(path)
    }
    .map_err(|e| map_io_err(&e, &raw))?;
    let modified = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    #[cfg(windows)]
    let permissions: u32 = if meta.permissions().readonly() {
        0o444
    } else {
        0o644
    };
    #[cfg(unix)]
    let permissions: u32 = {
        use std::os::unix::fs::PermissionsExt;
        meta.permissions().mode()
    };
    let ft = meta.file_type();
    Ok(json_obj(vec![
        ("size", JsonValue::from(meta.len())),
        ("is_file", JsonValue::Bool(ft.is_file())),
        ("is_dir", JsonValue::Bool(ft.is_dir())),
        ("is_symlink", JsonValue::Bool(ft.is_symlink())),
        ("modified", JsonValue::from(modified)),
        ("permissions", JsonValue::from(permissions)),
    ]))
}

#[cfg(not(target_arch = "wasm32"))]
fn sys_walk(dir: &Path, root: &Path, out: &mut Vec<JsonValue>) -> Result<(), SysErr> {
    let read = fs::read_dir(dir).map_err(|e| map_io_err(&e, &dir.to_string_lossy()))?;
    let mut entries: Vec<PathBuf> = read.flatten().map(|e| e.path()).collect();
    entries.sort();
    for entry in entries {
        let rel = entry
            .strip_prefix(root)
            .unwrap_or(&entry)
            .to_string_lossy()
            .replace('\\', "/");
        out.push(JsonValue::String(rel));
        if entry.is_dir() {
            sys_walk(&entry, root, out)?;
        }
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn monotonic_base() -> Instant {
    static BASE: OnceLock<Instant> = OnceLock::new();
    *BASE.get_or_init(Instant::now)
}

#[cfg(not(target_arch = "wasm32"))]
fn sys_call_native<H: Host>(
    vm: &mut Vm<H>,
    op: &str,
    args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    let mut state = sys_state().lock().unwrap();
    let arg_str = |i: usize| -> R<String> {
        as_str(&arg(args, i, module, span)?, module, span)
    };
    let result: Result<Value, SysErr> = (|| -> Result<Value, SysErr> {
        match op {
            // ---- path helpers -------------------------------------------------
            "sys.fs_normalize" => {
                let input = arg_str(0)?;
                let resolved = resolve(&state, &input, false)?;
                Ok(sys_ok(JsonValue::String(resolved.to_string_lossy().to_string())))
            }
            "sys.fs_join" => {
                let a = arg_str(0)?;
                let b = arg_str(1)?;
                let joined = lexical_normalize(&Path::new(&state.root).join(a).join(b));
                Ok(sys_ok(JsonValue::String(joined.to_string_lossy().to_string())))
            }
            "sys.fs_is_absolute" => {
                let input = arg_str(0)?;
                Ok(sys_ok(JsonValue::Bool(Path::new(&input).is_absolute())))
            }
            "sys.fs_root" => Ok(sys_ok(JsonValue::String(
                state.root.to_string_lossy().to_string(),
            ))),
            "sys.fs_set_root" => {
                let input = arg_str(0)?;
                let p = fs::canonicalize(&input).map_err(|e| map_io_err(&e, &input))?;
                if !p.exists() {
                    return Err(SysErr {
                        kind: "NotFound",
                        message: "sandbox root does not exist".to_string(),
                        path: input,
                    });
                }
                state.root = p.clone();
                Ok(sys_ok(JsonValue::String(p.to_string_lossy().to_string())))
            }

            // ---- read / write -------------------------------------------------
            "sys.fs_read_text" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Read, &input)?;
                let path = resolve(&state, &input, true)?;
                let text = fs::read_to_string(&path).map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::String(text)))
            }
            "sys.fs_read_bytes" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Read, &input)?;
                let path = resolve(&state, &input, true)?;
                let bytes = fs::read(&path).map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::String(hex::encode(bytes))))
            }
            "sys.fs_write_text" => {
                let input = arg_str(0)?;
                let text = arg_str(1)?;
                require_cap(&state, Cap::Write, &input)?;
                let path = resolve(&state, &input, false)?;
                fs::write(&path, text).map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_write_bytes" => {
                let input = arg_str(0)?;
                let hex = arg_str(1)?;
                require_cap(&state, Cap::Write, &input)?;
                let bytes = hex::decode(hex.trim()).map_err(|e| SysErr {
                    kind: "InvalidPath",
                    message: format!("invalid hex payload: {e}"),
                    path: input.clone(),
                })?;
                let path = resolve(&state, &input, false)?;
                fs::write(&path, bytes).map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_append_text" => {
                let input = arg_str(0)?;
                let text = arg_str(1)?;
                require_cap(&state, Cap::Write, &input)?;
                let path = resolve(&state, &input, false)?;
                let mut file = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .map_err(|e| map_io_err(&e, &input))?;
                file.write_all(text.as_bytes()).map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_write_text_atomic" => {
                let input = arg_str(0)?;
                let text = arg_str(1)?;
                require_cap(&state, Cap::Write, &input)?;
                let path = resolve(&state, &input, false)?;
                let parent = path.parent().ok_or_else(|| SysErr {
                    kind: "InvalidPath",
                    message: "file has no parent directory".to_string(),
                    path: input.clone(),
                })?;
                fs::create_dir_all(parent).map_err(|e| map_io_err(&e, &input))?;
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let tmp = parent.join(format!(
                    ".{}.tmp-{}-{}",
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("file"),
                    stamp,
                    state.next_id
                ));
                state.next_id += 1;
                {
                    let mut file = File::create(&tmp).map_err(|e| map_io_err(&e, &input))?;
                    file.write_all(text.as_bytes())
                        .map_err(|e| map_io_err(&e, &input))?;
                    file.sync_all().map_err(|e| map_io_err(&e, &input))?;
                }
                fs::rename(&tmp, &path).map_err(|e| {
                    let _ = fs::remove_file(&tmp);
                    map_io_err(&e, &input)
                })?;
                Ok(sys_ok(JsonValue::Null))
            }

            // ---- streaming ----------------------------------------------------
            "sys.fs_open_reader" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Read, &input)?;
                let path = resolve(&state, &input, true)?;
                let file = File::open(&path).map_err(|e| map_io_err(&e, &input))?;
                let id = state.next_id;
                state.next_id += 1;
                state.streams.insert(id, StreamSlot::Reader(file));
                Ok(sys_ok(JsonValue::from(id)))
            }
            "sys.fs_open_writer" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Write, &input)?;
                let path = resolve(&state, &input, false)?;
                let file = File::create(&path).map_err(|e| map_io_err(&e, &input))?;
                let id = state.next_id;
                state.next_id += 1;
                state.streams.insert(id, StreamSlot::Writer(file));
                Ok(sys_ok(JsonValue::from(id)))
            }
            "sys.fs_open_append" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Write, &input)?;
                let path = resolve(&state, &input, false)?;
                let file = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .map_err(|e| map_io_err(&e, &input))?;
                let id = state.next_id;
                state.next_id += 1;
                state.streams.insert(id, StreamSlot::Append(file));
                Ok(sys_ok(JsonValue::from(id)))
            }
            "sys.fs_read_chunk" => {
                let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
                let max = as_i64(&arg(args, 1, module, span)?, module, span)?;
                let slot = state.streams.get_mut(&handle).ok_or_else(|| SysErr {
                    kind: "InvalidPath",
                    message: "unknown reader/writer handle".to_string(),
                    path: String::new(),
                })?;
                let StreamSlot::Reader(file) = slot else {
                    return Err(SysErr {
                        kind: "InvalidPath",
                        message: "handle is not a reader".to_string(),
                        path: String::new(),
                    });
                };
                let mut buf = vec![0u8; (max.max(1) as usize).min(1 << 20)];
                let n = file.read(&mut buf).map_err(|e| SysErr {
                    kind: "IoError",
                    message: e.to_string(),
                    path: String::new(),
                })?;
                let eof = n == 0;
                buf.truncate(n);
                Ok(sys_ok(json_obj(vec![
                    ("data", JsonValue::String(String::from_utf8_lossy(&buf).to_string())),
                    ("eof", JsonValue::Bool(eof)),
                ])))
            }
            "sys.fs_write_chunk" => {
                let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
                let data = arg_str(1)?;
                let slot = state.streams.get_mut(&handle).ok_or_else(|| SysErr {
                    kind: "InvalidPath",
                    message: "unknown reader/writer handle".to_string(),
                    path: String::new(),
                })?;
                match slot {
                    StreamSlot::Writer(file) | StreamSlot::Append(file) => {
                        file.write_all(data.as_bytes()).map_err(|e| SysErr {
                            kind: "IoError",
                            message: e.to_string(),
                            path: String::new(),
                        })?;
                        Ok(sys_ok(JsonValue::from(data.len() as i64)))
                    }
                    StreamSlot::Reader(_) => Err(SysErr {
                        kind: "InvalidPath",
                        message: "handle is not a writer".to_string(),
                        path: String::new(),
                    }),
                }
            }
            "sys.fs_close" => {
                let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
                state.streams.remove(&handle);
                Ok(sys_ok(JsonValue::Null))
            }

            // ---- metadata -----------------------------------------------------
            "sys.fs_stat" => {
                let input = arg_str(0)?;
                let follow = as_bool(&arg(args, 1, module, span)?, module, span)?;
                require_cap(&state, Cap::Read, &input)?;
                let path = resolve(&state, &input, follow)?;
                Ok(sys_ok(stat_value(&path, follow)?))
            }
            "sys.fs_exists" => {
                let input = arg_str(0)?;
                let path = resolve(&state, &input, false);
                Ok(sys_ok(JsonValue::Bool(path.map(|p| p.exists()).unwrap_or(false))))
            }

            // ---- directories --------------------------------------------------
            "sys.fs_mkdir" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Write, &input)?;
                let path = resolve(&state, &input, false)?;
                fs::create_dir(&path).map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_mkdir_all" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Write, &input)?;
                let path = resolve(&state, &input, false)?;
                fs::create_dir_all(&path).map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_remove" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Delete, &input)?;
                let path = resolve(&state, &input, false)?;
                if path.is_dir() {
                    fs::remove_dir(&path)
                } else {
                    fs::remove_file(&path)
                }
                .map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_remove_all" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Delete, &input)?;
                let path = resolve(&state, &input, false)?;
                if path.is_dir() {
                    fs::remove_dir_all(&path)
                } else {
                    fs::remove_file(&path)
                }
                .map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_rename" => {
                let from = arg_str(0)?;
                let to = arg_str(1)?;
                require_cap(&state, Cap::Write, &from)?;
                require_cap(&state, Cap::Write, &to)?;
                let from_path = resolve(&state, &from, false)?;
                let to_path = resolve(&state, &to, false)?;
                fs::rename(&from_path, &to_path).map_err(|e| map_io_err(&e, &from))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_copy" => {
                let from = arg_str(0)?;
                let to = arg_str(1)?;
                require_cap(&state, Cap::Read, &from)?;
                require_cap(&state, Cap::Write, &to)?;
                let from_path = resolve(&state, &from, true)?;
                let to_path = resolve(&state, &to, false)?;
                fs::copy(&from_path, &to_path).map_err(|e| map_io_err(&e, &from))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_walk" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Traverse, &input)?;
                let dir = resolve(&state, &input, false)?;
                let mut out = Vec::new();
                sys_walk(&dir, &dir, &mut out)?;
                Ok(sys_ok(JsonValue::Array(out)))
            }
            "sys.fs_temp_dir" => {
                let prefix = arg_str(0)?;
                require_cap(&state, Cap::Write, "")?;
                let base = state.root.join(".wang-tmp");
                fs::create_dir_all(&base).map_err(|e| map_io_err(&e, ""))?;
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let dir = base.join(format!("{prefix}-{stamp}-{}", state.next_id));
                state.next_id += 1;
                fs::create_dir(&dir).map_err(|e| map_io_err(&e, ""))?;
                Ok(sys_ok(JsonValue::String(dir.to_string_lossy().to_string())))
            }
            "sys.fs_create_temp" => {
                let prefix = arg_str(0)?;
                require_cap(&state, Cap::Write, "")?;
                let base = state.root.join(".wang-tmp");
                fs::create_dir_all(&base).map_err(|e| map_io_err(&e, ""))?;
                let stamp = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let file = base.join(format!("{prefix}-{stamp}-{}", state.next_id));
                state.next_id += 1;
                File::create(&file).map_err(|e| map_io_err(&e, ""))?;
                Ok(sys_ok(JsonValue::String(file.to_string_lossy().to_string())))
            }
            "sys.fs_symlink" => {
                let target = arg_str(0)?;
                let link = arg_str(1)?;
                require_cap(&state, Cap::Write, &link)?;
                let link_path = resolve(&state, &link, false)?;
                #[cfg(unix)]
                {
                    std::os::unix::fs::symlink(&target, &link_path)
                        .map_err(|e| map_io_err(&e, &link))?;
                }
                #[cfg(windows)]
                {
                    let target_is_dir = Path::new(&target).is_dir();
                    if target_is_dir {
                        std::os::windows::fs::symlink_dir(&target, &link_path)
                    } else {
                        std::os::windows::fs::symlink_file(&target, &link_path)
                    }
                    .map_err(|e| map_io_err(&e, &link))?;
                }
                Ok(sys_ok(JsonValue::Null))
            }

            // ---- locks --------------------------------------------------------
            "sys.fs_lock_exclusive" => {
                let input = arg_str(0)?;
                require_cap(&state, Cap::Write, &input)?;
                let path = resolve(&state, &input, false)?;
                // Process-local advisory lock only. Cross-process OS file locks
                // are [partial] on this toolchain: the slot keeps the file open
                // as a hold, but no flock/LockFileEx is taken yet.
                if state.locks.values().any(|slot| slot.path == input) {
                    return Err(SysErr {
                        kind: "AlreadyExists",
                        message: format!("`{input}` is already locked"),
                        path: input.clone(),
                    });
                }
                let file = File::create(&path).map_err(|e| map_io_err(&e, &input))?;
                let id = state.next_id;
                state.next_id += 1;
                state.locks.insert(
                    id,
                    LockSlot {
                        path: input.clone(),
                        file: Some(file),
                    },
                );
                Ok(sys_ok(JsonValue::from(id)))
            }
            "sys.fs_unlock" => {
                let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
                state.locks.remove(&handle);
                Ok(sys_ok(JsonValue::Null))
            }

            // ---- capabilities -------------------------------------------------
            "sys.fs_grant" => {
                let cap = arg_str(0)?;
                match cap.as_str() {
                    "read" => state.cap_read = true,
                    "write" => state.cap_write = true,
                    "delete" => state.cap_delete = true,
                    "traverse" => state.cap_traverse = true,
                    "all" => {
                        state.cap_read = true;
                        state.cap_write = true;
                        state.cap_delete = true;
                        state.cap_traverse = true;
                    }
                    other => {
                        return Err(SysErr {
                            kind: "InvalidPath",
                            message: format!("unknown capability `{other}`"),
                            path: String::new(),
                        })
                    }
                }
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_revoke" => {
                let cap = arg_str(0)?;
                match cap.as_str() {
                    "read" => state.cap_read = false,
                    "write" => state.cap_write = false,
                    "delete" => state.cap_delete = false,
                    "traverse" => state.cap_traverse = false,
                    "all" => {
                        state.cap_read = false;
                        state.cap_write = false;
                        state.cap_delete = false;
                        state.cap_traverse = false;
                    }
                    other => {
                        return Err(SysErr {
                            kind: "InvalidPath",
                            message: format!("unknown capability `{other}`"),
                            path: String::new(),
                        })
                    }
                }
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.fs_caps" => {
                let mut caps = Vec::new();
                if state.cap_read {
                    caps.push(JsonValue::String("read".to_string()));
                }
                if state.cap_write {
                    caps.push(JsonValue::String("write".to_string()));
                }
                if state.cap_delete {
                    caps.push(JsonValue::String("delete".to_string()));
                }
                if state.cap_traverse {
                    caps.push(JsonValue::String("traverse".to_string()));
                }
                Ok(sys_ok(JsonValue::Array(caps)))
            }

            // ---- os -----------------------------------------------------------
            "sys.os_env" => {
                let name = arg_str(0)?;
                Ok(sys_ok(JsonValue::String(vm.host().env(&name).unwrap_or_default())))
            }
            "sys.os_env_all" => {
                let mut pairs = Vec::new();
                for (k, v) in std::env::vars() {
                    pairs.push(JsonValue::Array(vec![
                        JsonValue::String(k),
                        JsonValue::String(v),
                    ]));
                }
                Ok(sys_ok(JsonValue::Array(pairs)))
            }
            "sys.os_args" => {
                let args: Vec<JsonValue> = vm
                    .host()
                    .args()
                    .into_iter()
                    .map(JsonValue::String)
                    .collect();
                Ok(sys_ok(JsonValue::Array(args)))
            }
            "sys.os_cwd" => {
                let cwd = std::env::current_dir()
                    .map(|p| p.to_string_lossy().to_string())
                    .unwrap_or_default();
                Ok(sys_ok(JsonValue::String(cwd)))
            }
            "sys.os_set_cwd" => {
                let input = arg_str(0)?;
                let path = resolve(&state, &input, false)?;
                std::env::set_current_dir(&path).map_err(|e| map_io_err(&e, &input))?;
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.os_exit" => {
                let code = as_i64(&arg(args, 0, module, span)?, module, span)?;
                std::process::exit(code as i32);
            }
            "sys.os_now_ms" => Ok(sys_ok(JsonValue::from(vm.host().now_ms()))),
            "sys.os_monotonic_ms" => {
                let elapsed = monotonic_base().elapsed();
                Ok(sys_ok(JsonValue::from(elapsed.as_millis() as i64)))
            }
            "sys.os_locale" => {
                let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
                    .iter()
                    .find_map(|k| std::env::var(k).ok())
                    .unwrap_or_else(|| "C".to_string());
                Ok(sys_ok(JsonValue::String(locale)))
            }
            "sys.os_stdio_write" => {
                let stream = arg_str(0)?;
                let text = arg_str(1)?;
                if stream == "stderr" {
                    vm.host().eprint(&text);
                } else {
                    vm.host().print(&text);
                }
                Ok(sys_ok(JsonValue::Null))
            }
            "sys.os_platform" => Ok(sys_ok(JsonValue::String(std::env::consts::OS.to_string()))),

            other => Err(SysErr {
                kind: "IoError",
                message: format!("unknown sys primitive `{other}`"),
                path: String::new(),
            }),
        }
    })();
    match result {
        Ok(value) => Ok(value),
        Err(e) => Ok(sys_err_value(e.kind, e.message, e.path)),
    }
}

#[cfg(target_arch = "wasm32")]
fn sys_call_wasm<H: Host>(
    _vm: &mut Vm<H>,
    op: &str,
    _args: &[Value],
    _module: usize,
    _span: Span,
) -> R<Value> {
    Ok(sys_err_value(
        "Unsupported",
        format!("`{op}` is not available in the WebAssembly runtime"),
        String::new(),
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn fs_call<H: Host>(
    _vm: &mut Vm<H>,
    op: &str,
    args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    use std::path::Path;
    let path_arg = || -> R<String> {
        let value = args
            .first()
            .cloned()
            .ok_or_else(|| err(module, span, "missing path argument"))?;
        as_str(&value, module, span)
    };
    match op {
        "read_to_string" => {
            let path = path_arg()?;
            std::fs::read_to_string(&path)
                .map(Value::str)
                .map_err(|e| err(module, span, format!("fs.read_to_string({}): {}", path, e)))
        }
        "write_string" => {
            let path = path_arg()?;
            let text = as_str(&arg(args, 1, module, span)?, module, span)?;
            std::fs::write(&path, text)
                .map_err(|e| err(module, span, format!("fs.write_string({}): {}", path, e)))?;
            Ok(Value::Void)
        }
        "exists" => Ok(Value::Bool(Path::new(&path_arg()?).exists())),
        "remove" => {
            let path = path_arg()?;
            let p = Path::new(&path);
            let result = if p.is_dir() {
                std::fs::remove_dir_all(p)
            } else {
                std::fs::remove_file(p)
            };
            result.map_err(|e| err(module, span, format!("fs.remove({}): {}", path, e)))?;
            Ok(Value::Void)
        }
        "create_dir_all" => {
            let path = path_arg()?;
            std::fs::create_dir_all(&path)
                .map_err(|e| err(module, span, format!("fs.create_dir_all({}): {}", path, e)))?;
            Ok(Value::Void)
        }
        "list_dir" => {
            let path = path_arg()?;
            let mut entries = Vec::new();
            let read = std::fs::read_dir(&path)
                .map_err(|e| err(module, span, format!("fs.list_dir({}): {}", path, e)))?;
            for entry in read.flatten() {
                entries.push(entry.file_name().to_string_lossy().to_string());
            }
            entries.sort();
            Ok(Value::array(entries.into_iter().map(Value::str).collect()))
        }
        "cwd" => Ok(Value::str(
            std::env::current_dir()
                .map(|p| p.display().to_string())
                .unwrap_or_default(),
        )),
        "canonicalize" => {
            let path = path_arg()?;
            std::fs::canonicalize(&path)
                .map(|p| Value::str(p.display().to_string()))
                .map_err(|e| err(module, span, format!("fs.canonicalize({}): {}", path, e)))
        }
        _ => Err(err(module, span, format!("unknown fs function `{}`", op))),
    }
}

#[cfg(target_arch = "wasm32")]
fn fs_call<H: Host>(
    _vm: &mut Vm<H>,
    op: &str,
    _args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    Err(err(
        module,
        span,
        format!("`fs.{}` is not available in the WebAssembly runtime", op),
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn net_call<H: Host>(
    vm: &mut Vm<H>,
    name: &str,
    args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    let map_err = |e: String| err(module, span, e);
    match name {
        "net.tcp_listen" => {
            let addr = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.tcp_listen(&addr).map_err(map_err)?))
        }
        "net.tcp_accept" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.tcp_accept(handle).map_err(map_err)?))
        }
        "net.tcp_connect" => {
            let addr = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.tcp_connect(&addr).map_err(map_err)?))
        }
        "net.tcp_send" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let data = as_str(&arg(args, 1, module, span)?, module, span)?;
            Ok(Value::Int(
                vm.net.tcp_send(handle, &data).map_err(map_err)? as i64
            ))
        }
        "net.tcp_send_hex" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let encoded = as_str(&arg(args, 1, module, span)?, module, span)?;
            let data = hex::decode(encoded.trim())
                .map_err(|e| err(module, span, format!("net.tcp_send_hex: {}", e)))?;
            Ok(Value::Int(
                vm.net.tcp_send_bytes(handle, &data).map_err(map_err)? as i64,
            ))
        }
        "net.tcp_recv" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let max = as_i64(&arg(args, 1, module, span)?, module, span)?;
            Ok(Value::str(
                vm.net.tcp_recv(handle, max as i32).map_err(map_err)?,
            ))
        }
        "net.tcp_recv_hex" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let max = as_i64(&arg(args, 1, module, span)?, module, span)?;
            let bytes = vm.net.tcp_recv_bytes(handle, max as i32).map_err(map_err)?;
            Ok(Value::str(hex::encode(bytes)))
        }
        "net.udp_bind" => {
            let addr = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.udp_bind(&addr).map_err(map_err)?))
        }
        "net.udp_send" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let addr = as_str(&arg(args, 1, module, span)?, module, span)?;
            let data = as_str(&arg(args, 2, module, span)?, module, span)?;
            Ok(Value::Int(
                vm.net.udp_send(handle, &addr, &data).map_err(map_err)? as i64,
            ))
        }
        "net.udp_recv" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let max = as_i64(&arg(args, 1, module, span)?, module, span)?;
            Ok(Value::str(
                vm.net.udp_recv(handle, max as i32).map_err(map_err)?,
            ))
        }
        "net.close" | "ws.close" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            vm.net.close(handle).map_err(map_err)?;
            Ok(Value::Void)
        }
        "net.set_timeout" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let ms = as_i64(&arg(args, 1, module, span)?, module, span)?;
            vm.net.set_timeout(handle, ms as i32).map_err(map_err)?;
            Ok(Value::Void)
        }
        "net.local_addr" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::str(vm.net.local_addr(handle).map_err(map_err)?))
        }
        "net.peer_addr" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::str(vm.net.peer_addr(handle).map_err(map_err)?))
        }
        "ws.connect" => {
            let url = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.ws_connect(&url).map_err(map_err)?))
        }
        "ws.listen" => {
            let addr = as_str(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.ws_listen(&addr).map_err(map_err)?))
        }
        "ws.accept" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Int(vm.net.ws_accept(handle).map_err(map_err)?))
        }
        "ws.send" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            let data = as_str(&arg(args, 1, module, span)?, module, span)?;
            vm.net.ws_send(handle, &data).map_err(map_err)?;
            Ok(Value::Void)
        }
        "ws.recv" => {
            let handle = as_i64(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::str(vm.net.ws_recv(handle).map_err(map_err)?))
        }
        _ => Err(err(
            module,
            span,
            format!("unknown network function `{}`", name),
        )),
    }
}

#[cfg(target_arch = "wasm32")]
fn net_call<H: Host>(
    _vm: &mut Vm<H>,
    name: &str,
    _args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    Err(err(
        module,
        span,
        format!("`{}` is not available in the WebAssembly runtime", name),
    ))
}
