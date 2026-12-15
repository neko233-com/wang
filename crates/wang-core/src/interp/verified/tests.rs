use super::*;
use crate::BufferHost;
use std::rc::Rc;

const MANIFEST: &str = r#"
[package]
name = "app"
stable_id = "test.app"
version = "1.0.0"
entry = "src/main.wang"
[modules]
allow = ["Io"]
"#;

// Independent existing disk-query vector in wang-cli/tests/stable_symbols.rs.
// The signature and function spelling do not form part of the durable ID.
const SERVICE: &str = "wsym1:ac724da5873eb93e261b1f5f68c96c77d8ed15d0f71d9675af4d025f7b95d627";
const COUNTER: &str = r#"
hot var n: int = 10;
@WangSymbol(id = "entrypoint")
pub fn increment() -> int { n += 1; return n; }
"#;

fn input(manifest: &str, text: &str) -> TrustedSnapshot {
    TrustedSnapshot::new(manifest.into(), vec![("src/main.wang".into(), text.into())]).unwrap()
}

fn rejected<T>(result: Result<T, Vec<Diagnostic>>, expected: &str) {
    let Err(errors) = result else { panic!("expected {expected}") };
    assert!(errors.iter().any(|e| e.code.as_deref() == Some(expected)), "{errors:?}");
}

fn graph(next: bool) -> TrustedSnapshot {
    let (imports, entry, worker) = if next {
        (
            r#"import "other.wang" as aux; import "worker.wang" as service;"#,
            "latest",
            r#"hot var n: int = 99;
            @WangSymbol(id = "worker") pub fn added() -> int { n += 10; return n; }"#,
        )
    } else {
        (
            r#"import "worker.wang" as service; import "other.wang" as aux;"#,
            "earlier",
            r#"hot var n: int = 10;
            @WangSymbol(id = "worker") pub fn value() -> int { n += 1; return n; }"#,
        )
    };
    let method = if next { "added" } else { "value" };
    let main = format!(r#"{imports}
        @WangSymbol(id = "entrypoint")
        pub fn {entry}() -> int {{ return service.{method}() + aux.value(); }}"#);
    let manifest = if next { MANIFEST.replace("\"app\"", "\"renamed\"") } else { MANIFEST.into() };
    TrustedSnapshot::new(manifest, vec![
        ("src/main.wang".into(), main),
        ("src/worker.wang".into(), worker.into()),
        ("src/other.wang".into(), "pub fn value() -> int { return 1; }".into()),
    ]).unwrap()
}

#[test]
fn binds_the_checked_declaration_and_migrates_the_latest_value_after_reorder() {
    let mut session = VerifiedHotSession::open(BufferHost::new(), graph(false)).unwrap();
    let first = session.generation();
    let retired = Arc::downgrade(session.vm.project().unwrap());
    let worker = session.symbols().find(|&id| id != SERVICE).unwrap().to_owned();
    assert_eq!(session.index.services[&worker].module, 1);
    let offer = session.prepare(graph(true)).unwrap();
    assert_eq!(session.generation(), first);
    assert_eq!(session.call(SERVICE, vec![]).unwrap(), Some(Scalar::I64(12)));
    let current = session.commit(offer).unwrap();
    assert_eq!(current.number, 2);
    assert_ne!(current.revision, first.revision);
    assert!(retired.upgrade().is_none());
    assert_eq!(session.index.services[&worker].module, 2);
    assert_eq!(session.call(SERVICE, vec![]).unwrap(), Some(Scalar::I64(22)));
    assert_eq!(session.call(&worker, vec![]).unwrap(), Some(Scalar::I64(31)));
}

struct Owner(Rc<()>);

impl Host for Owner {
    fn print(&mut self, _: &str) { panic!("unexpected host output") }
    fn eprint(&mut self, _: &str) { panic!("unexpected host diagnostic") }
    fn now_ms(&mut self) -> i64 { 0 }
}

#[test]
fn equal_bytes_do_not_authorize_a_foreign_or_superseded_offer() {
    let fresh = || input(MANIFEST, COUNTER);
    let owner = Owner(Rc::new(()));
    let witness = Rc::downgrade(&owner.0);
    let mut a = VerifiedHotSession::open(owner, fresh()).unwrap();
    let mut b = VerifiedHotSession::open(Owner(Rc::new(())), fresh()).unwrap();
    let initial = a.generation();
    let old = Arc::downgrade(a.vm.project().unwrap());
    let stale = a.prepare(fresh()).unwrap();
    let abandoned = Arc::downgrade(&stale.next.program);
    let foreign = a.prepare(fresh()).unwrap();
    rejected(b.commit(foreign), "E_SESSION_STALE");
    assert_eq!(b.generation(), initial);
    let current = a.prepare(fresh()).unwrap();
    assert_eq!(a.commit(current).unwrap().revision, initial.revision);
    assert!(old.upgrade().is_none());
    rejected(a.commit(stale), "E_SESSION_STALE");
    assert!(abandoned.upgrade().is_none());
    assert_eq!(a.generation().number, 2);
    assert_eq!(a.call(SERVICE, vec![]).unwrap(), Some(Scalar::I64(11)));
    let pending = a.prepare(fresh()).unwrap();
    let live = Arc::downgrade(a.vm.project().unwrap());
    assert!(witness.upgrade().is_some());
    drop(a);
    assert!(live.upgrade().is_none());
    assert!(witness.upgrade().is_none());
    rejected(b.commit(pending), "E_SESSION_STALE");
    assert_eq!(b.call(SERVICE, vec![]).unwrap(), Some(Scalar::I64(11)));
}

#[test]
fn rejects_contract_and_authority_changes_without_publishing_or_resetting_state() {
    let mut s = VerifiedHotSession::open(BufferHost::new(), input(MANIFEST, COUNTER)).unwrap();
    let old = s.generation();
    assert_eq!(s.call(SERVICE, vec![]).unwrap(), Some(Scalar::I64(11)));
    for manifest in [
        MANIFEST.replace("test.app", "test.other"),
        MANIFEST.replace("1.0.0", "1.0.1"),
    ] {
        rejected(s.prepare(input(&manifest, COUNTER)), "E_SESSION_IDENTITY");
    }
    let wider = MANIFEST.replace("[\"Io\"]", "[\"Io\", \"Math\"]");
    rejected(s.prepare(input(&wider, COUNTER)), "E_HOT_RELOAD_POLICY_WIDEN");
    let denied = format!("{MANIFEST}deny = [\"Io\"]\n");
    let printing = COUNTER.replace("n += 1;", "Io.Println(1); n += 1;");
    rejected(s.prepare(input(&denied, &printing)), "E_MODULE_DENIED");
    for text in [
        COUNTER.replace("entrypoint", "another"),
        COUNTER.replace("increment()", "increment(x: int32)"),
        COUNTER.replace("-> int { n += 1; return n;", "-> int32 { return 1;"),
    ] {
        rejected(s.prepare(input(MANIFEST, &text)), "E_SESSION_EXPORT");
    }
    for text in [
        COUNTER.replace("hot var", "var"),
        COUNTER.replace("n: int", "n: int32").replace("n += 1; return n;", "return 1;"),
        COUNTER.replace("10;", "load_counter(); fn load_counter() -> int { Io.Println(7); return 10; }"),
    ] {
        rejected(s.prepare(input(MANIFEST, &text)), "E_SESSION_STATE");
    }
    assert!(s.vm.host().take_out().is_empty());
    assert_eq!(s.generation(), old);
    assert_eq!(s.call(SERVICE, vec![]).unwrap(), Some(Scalar::I64(12)));
    let retry = s.prepare(input(MANIFEST, &COUNTER.replace("+= 1", "+= 3"))).unwrap();
    assert_eq!(s.commit(retry).unwrap().number, 2);
    assert_eq!(s.call(SERVICE, vec![]).unwrap(), Some(Scalar::I64(15)));
}

#[test]
fn scalar_channels_do_not_coerce_argument_width_or_use_display_names() {
    let echo = |ty: &str| format!(
        r#"@WangSymbol(id = "entrypoint") pub fn echo(v: {ty}) -> {ty} {{ return v; }}"#
    );
    let mut s = VerifiedHotSession::open(BufferHost::new(), input(MANIFEST, &echo("int8"))).unwrap();
    rejected(s.call("echo", vec![Scalar::I8(3)]), "E_SESSION_EXPORT");
    rejected(s.call(SERVICE, vec![]), "E_SESSION_ARGUMENT");
    rejected(s.call(SERVICE, vec![Scalar::I64(3)]), "E_SESSION_ARGUMENT");
    rejected(s.call(SERVICE, vec![Scalar::U8(3)]), "E_SESSION_ARGUMENT");
    assert_eq!(s.call(SERVICE, vec![Scalar::I8(3)]).unwrap(), Some(Scalar::I8(3)));
    rejected(s.prepare(input(MANIFEST, &echo("int16"))), "E_SESSION_EXPORT");
    for (ty, value) in [
        ("bool", Scalar::Bool(true)),
        ("uint64", Scalar::U64(u64::MAX)),
        ("float32", Scalar::F32(1.25)),
        ("string", Scalar::Str("温\0度".into())),
    ] {
        let mut host = VerifiedHotSession::open(BufferHost::new(), input(MANIFEST, &echo(ty))).unwrap();
        assert_eq!(host.call(SERVICE, vec![value.clone()]).unwrap(), Some(value));
    }
}

#[test]
fn sealed_input_requires_one_canonical_reachable_file_graph() {
    for name in ["", "/app.wang", "../out.wang", "./app.wang", "a//b.wang", "a\\b.wang", "D:/app.wang"] {
        let named = MANIFEST.replace("\"src/main.wang\"", &format!("'{name}'"));
        assert!(TrustedSnapshot::new(named, vec![(name.into(), COUNTER.into())]).is_err());
    }
    let main = ("src/main.wang".to_string(), COUNTER.to_string());
    assert!(TrustedSnapshot::new(MANIFEST.into(), vec![main.clone(), main.clone()]).is_err());
    assert!(TrustedSnapshot::new(MANIFEST.into(), vec![main.clone(); 1025]).is_err());
    for section in ["[dependencies.extra]\npath = 'neighbor'", "[modules.profiles.dev]", "[build]"] {
        assert!(TrustedSnapshot::new(format!("{MANIFEST}{section}\n"), vec![main.clone()]).is_err());
    }
    let session = VerifiedHotSession::open(BufferHost::new(), input(MANIFEST, COUNTER)).unwrap();
    // No unused file can mask these missing target or package rejections.
    for imports in ["import minstd;", "import \"absent.wang\";"] {
        let source = input(MANIFEST, &format!("{imports}\n{COUNTER}"));
        assert!(session.prepare(source).is_err());
    }
    for imports in [
        "",
        "import \"./plain.wang\";",
        "import \"plain.wang\" as a; import \"plain.wang\" as a;",
    ] {
        let source = TrustedSnapshot::new(MANIFEST.into(), vec![
            ("src/main.wang".into(), format!("{imports}\n{COUNTER}")),
            ("src/plain.wang".into(), "pub fn noop() {}".into()),
        ]).unwrap();
        assert!(session.prepare(source).is_err());
    }
    let all_files = vec![
        ("src/main.wang".to_owned(), format!("import \"plain.wang\" as p;\n{COUNTER}")),
        ("src/plain.wang".to_owned(), "pub fn noop() {}".to_owned()),
    ];
    let mut reverse = all_files.clone();
    reverse.reverse();
    let first = TrustedSnapshot::new(MANIFEST.into(), all_files).unwrap();
    let same = TrustedSnapshot::new(MANIFEST.into(), reverse).unwrap();
    assert_eq!(
        session.prepare(first).unwrap().next.revision,
        session.prepare(same).unwrap().next.revision,
    );
    let duplicate = format!("{COUNTER}\n@WangSymbol(id = \"entrypoint\") pub fn alias() {{}}");
    rejected(session.prepare(input(MANIFEST, &duplicate)), "E_STABLE_SYMBOL");
}
