use std::{path::PathBuf, sync::Arc};
use wang_core::{
    driver::{build_script, build_sources},
    manifest::{Manifest, Project},
    parser::ScriptInput,
    BufferHost, CheckedProject, Diagnostic, Value, Vm,
};

const SAMPLE: &str = include_str!("../../../tests/fixtures/simd-windows-contract.wang");

fn check(source: &str) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
}

#[test]
fn full_simd_windows_require_concrete_inputs_without_widening_vector_escape() {
    for (source, code, fragment) in [
        ("fn f<T>(b:T) { Simd.Load(b, 0); }", Some("E_SIMD_BUFFER"), "concrete `bytes` buffer"),
        ("fn f<T>(b:T, v:int32x4) { Simd.Store(b, 0, v); }", Some("E_SIMD_BUFFER"), "concrete `bytes` buffer"),
        ("fn f<T>(b:T) { Simd.LoadFloat32(b, 0); }", Some("E_SIMD_BUFFER"), "concrete `bytes` buffer"),
        ("fn f<T>(b:bytes, at:T) { Simd.Load(b, at); }", Some("E_SIMD_OFFSET"), "concrete int32 offset"),
        ("fn f(b:bytes, at:any, v:float32x4) { Simd.StoreFloat32(b, at, v); }",
            Some("E_SIMD_OFFSET"), "concrete int32 offset"),
        ("fn f(b:bytes, at:int64) { Simd.Load(b, at); }", None, "type mismatch"),
        ("fn f(v:int32x4) -> any { return v; }", None, "cannot return SIMD vectors"),
        ("fn f(v:float32x4) -> any { return v; }", None, "cannot return SIMD vectors"),
        ("fn f(v:float32x4, n:int32) { Simd.LaneFloat32(v, n); }",
            Some("E_SIMD_LANE"), "integer literal index in 0..3"),
    ] {
        let issues = check(&format!("{source} fn main() {{}}")).expect_err("static refusal only");
        assert!(issues.iter().any(|d| code.is_none_or(|code| d.code.as_deref() == Some(code))
            && d.span.is_some() && d.message.contains(fragment)), "{source}: {issues:?}");
    }
    check("fn f(b:bytes, at:int16) { let v = Simd.Load(b, at); Simd.Store(b, 1 + 1, v); } fn main() {}")
        .expect("lossless widening and contextual ordinary offset expressions remain valid");

    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut manifest = Manifest::synthetic("simd-contract-denial", "main.wang");
    manifest.modules.allow = vec!["Simd".into()];
    manifest.modules.deny = vec!["Simd".into()];
    let project = Project { entry: root.join("main.wang"), root, manifest, single_file: true };
    for expression in ["Simd.Int32x4(1,2,3,4)", "Simd.Float32x4(1.0,2.0,3.0,4.0)"] {
        let source = format!("fn main() {{ let v = {expression}; }}");
        let issues = build_script(&project, None, source, ScriptInput::None).err().unwrap();
        assert!(issues.iter().any(|d| d.code.as_deref() == Some("E_MODULE_DENIED")), "{issues:?}");
    }
}

#[test]
fn ordinary_checked_simd_failures_preserve_owned_bytes_and_skip_suffix() {
    let program = check(SAMPLE).unwrap();
    let key = format!("m{}::failed_data", program.entry);
    for (mode, diagnostic) in [
        ("full-window", "Simd.Store: byte range out of bounds"),
        ("tail-window", "Simd.StoreFloat32Tail: byte range out of bounds"),
        ("ordered-nan", "cannot compare NaN"),
    ] {
        let host = BufferHost { args: vec![mode.into()], ..BufferHost::new() };
        let mut vm = Vm::new(host);
        vm.load(program.clone(), false).unwrap();
        let errors = vm.run().unwrap_err();
        let [error] = errors.as_slice() else { panic!("{mode}: {errors:?}") };
        assert!(error.message.ends_with(diagnostic), "{mode}: {errors:?}");
        assert!(vm.host().take_out().is_empty(), "{mode}: suffix ran");
        let Value::Bytes(bytes) = &vm.globals()[&key] else { panic!("missing fixture buffer"); };
        assert_eq!(bytes.borrow().as_slice(), b"abcdefghijklmnop");
    }
}
