use super::*;
use std::sync::mpsc::sync_channel;
use std::thread;
use std::time::Duration;

const RULES: &str = r#"
[package]
name = "battle_rules"
stable_id = "test.configured.battle"
version = "1.0.0"
entry = "rules.wang"
"#;
const CONFIG: &str = r#"
[package]
name = "battle_config"
stable_id = "test.configured.balance"
version = "1.0.0"
entry = "balance.wang"
"#;
const OLD: &str = r#"
fn tick() -> int64 { return Time.NowMs(); }

@WangSymbol(id = "damage")
pub fn damage_before(bonus: int64, input: int64, on: bool) -> int64 {
    let t = tick();
    if (on) { return input + bonus + t; }
    return 1000 + input + bonus + t;
}
"#;
const NEXT: &str = r#"
fn tick() -> int64 { return Time.NowMs(); }

@WangSymbol(id = "damage")
pub fn damage_after(bonus: int64, input: int64, on: bool) -> int64 {
    let t = tick();
    if (on) { return 100 + input + bonus * 2 + t; }
    return 200 + input + bonus * 2 + t;
}
"#;
const SCHEMA1: &str = r#"
@WangRecord(id = "battle.balance", version = 1)
class Balance {
    @WangField(id = 7) power: int64;
    @WangField(id = 9) enabled: bool;
    @WangField(id = 12) unused: bool;
}
"#;
const SCHEMA2: &str = r#"
@WangRecord(id = "battle.balance", version = 2)
class Current {
    @WangField(id = 12) retained: bool;
    @WangField(id = 9) is_enabled: bool;
    @WangField(id = 7) boost: int64;
}
"#;
const ID: &str = "battle.balance";

fn rules(body: &str) -> TrustedSnapshot {
    TrustedSnapshot::new(RULES.into(), vec![("rules.wang".into(), body.into())]).unwrap()
}

fn schema(body: &str) -> TrustedSnapshot {
    TrustedSnapshot::new(CONFIG.into(), vec![("balance.wang".into(), body.into())]).unwrap()
}

// Independent small WNGR1 byte fixture, not encoded with the code under test.
fn record(version: u32, bonus: i64, enabled: bool, hidden: Option<u8>) -> Vec<u8> {
    fn field(out: &mut Vec<u8>, id: u32, tag: u8, body: &[u8]) {
        out.extend_from_slice(&id.to_le_bytes());
        out.push(tag);
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(body);
    }

    let mut out = b"WNGR\x01".to_vec();
    out.push(ID.len() as u8);
    out.extend_from_slice(ID.as_bytes());
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(&(if hidden.is_some() { 3u16 } else { 2 }).to_le_bytes());
    field(&mut out, 7, 5, &bonus.to_le_bytes());
    field(&mut out, 9, 1, &[u8::from(enabled)]);
    if let Some(hidden) = hidden { field(&mut out, 12, 1, &[hidden]); }
    out
}

fn open() -> ConfiguredRequestService {
    open_configured_request_service(
        rules(OLD), schema(SCHEMA1), ID, &record(1, 10, true, Some(0)),
        vec![ConfigSlot { argument: 2, field_id: 9 }, ConfigSlot { argument: 0, field_id: 7 }],
    ).unwrap()
}

fn rejected<T>(result: Result<T, Vec<Diagnostic>>, code: &str, message: &str) {
    let Err(errors) = result else { panic!("expected rejection: {message}") };
    assert!(
        errors.iter().any(|e| e.code.as_deref() == Some(code) && e.message.contains(message)),
        "{errors:?}",
    );
}

#[test]
fn configured_publication_keeps_both_halves_of_each_in_flight_request() {
    const WAIT: Duration = Duration::from_secs(8);
    let mut owner = open();
    let first = owner.generation();
    let symbol = owner.symbol().to_owned();
    let offer = owner.prepare(rules(NEXT), schema(SCHEMA2), &record(2, 20, false, Some(1))).unwrap();
    let old = owner.begin(vec![Scalar::I64(7)]).unwrap();
    let (entered, in_wang) = sync_channel(1);
    let (release, released) = sync_channel(1);

    thread::scope(|scope| {
        let task = scope.spawn(move || {
            let mut entered = Some(entered);
            old.run(move || {
                entered.take().expect("only one old clock read").try_send(()).unwrap();
                released.recv_timeout(WAIT).expect("release the live old Wang frame");
                5
            })
        });
        in_wang.recv_timeout(WAIT).expect("old request entered its actual Wang clock");
        assert!(!task.is_finished());
        let (next, old_graph) = owner.commit(offer).unwrap();
        assert_eq!(next.number, first.number + 1);
        assert_ne!(next.revision, first.revision);
        assert_eq!(owner.symbol(), symbol);
        assert!(!old_graph.is_retired());

        // New code plus new configuration is 252. Either illegal mix
        // would instead give 1032 (old/new) or 132 (new/old).
        let result = owner.begin(vec![Scalar::I64(7)]).unwrap().run(|| 5).unwrap();
        assert_eq!(result, (next, Some(Scalar::I64(252))));
        assert!(!task.is_finished());
        assert!(!old_graph.is_retired());

        release.try_send(()).unwrap();
        assert_eq!(task.join().unwrap().unwrap(), (first, Some(Scalar::I64(22))));
        assert!(old_graph.is_retired());
    });
}

#[test]
fn wrong_config_and_stale_offer_leave_the_live_pair_intact() {
    let mut owner = open();
    let base = owner.generation();
    let bad_hidden = record(2, 900, false, Some(2));
    rejected(owner.prepare(rules(NEXT), schema(SCHEMA2), &bad_hidden),
        "E_SESSION_CONFIG", "field id 12: invalid payload");
    rejected(owner.prepare(rules(NEXT), schema(SCHEMA2), &record(1, 900, false, Some(0))),
        "E_SESSION_CONFIG", "exact declared version");

    // All supplied v2 bytes are valid for this declaration; compatibility,
    // not decoding, must prevent silently dropping an unreserved old ID.
    let loses_id = SCHEMA2.replace("    @WangField(id = 12) retained: bool;\n", "");
    rejected(owner.prepare(rules(NEXT), schema(&loses_id), &record(2, 900, false, None)),
        "E_SESSION_CONFIG", "removed record field id 12 must become reserved");

    let inputs = || vec![Scalar::I64(7)];
    assert_eq!(owner.generation(), base);
    assert_eq!(owner.begin(inputs()).unwrap().run(|| 5).unwrap(), (base, Some(Scalar::I64(22))));

    let old = owner.begin(inputs()).unwrap();
    let stale = owner.prepare(rules(NEXT), schema(SCHEMA2), &record(2, 900, false, Some(0))).unwrap();
    let valid = owner.prepare(rules(NEXT), schema(SCHEMA2), &record(2, 20, false, Some(0))).unwrap();
    let (next, old_graph) = owner.commit(valid).unwrap();
    rejected(owner.commit(stale), "E_SESSION_STALE", "superseded");
    assert_eq!(owner.begin(inputs()).unwrap().run(|| 5).unwrap(), (next, Some(Scalar::I64(252))));
    assert!(!old_graph.is_retired());
    drop(old);
    assert!(old_graph.is_retired());
}

#[test]
fn configuration_rejects_remapped_slots_and_does_not_coerce_types() {
    let open_bad = |slots| {
        open_configured_request_service(
            rules(OLD), schema(SCHEMA1), ID, &record(1, 10, true, Some(0)), slots,
        )
    };
    rejected(open_bad(vec![
        ConfigSlot { argument: 0, field_id: 7 }, ConfigSlot { argument: 0, field_id: 9 },
    ]), "E_SESSION_CONFIG", "unique config slots");
    rejected(open_bad(vec![ConfigSlot { argument: 0, field_id: 9 }]),
        "E_SESSION_CONFIG", "field 9 does not match parameter slot 0");
    rejected(open_bad(vec![ConfigSlot { argument: 0, field_id: 99 }]),
        "E_SESSION_CONFIG", "field 99 is not active");
    let owner = open();
    rejected(owner.begin(vec![Scalar::I32(7)]), "E_SESSION_ARGUMENT", "signature mismatch");
    rejected(owner.begin(vec![Scalar::I64(7), Scalar::Bool(true)]),
        "E_SESSION_ARGUMENT", "unbound arguments");
}
