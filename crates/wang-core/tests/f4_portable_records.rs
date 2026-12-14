use std::{collections::HashMap, sync::Arc};
use wang_core::{
    driver::build_sources,
    record,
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
