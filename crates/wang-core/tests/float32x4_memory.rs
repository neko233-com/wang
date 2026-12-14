use std::sync::Arc;
use wang_core::checker::Res;
use wang_core::driver::build_sources;
use wang_core::ir::{SimdEffect, SimdElement, SimdMemory, SimdOp};
use wang_core::{BufferHost, CheckedProject, Diagnostic, Type, Value, Vm};

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn float_vector_byte_access_uses_one_checked_effect_and_memory_plan() {
    let p = check(
        r#"fn main() {
        let b = Bytes.New(17);
        let v = Simd.LoadFloat32(b, 1);
        Simd.StoreFloat32(b, 0, v);
    }"#,
    )
    .unwrap();
    for (kind, op, opcode, writes, effect) in [
        (
            Type::Float32x4,
            SimdOp::LoadFloat32,
            "simd.load_f32",
            false,
            SimdEffect::ReadBytes,
        ),
        (
            Type::Void,
            SimdOp::StoreFloat32,
            "simd.store_f32",
            true,
            SimdEffect::WriteBytes,
        ),
    ] {
        let id = p
            .resolutions
            .iter()
            .position(|r| matches!(r, Res::Simd { op: actual } if *actual == op))
            .unwrap();
        assert_eq!(p.types[id], kind);
        assert_eq!(op.opcode(), opcode);
        assert_eq!(op.effect(), effect);
        assert_eq!(
            op.memory(),
            Some(SimdMemory {
                element: SimdElement::Float32,
                writes
            })
        );
        assert_eq!(SimdMemory::WIDTH, 16);
    }
}

#[test]
fn rejects_erased_views_mixed_vectors_and_unproved_effects() {
    for (body, required) in [
        (
            "fn bad(buffer: any) { Simd.LoadFloat32(buffer, 0); }",
            "E_SIMD_BUFFER",
        ),
        (
            "fn bad(buffer: memview) { Simd.LoadFloat32(buffer, 0); }",
            "E_SIMD_BUFFER",
        ),
        (
            "fn bad<T>(buffer: T) { Simd.LoadFloat32(buffer, 0); }",
            "E_SIMD_BUFFER",
        ),
        (
            "fn bad(buffer: string) { Simd.LoadFloat32(buffer, 0); }",
            "E_SIMD_BUFFER",
        ),
        (
            "fn bad(buffer: bytes, value: int32x4) { Simd.StoreFloat32(buffer, 0, value); }",
            "type mismatch",
        ),
        (
            "fn bad(buffer: bytes, value: float32x4) { Simd.Store(buffer, 0, value); }",
            "type mismatch",
        ),
        (
            "fn bad(buffer: bytes) -> any { return Simd.LoadFloat32(buffer, 0); }",
            "float32x4",
        ),
        (
            "fn bad(buffer: bytes) { Simd.LoadFloat32(buffer, 2147483648); }",
            "does not fit",
        ),
        (
            "@NoPanic fn bad(buffer: bytes) { Simd.LoadFloat32(buffer, 0); }",
            "NoPanic",
        ),
    ] {
        let errors = check(&format!("{body} fn main() {{}}")).unwrap_err();
        assert!(
            errors
                .iter()
                .any(|d| d.code.as_deref() == Some(required) || d.message.contains(required)),
            "{body}: {errors:?}"
        );
    }
}

#[test]
fn invalid_float_memory_windows_leave_exact_vm_bytes_unchanged() {
    for (buffer, offset) in [
        ("abcdefghijklmnop", -1),
        ("abcdefghijklmno", 0),
        ("abcdefghijklmnop", 1),
        ("abcdefghijklmnop", 2147483647),
        ("", 0),
    ] {
        for (op, tail) in [
            ("LoadFloat32", ""),
            ("StoreFloat32", ", Simd.Float32x4(1.0, 2.0, 3.0, 4.0)"),
        ] {
            let source = format!(
                "var data: bytes = b\"{buffer}\"; fn main() {{ Simd.{op}(data, {offset}{tail}); }}"
            );
            let mut vm = Vm::new(BufferHost::new());
            vm.load(check(&source).unwrap(), false).unwrap();
            let errors = vm.run().unwrap_err();
            assert!(
                errors.iter().any(|d| d
                    .message
                    .contains(&format!("Simd.{op}: byte range out of bounds"))),
                "{errors:?}"
            );
            let Value::Bytes(data) = &vm.globals()["m0::data"] else {
                panic!("missing checked byte buffer")
            };
            assert_eq!(data.borrow().as_slice(), buffer.as_bytes());
        }
    }
}
