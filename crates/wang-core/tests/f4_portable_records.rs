use std::{collections::HashMap, sync::Arc};
use wang_core::{
    driver::build_sources,
    record::{
        self,
        MigrationStep::{Fill, Reencode},
    },
    value::{Obj, Value},
    BufferHost, CheckedProject, Vm,
};

fn check(text: &str) -> Result<Arc<CheckedProject>, Vec<wang_core::Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), text.into())])
}

fn schema(version: u32, fields: &str, reserved: &str) -> Arc<CheckedProject> {
    check(&format!(
        r#"
@WangRecord(id = "records.sample", version = {version})
{reserved}
class Sample {{ {fields} }}
fn main() {{}}
"#
    ))
    .unwrap()
}

#[test]
fn record_mark_is_independent_and_checked() {
    let cases = [
        (
            r#"@WangRecord(id = "sample", version = 1) class R { @WangField(id = 1) b: bytes; }"#,
            "unsupported record field type",
        ),
        (
            r#"@WangRecord(id = "sample", version = 1) class R {} @WangRecord(id = "sample", version = 2) class Q {}"#,
            "duplicate record schema id",
        ),
        (
            r#"@WangRecord(id = "sample", version = 1) class R { number: int; }"#,
            "requires @WangField",
        ),
        (
            r#"@WangRecord(id = "sample", version = 1) @WangReservedField(id = 1) class R { @WangField(id = 1) number: int; }"#,
            "is reserved",
        ),
        (
            r#"@WangRecord(id = "sample", version = 1) fn other() {}"#,
            "class record declaration",
        ),
    ];
    for (bad, problem) in cases {
        let diags = check(&format!("{bad}\nfn main() {{}}")).unwrap_err();
        assert!(
            diags
                .iter()
                .any(|d| d.code.as_deref() == Some("E_RECORD_SCHEMA_INVALID")
                    && d.message.contains(problem)),
            "{diags:?}"
        );
    }
    check(
        r#"
@WangSchema(id = "game.same", version = 5)
class HotRoom { @WangField(id = 1) buffer: bytes; @WangField(id = 2) doc: json; }
@WangRecord(id = "game.same", version = 1)
class DiskRoom { @WangField(id = 1) name: string; }
@WangSchema(id = "game.both", version = 19)
@WangRecord(id = "save.both", version = 3)
class Both { @WangField(id = 1) name: string; }
fn main() {}
"#,
    )
    .unwrap();
}

#[test]
fn record_tombstone_requires_a_canonical_wire_name() {
    for wire in [r#""int""#, r#""bytes""#, r#""Bool""#, "1"] {
        let errors = check(&format!(
            r#"@WangRecord(id = "records.sample", version = 2)
@WangReservedField(id = 2, wire = {wire})
class Room {{}}
fn main() {{}}"#
        ))
        .unwrap_err();
        assert!(errors.iter().any(|error| error.code.as_deref()
            == Some("E_RECORD_SCHEMA_INVALID")
            && error.message.contains("canonical V1 scalar name string")));
    }
    let errors = check(
        r#"
@WangSchema(id = "hot.sample", version = 2)
@WangReservedField(id = 2, wire = "bool")
class Room {}
fn main() {}
"#,
    )
    .unwrap_err();
    assert!(errors.iter().any(
        |error| error.code.as_deref() == Some("E_HOT_SCHEMA_INVALID")
            && error.message.contains("wire type requires @WangRecord")
    ));
}

#[test]
fn release_pair_checks_tombstone_history_independently_of_vm_load() {
    let v1 = schema(
        1,
        "@WangField(id = 1) hp: int; @WangField(id = 2) retired: bool;",
        "",
    );
    let v2 = schema(
        2,
        "@WangField(id = 1) health: int;",
        "@WangReservedField(id = 2)",
    );
    let exact_wire_rename = schema(
        2,
        "@WangField(id = 1) life: int;",
        "@WangReservedField(id = 2)",
    );
    let reused = schema(
        3,
        "@WangField(id = 1) health: int; @WangField(id = 2) reused: bool;",
        "",
    );
    let changed_type = schema(
        3,
        "@WangField(id = 1) health: uint;",
        "@WangReservedField(id = 2)",
    );
    let no_tombstone = schema(3, "@WangField(id = 1) health: int;", "");
    let no_version_bump = schema(
        2,
        "@WangField(id = 1) health: int; @WangField(id = 3) extra: bool;",
        "@WangReservedField(id = 2)",
    );
    let pinned = |version, wire| {
        schema(
            version,
            "@WangField(id = 1) health: int;",
            &format!("@WangReservedField(id = 2, wire = \"{wire}\")"),
        )
    };
    let v2_pinned = pinned(2, "bool");
    let v2_wrong_pin = pinned(2, "int8");
    let v3_pinned = pinned(3, "bool");
    let v3_wrong_pin = pinned(3, "int8");
    let v3_unpinned = schema(
        3,
        "@WangField(id = 1) health: int;",
        "@WangReservedField(id = 2)",
    );
    let id = "records.sample";
    assert!(record::verify_evolution(&v1, &v2_pinned, id).is_ok());
    assert!(record::verify_evolution(&v2, &v3_pinned, id).is_ok());
    assert!(record::verify_evolution(&v2_pinned, &v3_pinned, id).is_ok());
    assert!(record::verify_evolution(&v1, &v2, id).is_ok());
    assert!(record::verify_evolution(&v2, &exact_wire_rename, id).is_ok());
    for (old, new, message) in [
        (&v2, &v1, "downgraded"),
        (&v1, &v2_wrong_pin, "does not match bool"),
        (&v2, &v2_pinned, "without increasing"),
        (
            &v2_pinned,
            &v3_wrong_pin,
            "must keep its retired wire type bool",
        ),
        (
            &v2_pinned,
            &v3_unpinned,
            "must keep its retired wire type bool",
        ),
        (&v2, &reused, "reused or not kept"),
        (&v2, &no_tombstone, "reused or not kept"),
        (&v1, &no_tombstone, "must become reserved"),
        (&v2, &changed_type, "changed type"),
        (&v2, &no_version_bump, "without increasing"),
    ] {
        assert!(record::verify_evolution(old, new, id)
            .unwrap_err()
            .contains(message));
    }
}

#[test]
fn pinning_a_dual_schema_tombstone_does_not_change_the_live_hot_version() {
    let old = r#"
@WangSchema(id = "room.hot", version = 5)
@WangRecord(id = "room.save", version = 2)
@WangReservedField(id = 2)
class Room { @WangField(id = 1) hp: int; }
hot var room: Room = new Room { hp: 12 };
fn main() {
    room.hp = room.hp + 1;
    Io.Println(room.hp);
}
"#;
    let new = old
        .replace("version = 2)", "version = 3)")
        .replace(
            "@WangReservedField(id = 2)",
            "@WangReservedField(wire = \"bool\", id = 2)",
        )
        .replace("hp: 12", "hp: 50");
    let old = check(old).unwrap();
    let new = check(&new).unwrap();
    assert!(record::verify_evolution(&old, &new, "room.save").is_ok());
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old, false).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "13\n");
    vm.load(new, true).unwrap();
    vm.run().unwrap();
    assert_eq!(vm.host().take_out(), "14\n");
}

#[test]
fn exact_widths_negative_zero_and_utf8_roundtrip() {
    let fields = [
        ("boolean", "bool", Value::Bool(true)),
        ("a", "int8", Value::Int(i8::MIN.into())),
        ("b", "int16", Value::Int(i16::MIN.into())),
        ("c", "int32", Value::Int(i32::MIN.into())),
        ("d", "int64", Value::Int(i64::MIN)),
        ("e", "uint8", Value::UInt(u8::MAX.into())),
        ("f", "uint16", Value::UInt(u16::MAX.into())),
        ("g", "uint32", Value::UInt(u32::MAX.into())),
        ("h", "uint64", Value::UInt(u64::MAX)),
        ("i", "float32", Value::Float(-0.0)),
        ("j", "float64", Value::Float(f64::MAX)),
        ("str_text", "string", Value::str("é\0王")),
    ];
    let mut member_decls = String::new();
    for (i, (name, ty, _)) in fields.iter().enumerate() {
        member_decls += &format!("@WangField(id = {}) {name}: {ty}; ", i + 1);
    }
    // Inject boundary values directly to also exercise host-side VM value validation.
    let source = format!(
        r#"
@WangRecord(id = "record.widths", version = 1)
class Sample {{ {member_decls} }}
var data: Sample = new Sample {{ boolean: false, a: 0, b: 0, c: 0, d: 0, e: 0, f: 0, g: 0, h: 0, i: 0.0, j: 0.0, str_text: "" }};
fn main() {{}}
"#
    );
    let p = check(&source).unwrap();
    let def = p.structs.get("m0::Sample").unwrap();
    let data = Value::obj(Obj {
        key: def.key.clone(),
        name: def.name.clone(),
        fields: fields
            .iter()
            .map(|(name, _, value)| (name.to_string(), value.clone()))
            .collect(),
    });
    let mut globals = HashMap::from([("m0::data".to_string(), data)]);
    let encoded = record::export_global(&p, &globals, "", "data").unwrap();
    let Value::Obj(decoded) = record::import(&p, "record.widths", &encoded).unwrap() else {
        panic!("expected detached object");
    };
    let decoded = decoded.borrow();
    for (name, _, expected) in &fields {
        let actual = decoded.get(name).unwrap();
        assert!(
            wang_core::value::values_equal(expected, actual),
            "wrong value for {name}"
        );
    }
    assert!(matches!(decoded.get("i"), Some(Value::Float(v)) if v.is_sign_negative()));
    assert!(record::import(&p, "record.widths", &encoded[..encoded.len() - 1]).is_err());
    let mut trailing = encoded;
    trailing.push(0);
    assert!(record::import(&p, "record.widths", &trailing)
        .unwrap_err()
        .contains("trailing"));

    let Value::Obj(value) = globals.get_mut("m0::data").unwrap() else {
        unreachable!();
    };
    *value.borrow_mut().get_mut("j").unwrap() = Value::Float(f64::INFINITY);
    assert!(record::export_global(&p, &globals, "", "data")
        .unwrap_err()
        .contains("invalid value"));
}

// Independent WNGR1 wire oracle. Supply IDs, tags and little-endian payloads
// explicitly, including any malformed or unused values under test.
fn sample_record(version: u32, fields: &[(u32, u8, &[u8])]) -> Vec<u8> {
    let mut bytes = b"WNGR\x01\x0erecords.sample".to_vec();
    bytes.extend_from_slice(&version.to_le_bytes());
    bytes.extend_from_slice(&(fields.len() as u16).to_le_bytes());
    for &(id, tag, payload) in fields {
        bytes.extend_from_slice(&id.to_le_bytes());
        bytes.push(tag);
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(payload);
    }
    bytes
}

#[test]
fn chain_reencodes_then_fills_by_id_not_field_or_class_name() {
    const ID: &str = "records.sample";
    let v1 = schema(
        1,
        "@WangField(id = 7) title: string; @WangField(id = 1) hp: int32; @WangField(id = 4) old: bool;",
        "",
    );
    let v2 = check(
        r#"@WangRecord(id = "records.sample", version = 2)
@WangReservedField(id = 4)
class Next { @WangField(id = 1) title: int32; @WangField(id = 7) hp: string; }
fn main() { Panic("migration must not execute Wang"); }"#,
    )
    .unwrap();
    let pinned = r#"@WangReservedField(id = 4, wire = "bool")"#;
    let v3 = schema(
        3,
        "@WangField(id = 3) rank: uint16; @WangField(id = 7) name: string; @WangField(id = 1) life: int32;",
        pinned,
    );
    let v4 = schema(
        4,
        "@WangField(id = 9) score: float32; @WangField(id = 1) hp: int32; @WangField(id = 3) level: uint16;",
        &format!(r#"{pinned} @WangReservedField(id = 7, wire = "string")"#),
    );

    let text = "a\0王".as_bytes();
    let hp = 41i32.to_le_bytes();
    let rank = 54321u16.to_le_bytes();
    let minus_zero = [0, 0, 0, 128];
    let saved = sample_record(1, &[(1, 4, &hp), (4, 1, &[1]), (7, 12, text)]);
    let two = sample_record(2, &[(1, 4, &hp), (7, 12, text)]);
    let seed3 = sample_record(3, &[(1, 4, &[0; 4]), (3, 7, &rank), (7, 12, b"ignored")]);
    let three = sample_record(3, &[(1, 4, &hp), (3, 7, &rank), (7, 12, text)]);
    let seed4 = sample_record(4, &[(1, 4, &[1; 4]), (3, 7, &[0; 2]), (9, 10, &minus_zero)]);
    let four = sample_record(4, &[(1, 4, &hp), (3, 7, &rank), (9, 10, &minus_zero)]);
    let route = [
        Reencode(&v2),
        Fill {
            reader: &v3,
            seed: &seed3,
        },
        Fill {
            reader: &v4,
            seed: &seed4,
        },
    ];
    assert_eq!(
        record::migrate_chain(&v1, ID, &saved, &route[..1]).unwrap(),
        two
    );
    assert_eq!(
        record::migrate_chain(&v1, ID, &saved, &route[..2]).unwrap(),
        three
    );
    let result = record::migrate_chain(&v1, ID, &saved, &route).unwrap();
    assert_eq!(result, four);
    let Value::Obj(object) = record::import(&v4, ID, &result).unwrap() else {
        panic!("expected detached instance");
    };
    let object = object.borrow();
    assert!(matches!(object.get("hp"), Some(Value::Int(41))));
    assert!(matches!(object.get("level"), Some(Value::UInt(54321))));
    assert!(matches!(object.get("score"), Some(Value::Float(f)) if f.is_sign_negative()));

    // The existing adjacent API still needs additions and exact inputs.
    assert!(record::migrate_adjacent(&v1, &v2, ID, &saved, &two).is_err());
    assert!(record::migrate_adjacent(&v2, &v3, ID, &saved, &seed3).is_err());
    assert_eq!(
        record::migrate_adjacent(&v2, &v3, ID, &two, &seed3).unwrap(),
        three
    );
    assert_eq!(
        record::migrate_adjacent(&v3, &v4, ID, &three, &seed4).unwrap(),
        four
    );
    assert!(record::import(&v3, ID, &two).is_err());
    assert!(record::import(&v2, ID, &four).is_err());
}

#[test]
fn chain_preserves_retired_wire_evidence_across_untyped_hops() {
    const ID: &str = "records.sample";
    let v1 = schema(1, "@WangField(id = 2) retired: bool;", "");
    let v2 = schema(2, "", "@WangReservedField(id = 2)");
    let v3 = schema(3, "", "@WangReservedField(id = 2)");
    let v4 = schema(4, "", r#"@WangReservedField(id = 2, wire = "bool")"#);
    let wrong = schema(4, "", r#"@WangReservedField(id = 2, wire = "int8")"#);
    let reused = schema(4, "@WangField(id = 2) revived: bool;", "");
    let lost = schema(4, "", "");
    let old = sample_record(1, &[(2, 1, &[1])]);
    // A pair alone does not know that the retired field was bool.
    record::verify_evolution(&v3, &wrong, ID).unwrap();
    let run = |last: &CheckedProject| {
        record::migrate_chain(
            &v1,
            ID,
            &old,
            &[Reencode(&v2), Reencode(&v3), Reencode(last)],
        )
    };
    let error = run(&wrong).unwrap_err();
    assert!(error.contains("step 3") && error.contains("does not match earlier bool"));
    for invalid in [&lost, &reused] {
        assert!(run(invalid).unwrap_err().contains("reused or not kept"));
    }
    let err = record::migrate_chain(&v3, ID, &sample_record(3, &[]), &[Reencode(&v4)]).unwrap_err();
    assert!(err.contains("no active declaration"));
    let invalid_old = sample_record(1, &[(2, 1, &[2])]);
    let err = record::migrate_chain(&v1, ID, &invalid_old, &[Reencode(&v2)]).unwrap_err();
    assert!(err.contains("invalid payload"));
    assert_eq!(run(&v4).unwrap(), sample_record(4, &[]));
}

#[test]
fn chain_refuses_invalid_steps_without_publishing_a_prefix() {
    const ID: &str = "records.sample";
    let original = "@WangField(id = 1) hp: bool;";
    let expanded = "@WangField(id = 1) hp: bool; @WangField(id = 2) level: bool;";
    let v1 = schema(1, original, "");
    let v2 = schema(2, original, "");
    let v3 = schema(3, expanded, "");
    let changed = schema(3, "@WangField(id = 1) hp: uint8;", "");
    let input = sample_record(1, &[(1, 1, &[1])]);
    let seed = sample_record(3, &[(1, 1, &[0]), (2, 1, &[1])]);
    let Value::Obj(before) = record::import(&v1, ID, &input).unwrap() else {
        panic!("expected detached instance");
    };
    let run = |steps: &[record::MigrationStep<'_>]| record::migrate_chain(&v1, ID, &input, steps);
    assert!(run(&[Reencode(&v3)]).unwrap_err().contains("adjacent"));
    for reader in [&v1, &v2] {
        let err = run(&[Reencode(&v2), Reencode(reader)]).unwrap_err();
        assert!(err.contains("step 2") && err.contains("adjacent"));
    }
    assert!(run(&[Reencode(&v2), Reencode(&changed)])
        .unwrap_err()
        .contains("changed type"));
    assert!(run(&[Reencode(&v2), Reencode(&v3)])
        .unwrap_err()
        .contains("need an explicit fill"));
    assert!(run(&[Fill {
        reader: &v2,
        seed: &seed
    }])
    .unwrap_err()
    .contains("no new required"));
    let fill = |data: &[u8]| {
        run(&[
            Reencode(&v2),
            Fill {
                reader: &v3,
                seed: data,
            },
        ])
    };
    let mut wrong_id = seed.clone();
    wrong_id[6] = b'X';
    let mut trailing = seed.clone();
    trailing.push(0);
    for (bad, why) in [
        (wrong_id, "unexpected record schema id"),
        (trailing, "trailing bytes"),
        (seed[..seed.len() - 1].to_vec(), "truncated record"),
        (
            sample_record(2, &[(1, 1, &[1]), (2, 1, &[1])]),
            "exact declared version",
        ),
        (
            sample_record(3, &[(1, 1, &[2]), (2, 1, &[1])]),
            "invalid payload",
        ),
        (sample_record(3, &[(2, 1, &[1])]), "missing required"),
        (
            sample_record(3, &[(1, 1, &[0]), (3, 1, &[1])]),
            "unknown or reserved",
        ),
        (
            sample_record(3, &[(1, 1, &[0]), (2, 99, &[1])]),
            "unknown type tag",
        ),
        (
            sample_record(3, &[(1, 1, &[0]), (1, 1, &[1])]),
            "unique and sorted",
        ),
    ] {
        let err = fill(&bad).unwrap_err();
        assert!(
            err.starts_with("record migration step 2: seed:") && err.contains(why),
            "{err}"
        );
    }
    assert!(matches!(before.borrow().get("hp"), Some(Value::Bool(true))));
    assert_eq!(
        fill(&seed).unwrap(),
        sample_record(3, &[(1, 1, &[1]), (2, 1, &[1])])
    );
}

#[test]
fn chain_enforces_route_version_and_intermediate_limits() {
    const ID: &str = "records.sample";
    let versions: Vec<_> = (1..=33).map(|v| schema(v, "", "")).collect();
    let mut route: Vec<_> = versions[1..].iter().map(|p| Reencode(p)).collect();
    let saved = sample_record(1, &[]);
    let run = |steps: &[record::MigrationStep<'_>]| {
        record::migrate_chain(&versions[0], ID, &saved, steps)
    };
    assert_eq!(record::MAX_MIGRATION_STEPS, 32);
    assert!(run(&[]).is_err());
    assert_eq!(run(&route).unwrap(), sample_record(33, &[]));
    route.push(Reencode(&versions[0]));
    assert!(run(&route).unwrap_err().contains("1..=32"));
    let top = schema(u32::MAX, "", "");
    let high = sample_record(u32::MAX, &[]);
    let err = record::migrate_chain(&top, ID, &high, &[Reencode(&versions[0])]).unwrap_err();
    assert!(err.contains("adjacent"));

    let v1 = schema(1, "@WangField(id = 1) first: string;", "");
    let v2 = schema(
        2,
        "@WangField(id = 1) first: string; @WangField(id = 2) second: string;",
        "",
    );
    let v3 = schema(
        3,
        "@WangField(id = 2) second: string;",
        "@WangReservedField(id = 1)",
    );
    let large = vec![b'a'; record::MAX_RECORD_BYTES / 2];
    let old = sample_record(1, &[(1, 12, &large)]);
    let seed = sample_record(2, &[(1, 12, b""), (2, 12, &large)]);
    record::import(&v1, ID, &old).unwrap();
    record::import(&v2, ID, &seed).unwrap();
    // Dropping ID 1 in v3 could fit, but combining the two fields in v2 cannot.
    let route = [
        Fill {
            reader: &v2,
            seed: &seed,
        },
        Reencode(&v3),
    ];
    let err = record::migrate_chain(&v1, ID, &old, &route).unwrap_err();
    assert!(err.contains("step 1") && err.contains("byte limit"));

    let overhead = sample_record(2, &[(1, 12, b""), (2, 12, b"")]).len();
    let exact = sample_record(1, &[(1, 12, &large[overhead..])]);
    let middle = record::migrate_chain(&v1, ID, &exact, &route[..1]).unwrap();
    assert_eq!(middle.len(), record::MAX_RECORD_BYTES);
    let final_record = record::migrate_chain(&v1, ID, &exact, &route).unwrap();
    assert_eq!(final_record, sample_record(3, &[(2, 12, &large)]));
}

#[test]
fn chain_preserves_maximum_count_in_numeric_order() {
    const ID: &str = "records.sample";
    let mut declarations = String::new();
    let mut fields = Vec::new();
    for n in 1..=1024u32 {
        let id = n * 7;
        declarations.push_str(&format!("@WangField(id = {id}) field{n}: bool;\n"));
        let payload: &[u8] = if n % 2 == 0 { &[0] } else { &[1] };
        fields.push((id, 1u8, payload));
    }
    let v1 = schema(1, &declarations, "");
    let reordered = declarations.lines().rev().collect::<Vec<_>>().join("\n");
    let v2 = schema(2, &reordered, "");
    let step = [Reencode(&v2)];
    let old = sample_record(1, &fields);
    assert_eq!(
        record::migrate_chain(&v1, ID, &old, &step).unwrap(),
        sample_record(2, &fields)
    );
    fields.push((u32::MAX, 1, &[1]));
    let excess = sample_record(1, &fields);
    assert!(record::migrate_chain(&v1, ID, &excess, &step)
        .unwrap_err()
        .contains("field count limit"));
}
