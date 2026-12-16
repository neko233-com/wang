#![cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use super::*;

const TYPED: &str = r#"
async fn echo(x: int32) -> int32 { return x; }
fn main() {
    let pending: Task<int32> = Task.Launch(echo, -2147483648);
    let result: int32 = await pending;
    Io.Println(result);
}
"#;

fn policy(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_owned()).collect()
}

fn code(errors: Vec<Diagnostic>, expected: &str) {
    assert!(errors.iter().any(|d| d.code.as_deref() == Some(expected)), "{errors:?}");
}

#[test]
fn only_dedicated_cold_source_check_builds_typed_plan() {
    let checked = check_typed_cold_snapshot("main.wang", TYPED, &policy(&["Task", "Io"]), false).unwrap();
    assert!(checked.uses_typed_tasks());
    code(build_sources("main.wang", &[("main.wang".into(), TYPED.into())]).unwrap_err(),
        "E_TYPED_TASK_EXECUTOR");
    code(check_typed_cold_snapshot("main.wang", TYPED, &policy(&["Io"]), false).unwrap_err(),
        "E_MODULE_DENIED");
    code(check_typed_cold_snapshot("main.wang", TYPED, &policy(&["Task"]), false).unwrap_err(),
        "E_MODULE_DENIED");
}

#[test]
fn one_supplied_import_free_canonical_entry_and_actual_typed_sites_are_required() {
    let allowed = policy(&["Task", "Io"]);
    let imported = format!("import \"main.wang\" as same;\n{TYPED}");
    code(check_typed_cold_snapshot("main.wang", &imported, &allowed, false).unwrap_err(),
        "E_ARCHIVE_TYPED_SOURCE");
    for path in ["./main.wang", "../main.wang", "dir\\main.wang", "main.txt"] {
        assert!(check_typed_cold_snapshot(path, TYPED, &allowed, false).is_err(), "{path}");
    }
    code(check_typed_cold_snapshot("main.wang", "fn main() {}", &allowed, false).unwrap_err(),
        "E_ARCHIVE_TYPED_SOURCE");
}
