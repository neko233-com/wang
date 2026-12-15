//! In-memory compilation only; no pruned variant can produce an image.
use crate::{AotCompiler, Build};
use std::collections::HashSet;
use std::path::PathBuf;
use wang_core::driver::build_sources;

#[test]
fn field_target_native_keeps_all_ambiguous_declarations_even_without_value_rows() {
    let p = build_sources("main.wang", &[
        ("main.wang".into(), r#"
            import "left.wang" as left;
            import "right.wang" as right;
            fn lookup(target: string) -> string {
                return Reflect.FieldType(target, "absent");
            }
            fn main() { Io.Println(lookup("Missing")); }
        "#.into()),
        ("left.wang".into(), "pub class Cell { a: int32; }".into()),
        ("right.wang".into(), "pub class Cell { b: int32; }".into()),
    ]).unwrap();
    for module in ["left", "right", "reflect"] {
        let mut build = Build::from_checked(p.clone(), PathBuf::new(), "fields", "0.1.0");
        build.prune_modules(&HashSet::from([module.to_owned()]));
        let error = AotCompiler::new(&build, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false)
            .unwrap().compile().unwrap_err();
        if module == "reflect" {
            assert!(error.contains("builtin module `reflect` is pruned"), "{error}");
        } else {
            assert!(error.contains("E_TRIM_REFLECTION: Reflect.FieldType")
                && error.contains(&format!("pruned module `{module}`")), "{error}");
        }
    }
}
