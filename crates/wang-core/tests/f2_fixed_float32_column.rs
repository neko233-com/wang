use std::sync::Arc;
use wang_core::{driver::build_sources, BufferHost, CheckedProject, Value, Vm};

fn checked(text: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), text.into())]).unwrap()
}

#[test]
fn one_million_rows_are_a_single_four_megabyte_byte_payload() {
    let program = checked(
        r#"
import soa;
let packed = soa.float32_column(1000000);
let backing = packed.data;
fn main() {
    packed.set_bits(0, 1069547520);
    packed.set_bits(999999, 4290847557);
    AssertEq(packed.get_bits(999999), 4290847557 as uint32);
}
"#,
    );
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    let Value::Bytes(bytes) = &vm.globals()["m0::backing"] else {
        panic!("expected one Bytes payload, not a list of boxed values");
    };
    let bytes = bytes.borrow();
    assert_eq!(bytes.len(), 4_000_000);
    assert_eq!(&bytes[..4], &1.5f32.to_bits().to_le_bytes());
    assert_eq!(&bytes[4..8], &[0; 4]);
    assert_eq!(&bytes[3_999_996..], &4290847557u32.to_le_bytes());
}

#[test]
fn invalid_rows_and_count_cannot_write_the_backing_payload() {
    for (table, access, message) in [
        (
            "soa.float32_column(2)",
            "packed.set_bits(-1, 4294967295);",
            "soa: float32 row out of bounds",
        ),
        (
            "soa.float32_column(2)",
            "packed.set_bits(2, 4294967295);",
            "soa: float32 row out of bounds",
        ),
        (
            "soa.float32_column(0)",
            "packed.get_bits(0);",
            "soa: float32 row out of bounds",
        ),
        (
            "new soa.Float32Column { rows: 2, data: Bytes.New(7) }",
            "packed.set_bits(0, 4294967295);",
            "soa: invalid float32 column backing",
        ),
        ("soa.float32_column(-1)", "", "soa: invalid shape"),
        ("soa.float32_column(536870912)", "", "soa: table too large"),
    ] {
        let source =
            format!("import soa; fn main() {{ let packed = {table}; {access} Io.Println(123); }}");
        let mut vm = Vm::new(BufferHost::new());
        vm.load(checked(&source), false).unwrap();
        let issues = vm.run().expect_err(&source);
        assert!(issues[0].message.contains(message), "{issues:?}");
        assert!(vm.host().take_out().is_empty(), "{source}");
    }
}

#[test]
fn bad_write_leaves_an_already_published_column_unchanged() {
    let source = r#"
import soa;
let packed = soa.float32_column(2);
let backing = packed.data;
fn main() {
    packed.set_bits(0, 1069547520);
    packed.set_bits(2, 4294967295);
}
"#;
    let mut vm = Vm::new(BufferHost::new());
    vm.load(checked(source), false).unwrap();
    assert!(vm.run().is_err());
    let Value::Bytes(bytes) = &vm.globals()["m0::backing"] else {
        panic!("expected byte allocation");
    };
    assert_eq!(&*bytes.borrow(), &[0, 0, 192, 63, 0, 0, 0, 0]);
}
