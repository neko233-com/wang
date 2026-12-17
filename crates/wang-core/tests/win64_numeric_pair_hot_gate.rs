#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]

use std::sync::Arc;
use wang_core::{driver::build_sources, host::BufferHost, Value, Vm};

#[test]
fn hot_numeric_pair_refuses_before_binding_and_preserves_the_generation() {
    let old = r#"
        hot var visits:int32 = 7;
        fn current()->int32 { return visits; }
    "#;
    let provisional = r#"
        extern "wang-fixture-absent-numeric-pair-4d72b8.dll" {
            fn provisional_pair(a:int32, b:float64)->int32;
        }
        hot var visits:int32 = 30;
        fn stage()->int32 {
            visits += 50;
            return provisional_pair(-2, 1.5);
        }
        var probe:int32 = stage();
        fn current()->int32 { return visits + 1000; }
    "#;
    let check = |source: &str| build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let old = check(old);
    let provisional = check(provisional);
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old.clone(), false).unwrap();
    let errors = vm.load(provisional.clone(), true).unwrap_err();
    let [error] = errors.as_slice() else { panic!("unexpected candidate diagnostics: {errors:?}") };
    assert_eq!(error.code.as_deref(), Some("E_HOT_RELOAD_UNCOMMITTED_FOREIGN_CALL"));
    assert_eq!(error.span, Some(provisional.functions["m0::provisional_pair"].span));
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
    assert_eq!(vm.reload_count, 0);
    assert!(matches!(vm.run_function(0, "current", vec![]).unwrap(), Value::Int(7)));
}
