//! Field-level hot-swap migration, schema rejection and rollback.
//!
//! These tests drive the same `Vm::load(project, preserve_hot = true)` path
//! that `.wanglib` watch replacement uses, without touching the filesystem.

use std::sync::Arc;

use wang_core::driver::build_sources;
use wang_core::host::BufferHost;
use wang_core::value::Value;
use wang_core::{CheckedProject, Vm};

fn program(entry: &str, text: &str) -> Arc<CheckedProject> {
    build_sources(entry, &[(entry.to_string(), text.to_string())])
        .expect("in-memory build failed")
}

fn find_global<'a>(vm: &'a Vm<BufferHost>, suffix: &str) -> &'a Value {
    let (_, value) = vm
        .globals()
        .iter()
        .find(|(key, _)| key.ends_with(suffix))
        .unwrap_or_else(|| panic!("global `{}` not found", suffix));
    value
}

fn global_int(vm: &Vm<BufferHost>, suffix: &str) -> i64 {
    match find_global(vm, suffix) {
        Value::Int(v) => *v,
        other => panic!("global `{}` is not int: {other:?}", suffix),
    }
}

fn obj_fields(value: &Value) -> Vec<(String, Value)> {
    let Value::Obj(object) = value else {
        panic!("value is not an object: {value:?}");
    };
    object.borrow().fields.clone()
}

fn field_value(fields: &[(String, Value)], name: &str) -> Value {
    fields
        .iter()
        .find(|(n, _)| n == name)
        .map(|(_, v)| v.clone())
        .unwrap_or_else(|| panic!("field `{}` not found", name))
}

fn field_int(fields: &[(String, Value)], name: &str) -> i64 {
    match field_value(fields, name) {
        Value::Int(v) => v,
        other => panic!("field `{}` not int: {other:?}", name),
    }
}

fn field_float(fields: &[(String, Value)], name: &str) -> f64 {
    match field_value(fields, name) {
        Value::Float(v) => v,
        other => panic!("field `{}` not float: {other:?}", name),
    }
}

fn field_str(fields: &[(String, Value)], name: &str) -> String {
    match field_value(fields, name) {
        Value::Str(s) => s.to_string(),
        other => panic!("field `{}` not string: {other:?}", name),
    }
}

const V1: &str = r#"
class Room {
    hp: int;
    owner: string;
}

hot var counter: int = 0;
hot var room: Room = new Room { hp: 100, owner: "neko" };

fn v1_only() -> int { return 1; }
fn describe() -> string { return "v1-room"; }

fn main() {
    counter += 1;
    room.hp += 5;
    Io.Println("v1 c={counter} hp={room.hp} owner={room.owner} label={describe()}");
}
"#;

const V2: &str = r#"
class Room {
    hp: int;
    @Default(3)
    level: int;
}

hot var counter: int = 99;
hot var room: Room = new Room { hp: 0, level: 3 };

fn extra() -> int { return 7; }
fn describe() -> string { return "v2-room"; }

fn main() {
    counter += 1;
    room.hp += 5;
    Io.Println("v2 c={counter} hp={room.hp} level={room.level} label={describe()} extra={extra()}");
}
"#;

#[test]
fn hotswap_migrates_scalar_and_object_fields() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program("main.wang", V1), false)
        .expect("v1 load failed");
    assert_eq!(vm.run().expect("v1 run failed"), 0);
    assert_eq!(vm.host().take_out(), "v1 c=1 hp=105 owner=neko label=v1-room\n");

    vm.load(program("main.wang", V2), true)
        .expect("v2 compatible swap must load");

    // State migrated before v2 main runs again.
    assert_eq!(global_int(&vm, "::counter"), 1, "scalar hot var must survive");
    let room = obj_fields(find_global(&vm, "::room"));
    assert_eq!(
        match field_value(&room, "hp") {
            Value::Int(v) => v,
            other => panic!("hp not int: {other:?}"),
        },
        105,
        "object field `hp` must survive by name"
    );
    assert_eq!(
        match field_value(&room, "level") {
            Value::Int(v) => v,
            other => panic!("level not int: {other:?}"),
        },
        3,
        "new field `level` takes its @Default(3)"
    );
    assert!(
        !room.iter().any(|(n, _)| n == "owner"),
        "v1 field `owner` must be dropped"
    );

    assert_eq!(vm.run().expect("v2 run failed"), 0);
    assert_eq!(
        vm.host().take_out(),
        "v2 c=2 hp=110 level=3 label=v2-room extra=7\n"
    );

    // Whole-AST replacement: old-only function gone, new-only installed.
    let functions = vm.project().unwrap().functions.keys().cloned().collect::<Vec<_>>();
    assert!(
        !functions.iter().any(|k| k.ends_with("v1_only")),
        "v1-only function must be unloaded"
    );
    assert!(
        functions.iter().any(|k| k.ends_with("extra")),
        "v2-only function must be installed"
    );
}

#[test]
fn hotswap_rejects_field_type_conflict_and_keeps_v1_serving() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program("main.wang", V1), false)
        .expect("v1 load failed");
    assert_eq!(vm.run().expect("v1 run failed"), 0);
    vm.host().take_out();

    const BROKEN: &str = r#"
class Room {
    hp: string;
}

hot var counter: int = 0;
hot var room: Room = new Room { hp: "x" };

fn main() {
    Io.Println("bad");
}
"#;

    let diagnostics = vm
        .load(program("main.wang", BROKEN), true)
        .expect_err("field type conflict must be rejected");
    let message = diagnostics
        .first()
        .map(|d| d.message.clone())
        .expect("rejection diagnostic");
    assert!(message.contains("room.hp"), "diagnostic must name the field: {message}");
    assert!(message.contains("string"), "diagnostic must name the v2 type: {message}");

    // Rolled back: v1 globals and v1 code still serve.
    assert_eq!(global_int(&vm, "::counter"), 1, "v1 scalar must survive rejection");
    let room = obj_fields(find_global(&vm, "::room"));
    assert!(room.iter().any(|(n, _)| n == "owner"), "v1 object must survive rejection");
    assert_eq!(vm.run().expect("v1 after rejection must still run"), 0);
    assert_eq!(
        vm.host().take_out(),
        "v1 c=2 hp=110 owner=neko label=v1-room\n",
        "old module keeps serving after rejected swap"
    );
}

#[test]
fn hotswap_rejects_scalar_type_change() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program("main.wang", V1), false)
        .expect("v1 load failed");
    assert_eq!(vm.run().expect("v1 run failed"), 0);

    const BROKEN: &str = r#"
class Room {
    hp: int;
    owner: string;
}

hot var counter: string = "x";
hot var room: Room = new Room { hp: 100, owner: "neko" };

fn main() {
    Io.Println("bad");
}
"#;

    let diagnostics = vm
        .load(program("main.wang", BROKEN), true)
        .expect_err("scalar type conflict must be rejected");
    let message = diagnostics
        .first()
        .map(|d| d.message.clone())
        .expect("rejection diagnostic");
    assert!(message.contains("counter"), "diagnostic must name the global: {message}");
    assert_eq!(global_int(&vm, "::counter"), 1, "v1 scalar survives rejection");
}

const V3_WIDE: &str = r#"
class Item {
    code: int32;
    price: float32;
    owner: string;
}

hot var counter: int32 = 7;
hot var item: Item = new Item { code: 7, price: 1.5, owner: "neko" };

fn legacy() -> int { return 1; }
fn describe() -> string { return "v1"; }

fn main() {
    counter += 1;
    item.code += 1;
    Io.Println("v1 code={item.code} price={item.price} owner={item.owner} d={describe()}");
}
"#;

const V3_NEXT: &str = r#"
class Item {
    code: int64;
    price: float64;
    sku: string;
}

hot var counter: int64 = 0;
hot var item: Item = new Item { code: 0, price: 0.0, sku: "" };

fn describe() -> string { return "v3"; }
fn catalog() -> int { return 42; }

fn main() {
    counter += 1;
    Io.Println("v3 code={item.code} price={item.price} sku={item.sku} d={describe()} catalog={catalog()}");
}
"#;

#[test]
fn hotswap_migrates_v1_to_v3_schema() {
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program("main.wang", V3_WIDE), false)
        .expect("v1 load failed");
    assert_eq!(vm.run().expect("v1 run failed"), 0);
    assert_eq!(
        vm.host().take_out(),
        "v1 code=8 price=1.5 owner=neko d=v1\n"
    );

    vm.load(program("main.wang", V3_NEXT), true)
        .expect("v3 compatible swap must load");

    // Widening: int32 -> int64 and float32 -> float64 keep the old value.
    assert_eq!(global_int(&vm, "::counter"), 8, "widened scalar must survive");
    let item = obj_fields(find_global(&vm, "::item"));
    assert_eq!(field_int(&item, "code"), 8, "widened field code survives");
    assert_eq!(field_float(&item, "price"), 1.5, "widened float field survives");
    assert_eq!(field_str(&item, "sku"), "", "new field takes its zero value");
    assert!(
        !item.iter().any(|(n, _)| n == "owner"),
        "v1 field `owner` must be dropped"
    );

    // Whole-AST replacement: legacy fn gone, new catalog installed.
    let functions = vm.project().unwrap().functions.keys().cloned().collect::<Vec<_>>();
    assert!(!functions.iter().any(|k| k.ends_with("legacy")));
    assert!(functions.iter().any(|k| k.ends_with("catalog")));

    assert_eq!(vm.run().expect("v3 run failed"), 0);
    assert_eq!(
        vm.host().take_out(),
        "v3 code=8 price=1.5 sku= d=v3 catalog=42\n"
    );
}

#[test]
fn hotswap_rejects_narrowing_out_of_range() {
    const NARROW_V1: &str = r#"
hot var counter: int64 = 3000000000;
fn main() { Io.Println("v1 counter={counter}"); }
"#;
    const NARROW_V3: &str = r#"
hot var counter: int32 = 0;
fn main() { Io.Println("v3 counter={counter}"); }
"#;

    let mut vm = Vm::new(BufferHost::new());
    vm.load(program("main.wang", NARROW_V1), false)
        .expect("v1 load failed");
    assert_eq!(vm.run().expect("v1 run failed"), 0);

    let diagnostics = vm
        .load(program("main.wang", NARROW_V3), true)
        .expect_err("narrowing out of range must be rejected");
    let message = diagnostics
        .first()
        .map(|d| d.message.clone())
        .expect("rejection diagnostic");
    assert!(message.contains("counter"), "diagnostic must name the global: {message}");
    assert_eq!(global_int(&vm, "::counter"), 3_000_000_000, "v1 scalar survives rejection");
}

#[test]
fn hotswap_rejects_int_to_float() {
    const KIND_V1: &str = r#"
hot var counter: int = 5;
fn main() { Io.Println("v1 counter={counter}"); }
"#;
    const KIND_V3: &str = r#"
hot var counter: float64 = 0.0;
fn main() { Io.Println("v3 counter={counter}"); }
"#;

    let mut vm = Vm::new(BufferHost::new());
    vm.load(program("main.wang", KIND_V1), false)
        .expect("v1 load failed");
    assert_eq!(vm.run().expect("v1 run failed"), 0);

    let diagnostics = vm
        .load(program("main.wang", KIND_V3), true)
        .expect_err("int -> float cross-kind must be rejected");
    let message = diagnostics
        .first()
        .map(|d| d.message.clone())
        .expect("rejection diagnostic");
    assert!(message.contains("expected"), "diagnostic must state expected type: {message}");
    assert!(message.contains("found"), "diagnostic must state found type: {message}");
    assert_eq!(global_int(&vm, "::counter"), 5, "v1 scalar survives rejection");
}

#[test]
fn hotswap_preserves_existing_float32_nan_and_negative_zero_bits() {
    let before = program("main.wang", r#"
hot var missing: float32 = 1.0;
hot var signedZero: float32 = 1.0;
fn main() {
    missing = Math.Float32FromBits(2143289344);
    signedZero = Math.Float32FromBits(2147483648);
}
"#);
    let after = program("main.wang", r#"
hot var missing: float32 = 2.0;
hot var signedZero: float32 = 2.0;
fn main() {
    Io.Println(Math.Float32ToBits(missing));
    Io.Println(Math.Float32ToBits(signedZero));
}
"#);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(before, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    let prior_bits = |v: &Value| match v {
        Value::Float(v) => v.to_bits(),
        other => panic!("expected float, found {other:?}"),
    };
    let nan = prior_bits(find_global(&vm, "::missing"));
    let zero = prior_bits(find_global(&vm, "::signedZero"));
    assert!(f64::from_bits(nan).is_nan());
    assert_eq!(zero, (-0.0f64).to_bits());
    vm.load(after.clone(), true).unwrap();
    assert!(Arc::ptr_eq(vm.project().unwrap(), &after));
    assert_eq!(prior_bits(find_global(&vm, "::missing")), nan);
    assert_eq!(prior_bits(find_global(&vm, "::signedZero")), zero);
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "2143289344\n2147483648\n");
}

#[test]
fn hotswap_does_not_narrow_float64_nan_or_an_inexact_finite_value() {
    let after = program("main.wang", r#"
hot var reading: float32 = 2.0;
fn main() { Io.Println(Math.Float32ToBits(reading)); }
"#);
    for initial in ["Math.Float64FromBits(9221120237041090560)", "16777217.0"] {
        let before = program("main.wang", &format!(r#"
hot var reading: float64 = 1.0;
fn main() {{ reading = {initial}; }}
"#));
        let mut vm = Vm::new(BufferHost::new());
        vm.load(before.clone(), false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        let Value::Float(prior) = find_global(&vm, "::reading") else { panic!("float64") };
        let bits = prior.to_bits();
        if initial.starts_with("Math.") {
            assert!(prior.is_nan());
        } else {
            assert_eq!(*prior, 16777217.0);
        }
        let diagnostics = vm.load(after.clone(), true).unwrap_err();
        assert!(diagnostics.iter().any(|d| d.message.contains("reading")), "{diagnostics:?}");
        assert!(Arc::ptr_eq(vm.project().unwrap(), &before));
        let Value::Float(retained) = find_global(&vm, "::reading") else { panic!("float64") };
        assert_eq!(retained.to_bits(), bits);
        assert!(vm.host().take_out().is_empty());
    }
    let mut cold = Vm::new(BufferHost::new());
    cold.load(after, false).unwrap();
    assert_eq!(cold.run().unwrap(), 0);
    assert_eq!(cold.host().take_out(), "1073741824\n");
}
