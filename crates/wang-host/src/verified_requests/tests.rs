use super::*;
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::Duration;

const MANIFEST: &str = r#"
[package]
name = "battle_rules"
stable_id = "test.battle.rules"
version = "1.0.0"
entry = "main.wang"
"#;

const GOOD: &str = r#"
@WangSymbol(id = "damage")
pub fn damage(input: int64) -> int64 { return input + Time.NowMs(); }
"#;

fn single(manifest: &str, code: &str) -> TrustedSnapshot {
    TrustedSnapshot::new(manifest.into(), vec![("main.wang".into(), code.into())]).unwrap()
}

fn graph(second: bool) -> TrustedSnapshot {
    let (entry, logic) = if second {
        (r#"import "other.wang" as other; import "logic.wang" as logic;"#, r#"
fn stamp() -> int64 { return Time.NowMs(); }

@WangSymbol(id = "damage")
pub fn damage_new(input: int64) -> int64 { return input + stamp() + 200; }
"#)
    } else {
        (r#"import "logic.wang" as logic; import "other.wang" as other;"#, r#"
fn stamp() -> int64 { return Time.NowMs(); }

@WangSymbol(id = "damage")
pub fn damage_old(input: int64) -> int64 { return input + stamp() + 100; }
"#)
    };
    TrustedSnapshot::new(MANIFEST.into(), vec![
        ("main.wang".into(), entry.into()),
        ("logic.wang".into(), logic.into()),
        ("other.wang".into(), "pub fn harmless() -> int64 { return 1; }".into()),
    ]).unwrap()
}

fn rejected<T>(result: Result<T, Vec<Diagnostic>>, code: &str) {
    let Err(errors) = result else { panic!("expected {code}") };
    assert!(errors.iter().any(|err| err.code.as_deref() == Some(code)), "{errors:?}");
}

fn symbol(service: &VerifiedRequestService) -> String {
    let mut symbols = service.symbols();
    let only = symbols.next().unwrap().to_owned();
    assert!(only.starts_with("wsym1:"));
    assert!(symbols.next().is_none());
    only
}

#[test]
fn old_in_wang_call_survives_publication_and_retires_after_return() {
    const WAIT: Duration = Duration::from_secs(8);
    let mut service = open_verified_request_service(graph(false)).unwrap();
    let v1 = service.generation();
    let id = symbol(&service);
    let offer = service.prepare(graph(true)).unwrap();
    let first = service.begin(&id, vec![Scalar::I64(7)]).unwrap();
    let (entered, old_in_wang) = sync_channel(1);
    let (release, released) = sync_channel(1);

    thread::scope(|scope| {
        // Only the immutable graph and typed scalars cross this OS thread.
        let old = scope.spawn(move || {
            let mut entered = Some(entered);
            first.run(move || {
                // This is reached by Time.NowMs in the actual nested Wang
                // frame. No artificial pause before VM construction.
                entered.take().expect("exactly one old clock call")
                    .try_send(()).expect("announce old frame");
                released.recv_timeout(WAIT).expect("release the old Wang frame");
                10
            })
        });

        old_in_wang.recv_timeout(WAIT).expect("old call reached its Wang clock instruction");
        assert!(!old.is_finished(), "old call must still have a live frame");
        let (v2, retirement) = service.commit(offer).unwrap();
        assert_eq!(v2.number, v1.number + 1);
        assert_ne!(v2.revision, v1.revision);
        assert_eq!(symbol(&service), id);
        assert!(!retirement.is_retired());

        // A new named request finishes in this same process while the old
        // call is still inside its owner clock. No mutable VM is shared.
        let follow = service.begin(&id, vec![Scalar::I64(7)]).unwrap();
        assert_eq!(follow.run(|| 20).unwrap(), (v2, Some(Scalar::I64(227))));
        assert!(!old.is_finished());
        assert!(!retirement.is_retired());

        release.try_send(()).expect("one bounded release");
        assert_eq!(old.join().unwrap().unwrap(), (v1, Some(Scalar::I64(117))));
        assert!(retirement.is_retired());
    });
}

#[test]
fn rejects_state_signature_and_unapproved_clock_before_publication() {
    let service = open_verified_request_service(single(MANIFEST, GOOD)).unwrap();
    let generation = service.generation();
    let id = symbol(&service);

    // Each refusal is at checking/preparation only. None of these graphs
    // is installed, and not even the uncalled helpers get an exemption.
    let state = format!("hot var n: int64 = 1;\n{GOOD}");
    rejected(service.prepare(single(MANIFEST, &state)), "E_SESSION_REQUEST_SHAPE");
    let wall_clock = format!("fn not_called() -> int64 {{ return Time.NowUs(); }}\n{GOOD}");
    rejected(service.prepare(single(MANIFEST, &wall_clock)), "E_SESSION_REQUEST_SHAPE");
    let sleep = format!("fn not_called() {{ Time.SleepMs(0); }}\n{GOOD}");
    rejected(service.prepare(single(MANIFEST, &sleep)), "E_SESSION_REQUEST_SHAPE");
    let console = format!("fn not_called() {{ Io.Println(\"not run\"); }}\n{GOOD}");
    rejected(service.prepare(single(MANIFEST, &console)), "E_MODULE_DENIED");
    let task = format!("fn job() {{}}\nfn not_called() {{ Task.Launch(job); }}\n{GOOD}");
    rejected(service.prepare(single(MANIFEST, &task)), "E_MODULE_DENIED");
    let external = format!("extern fn foreign_tick() -> int64;\n{GOOD}");
    rejected(service.prepare(single(MANIFEST, &external)), "E_SESSION_SNAPSHOT");
    let denied = format!("{MANIFEST}\n[modules]\nallow = [\"Time\"]\ndeny = [\"Time\"]\n");
    rejected(service.prepare(single(&denied, GOOD)), "E_MODULE_DENIED");
    let different_signature = r#"
@WangSymbol(id = "damage")
pub fn damage(input: bool) -> int64 {
    if (input) { return 1; }
    return 0;
}
"#;
    rejected(service.prepare(single(MANIFEST, different_signature)), "E_SESSION_EXPORT");
    rejected(service.begin(&id, vec![Scalar::I32(7)]), "E_SESSION_ARGUMENT");

    assert_eq!(service.generation(), generation);
    let control = service.begin(&id, vec![Scalar::I64(7)]).unwrap();
    assert_eq!(control.run(|| 10).unwrap(), (generation, Some(Scalar::I64(17))));
}

#[test]
fn only_current_owner_can_publish_and_abandoning_a_lease_retires_it() {
    let mut a = open_verified_request_service(single(MANIFEST, GOOD)).unwrap();
    let mut foreign = open_verified_request_service(single(MANIFEST, GOOD)).unwrap();
    let first = a.generation();
    assert_eq!(first, foreign.generation());
    let id = symbol(&a);
    // Identical bytes are not an authorization token.
    let offer = a.prepare(single(MANIFEST, GOOD)).unwrap();
    rejected(foreign.commit(offer), "E_SESSION_STALE");
    assert_eq!(foreign.generation(), first);
    let stale = a.prepare(single(MANIFEST, GOOD)).unwrap();
    let selected = a.begin(&id, vec![Scalar::I64(0)]).unwrap();
    // Narrow authority without clock use. Attempting to widen it again must
    // be refused even though the source with a clock is otherwise valid.
    let pure = r#"
@WangSymbol(id = "damage")
pub fn damage(input: int64) -> int64 { return input + 1; }
"#;
    let no_clock = format!("{MANIFEST}\n[modules]\ndeny = [\"Time\"]\n");
    let valid = a.prepare(single(&no_clock, pure)).unwrap();
    let (next, retired) = a.commit(valid).unwrap();
    assert!(!retired.is_retired());
    rejected(a.commit(stale), "E_SESSION_STALE");
    rejected(a.prepare(single(MANIFEST, GOOD)), "E_HOT_RELOAD_POLICY_WIDEN");
    assert_eq!(a.generation(), next);
    drop(selected);
    assert!(retired.is_retired());
    assert_eq!(
        a.begin(&id, vec![Scalar::I64(0)]).unwrap()
            .run(|| panic!("pure service must not use the host clock")).unwrap(),
        (next, Some(Scalar::I64(1))),
    );
}
