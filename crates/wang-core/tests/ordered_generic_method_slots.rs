use wang_core::driver::build_sources;
use wang_core::types::{IntTy, Type};

const CLASS: &str = r#"
pub class Choice {
    preferred: bool;
    pub fn Pick<T, U>(other: U, payload: T) -> T {
        if (self.preferred) { return payload; }
        return payload;
    }
}
"#;

#[test]
fn checked_ordinary_method_instances_bind_owner_and_declared_tuple_order() {
    let main = r#"
import "left.wang" as left;
import "right.wang" as right;
fn main() {
    let a = new left.Choice { preferred: true };
    let b = new right.Choice { preferred: false };
    let first: int32 = a.Pick("a", 7);
    let repeated: int32 = a.Pick("different", 9);
    let reversed: string = a.Pick(7, "b");
    let other_owner: int32 = b.Pick("a", 7);
}
"#;
    let checked = build_sources("main.wang", &[
        ("main.wang".into(), main.into()), ("left.wang".into(), CLASS.into()),
        ("right.wang".into(), CLASS.into()),
    ]).unwrap();
    let mut instances = checked.functions.values().filter_map(|def| {
        def.generic_instance.as_ref().filter(|instance| instance.template.ends_with("::Choice::Pick"))
            .map(|instance| (def, instance))
    }).collect::<Vec<_>>();
    instances.sort_unstable_by(|a, b| a.0.key.cmp(&b.0.key));
    assert_eq!(instances.len(), 3, "same tuple and owner must reuse one concrete declaration");
    let int = Type::Int(IntTy::I32);
    let ordered = [int.clone(), Type::Str];
    let reversed = [Type::Str, int.clone()];
    let forward = instances.iter().filter(|(_, instance)| instance.concrete_types.as_slice() == ordered.as_slice())
        .collect::<Vec<_>>();
    assert_eq!(forward.len(), 2);
    assert_ne!(forward[0].1.template, forward[1].1.template);
    assert_ne!(forward[0].0.module, forward[1].0.module);
    let reverse = instances.iter().find(|(_, instance)| instance.concrete_types.as_slice() == reversed.as_slice()).unwrap();
    assert!(forward.iter().any(|entry| entry.1.template == reverse.1.template));
    for (def, instance) in instances {
        assert_eq!(def.ret, instance.concrete_types[0]);
        assert_eq!(def.params[0].1, instance.concrete_types[1]);
        assert_eq!(def.params[1].1, instance.concrete_types[0]);
    }
}

#[test]
fn method_slot_mismatches_and_type_parameter_applications_are_source_errors() {
    let invalid = [
        (r#"class Choice { flag: bool; fn Pick<T,U>(first: T, second: U) -> T { return second; } }
            fn main() {}"#, "E_GENERIC_SLOT"),
        (r#"fn Bad<T>(value: T<int32>) -> T { return value; }
            fn main() {}"#, "E_GENERIC_SLOT_APPLICATION"),
        (r#"class Choice { flag: bool; fn Pick<T>(value: T) -> T<int32> { return value; } }
            fn main() {}"#, "E_GENERIC_SLOT_APPLICATION"),
        (r#"fn Bad<T>(value: List<T<int32>>) -> int32 { return 1; }
            fn main() {}"#, "E_GENERIC_SLOT_APPLICATION"),
    ];
    for (source, code) in invalid {
        let errors = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap_err();
        assert!(errors.iter().any(|error| error.code.as_deref() == Some(code)), "{source}: {errors:?}");
    }
}
