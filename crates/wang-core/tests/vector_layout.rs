use wang_core::{driver::build_sources, host::BufferHost, value::Value, Vm};

fn reject(source: &str, fragment: &str) {
    let files = [("main.wang".to_string(), source.to_string())];
    let errors = build_sources("main.wang", &files).expect_err("unexpected success");
    assert!(
        errors
            .iter()
            .any(|e| e.span.is_some() && e.message.contains(fragment)),
        "{source}: {errors:?}"
    );
}

fn load(source: &str) -> Vm<BufferHost> {
    let files = [("main.wang".to_string(), source.to_string())];
    let mut vm = Vm::new(BufferHost::new());
    vm.load(build_sources("main.wang", &files).unwrap(), false)
        .unwrap();
    vm
}

#[test]
fn vector_layout_rejects_non_vector_slots() {
    for source in [
        "var g: int32x4; fn main() {}",
        "let g = Simd.Int32x4(1, 2, 3, 4); fn main() {}",
        "class Cell { v: int32x4; } fn main() {}",
        "interface Source { fn read() -> int32x4; } fn main() {}",
        "extern \"demo.dll\" { fn read() -> int32x4; } fn main() {}",
        "fn main(v: int32x4) {}",
        "fn items(xs: [int32x4]) {} fn main() {}",
        "fn items(xs: List<int32x4>) {} fn main() {}",
        "fn main() { let xs = [Simd.Int32x4(0, 1, 2, 3)]; }",
        "fn boxed(v: int32x4) -> any { return v; } fn main() {}",
        "fn boxed(v: int32x4) { let x: any = v; } fn main() {}",
        "fn boxed(v: int32x4) { let x = v as any; } fn main() {}",
        "fn unbox(v: any) -> int32x4 { return v as int32x4; } fn main() {}",
        "fn take<T>(v: T) {} fn main() { take(Simd.Int32x4(1, 2, 3, 4)); }",
        "fn work(v: int32x4) {} fn main() { wang func work(Simd.Int32x4(1, 2, 3, 4)); }",
        "fn work(v: int32x4) {} fn main() { Task.Launch(work, Simd.Int32x4(1, 2, 3, 4)); }",
        "fn main() { let x = Rc.New(Simd.Int32x4(1, 2, 3, 4)); }",
    ] {
        reject(source, "int32x4");
    }
}

#[test]
fn simd_requires_exact_arguments_and_literal_lane() {
    for index in ["-1", "4", "1 + 1", "i"] {
        reject(
            &format!("fn main() {{ let i = 2; Simd.Lane(Simd.Int32x4(0, 1, 2, 3), {index}); }}"),
            "integer literal index in 0..3",
        );
    }
    for (call, expected) in [
        ("Simd.Int32x4(1, 2, 3)", "expects 4"),
        ("Simd.Int32x4(1, 2, 3, 2147483648)", "does not fit"),
        ("Simd.Add(v, 1)", "type mismatch"),
        ("Simd.Load(1, 0)", "type mismatch"),
        ("Simd.Store(Bytes.New(16), 0, 1)", "type mismatch"),
        ("Simd.Load(Bytes.New(16), 0.5)", "type mismatch"),
    ] {
        reject(
            &format!("fn main() {{ let v = Simd.Int32x4(0, 1, 2, 3); {call}; }}"),
            expected,
        );
    }
}

#[test]
fn load_store_allow_unaligned_little_endian_windows_and_copy_on_load() {
    let mut vm = load(
        r#"
        var data: bytes = b"abcdefghijklmnopq";
        fn main() {
            let v = Simd.Int32x4(16909060, -2147483648, -1, 2147483647);
            Simd.Store(data, 1, v);
            let snapshot = Simd.Load(data, 1);
            data[1] = 0;
            AssertEq(snapshot, v);
            AssertEq(Simd.Lane(Simd.Load(data, 1), 0), 16909056);
        }
    "#,
    );
    assert_eq!(vm.run().unwrap(), 0);
    let Value::Bytes(data) = &vm.globals()["m0::data"] else {
        panic!("missing buffer")
    };
    assert_eq!(
        data.borrow().as_slice(),
        &[b'a', 0, 3, 2, 1, 0, 0, 0, 128, 255, 255, 255, 255, 255, 255, 255, 127,]
    );
}

#[test]
fn invalid_windows_panic_before_any_write() {
    for offset in [-1, 1, 2147483647] {
        for (op, tail) in [("Load", ""), ("Store", ", Simd.Int32x4(0, 1, 2, 3)")] {
            let mut vm = load(&format!(
                "var data: bytes = b\"abcdefghijklmnop\"; fn main() {{ Simd.{op}(data, {offset}{tail}); }}"
            ));
            let diagnostics = vm.run().unwrap_err();
            let message = format!("Simd.{op}: byte range out of bounds");
            assert!(
                diagnostics.iter().any(|e| e.message.contains(&message)),
                "{diagnostics:?}"
            );
            let Value::Bytes(data) = &vm.globals()["m0::data"] else {
                panic!("missing buffer")
            };
            assert_eq!(data.borrow().as_slice(), b"abcdefghijklmnop");
        }
    }
}
