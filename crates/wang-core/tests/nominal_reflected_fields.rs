use std::{path::PathBuf, sync::Arc};

use wang_core::{
    driver::build_sources, wanglib, BufferHost, Build, CheckedProject, Value, Vm,
};

const VALID: &str = include_str!("../../../tests/fixtures/nominal-reference-field-write/Main.wang");

fn both(source: Arc<CheckedProject>) -> [Arc<CheckedProject>; 2] {
    let bytes = wanglib::encode_for(
        &Build::from_checked(source.clone(), PathBuf::from("."), "nominal-field", "0.1.0"),
        "server",
    ).unwrap();
    assert!(bytes.len() <= 8192);
    let reopened = wanglib::open_bytes(&bytes).unwrap().program;
    assert!(!Arc::ptr_eq(&source, &reopened));
    [source, reopened]
}

#[test]
fn checked_reflected_references_work_in_source_and_reopened_abi2() {
    assert!(VALID.len() <= 1024);
    let source = build_sources("main.wang", &[("main.wang".into(), VALID.into())]).unwrap();
    for project in both(source) {
        let mut vm = Vm::new(BufferHost::default());
        vm.load(project, false).unwrap();
        assert_eq!(vm.run().unwrap(), 0);
        assert_eq!(vm.host().out, "nominal-field:42\n");
    }
}

#[test]
fn nominal_class_and_interface_field_guards_refuse_before_mutation() {
    let main = r#"
        import "other.wang" as other;
        interface View { fn read_value() -> int32; }
        class Leaf { amount: int32; }
        class Sample implements View {
            amount: int32;
            fn read_value() -> int32 { return self.amount; }
        }
        class Holder implements View {
            child: Leaf;
            view: View;
            fn read_value() -> int32 { return self.child.amount; }
        }
        fn make() -> Holder {
            return new Holder { child: new Leaf { amount: 4 }, view: new Sample { amount: 2 } };
        }
        fn foreign() -> other.Leaf { return new other.Leaf { amount: 19 }; }
        fn sample() -> Sample { return new Sample { amount: 6 }; }
        fn by_name(h: Holder, name: string, candidate: any) -> bool {
            return Reflect.FieldSet(h, name, candidate);
        }
        fn erased(h: any, candidate: any) -> bool {
            return Reflect.FieldSet(h, "child", candidate);
        }
        fn verify(h: Holder) -> int32 { return h.child.amount * 10 + h.view.read_value(); }
        fn main() {}
    "#;
    let other = r#"
        pub class Leaf {
            amount: int32;
            fn read_value() -> int32 { return self.amount; }
        }
    "#;
    let source = build_sources("main.wang", &[
        ("main.wang".into(), main.into()),
        ("other.wang".into(), other.into()),
    ]).unwrap();

    for project in both(source) {
        let entry = project.entry;
        let mut vm = Vm::new(BufferHost::default());
        vm.load(project, false).unwrap();
        let holder = vm.run_function(entry, "make", vec![]).unwrap();
        let foreign = vm.run_function(entry, "foreign", vec![]).unwrap();
        for (callee, field, candidate) in [
            ("by_name", Some("child"), Value::Bool(false)),
            ("erased", None, foreign.clone()),
            ("by_name", Some("view"), foreign),
        ] {
            let mut args = vec![holder.clone()];
            if let Some(field) = field { args.push(Value::str(field)); }
            args.push(candidate);
            let problems = vm.run_function(entry, callee, args).unwrap_err();
            assert!(problems.iter().any(|p| p.message.contains("requires its declared non-null reference type")),
                "{callee}: {problems:?}");
            assert!(matches!(vm.run_function(entry, "verify", vec![holder.clone()]).unwrap(), Value::Int(42)));
        }

        let sample = vm.run_function(entry, "sample", vec![]).unwrap();
        let installed = vm.run_function(entry, "by_name", vec![holder.clone(), Value::str("view"), holder.clone()]);
        let self_read = vm.run_function(entry, "verify", vec![holder.clone()]);
        // Clear the temporary self-reference even before asserting its result.
        let restored = vm.run_function(entry, "by_name", vec![holder.clone(), Value::str("view"), sample]);
        assert!(matches!(installed, Ok(Value::Bool(true))), "{installed:?}");
        assert!(matches!(self_read, Ok(Value::Int(44))), "{self_read:?}");
        assert!(matches!(restored, Ok(Value::Bool(true))), "{restored:?}");
        assert!(matches!(vm.run_function(entry, "verify", vec![holder]).unwrap(), Value::Int(46)));
    }
}
