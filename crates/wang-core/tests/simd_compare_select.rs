use wang_core::{checker::Res, driver::build_sources, ir::SimdOp, BufferHost, Vm};

const FIXTURE: &str = include_str!("../../../tests/simd-float32-compare-select.test.wang");
const EXPECTED: &str =
    "int32x4(-1, 0, 0, 0)\nint32x4(0, 0, 0, -1)\n3212836864\n1065353216\n2147483648\n1077936128\n12345\n";

#[test]
fn moving_boxes_execute_the_checked_simd_pair() {
    let project = build_sources("main.wang", &[("main.wang".into(), FIXTURE.into())]).unwrap();
    assert!(project.resolutions.iter().any(|res| matches!(res, Res::Simd { op: SimdOp::LessFloat32 })));
    assert!(project.resolutions.iter().any(|res| matches!(res, Res::Simd { op: SimdOp::SelectFloat32 })));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, EXPECTED);
}

#[test]
fn checked_pair_refuses_mixed_types_and_unproven_execution_modes() {
    let restrict = [
        (r#"fn main() {
            let i = Simd.Int32x4(0, 0, 0, 0);
            let f = Simd.Float32x4(0.0, 0.0, 0.0, 0.0);
            let m = Simd.LessFloat32(i, f);
        }"#, "type mismatch"),
        (r#"fn main() {
            let f = Simd.Float32x4(0.0, 0.0, 0.0, 0.0);
            let m = Simd.SelectFloat32(f, f, f);
        }"#, "type mismatch"),
        (r#"fn main() {
            let m = Simd.Int32x4(0, 0, 0, 0);
            let f = Simd.Float32x4(0.0, 0.0, 0.0, 0.0);
            let v = Simd.SelectFloat32(m, f, m);
        }"#, "type mismatch"),
        (r#"fn main() {
            let f = Simd.Float32x4(0.0, 0.0, 0.0, 0.0);
            let v = Simd.LessFloat32(f);
        }"#, "expects 2 argument"),
        (r#"@NoPanic fn cannot_prove(a: float32x4, b: float32x4) -> int32x4 {
            return Simd.LessFloat32(a, b);
        }
        fn main() {}"#, "@NoPanic"),
        (r#"@NoAlloc fn cannot_prove(m: int32x4, a: float32x4, b: float32x4) -> float32x4 {
            return Simd.SelectFloat32(m, a, b);
        }
        fn main() {}"#, "unverified builtin"),
        (r#"fn worker() {
            let a = Simd.Float32x4(0.0, 0.0, 0.0, 0.0);
            let m = Simd.LessFloat32(a, a);
        }
        fn main() { Task.LaunchFallible(worker); }"#, "outside checked scoped task execution"),
    ];
    for (source, expected) in restrict {
        let diagnostics = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(diagnostics.iter().any(|diag| diag.message.contains(expected)), "{source}\n{diagnostics:?}");
    }
}
