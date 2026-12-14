use std::collections::HashMap;

use wang_core::{checker::Res, driver::{build_sources, build_sources_with_links}, BufferHost, Vm};

const PROGRAM: &str = include_str!("../../../tests/b05-module-payload-enums.test.wang");
const MOTION: &str = include_str!("../../../tests/fixtures/b05-module-payload/motion.wang");
const PHYSICS: &str = include_str!("../../../tests/fixtures/b05-module-payload/physics.wang");
const MOTION_PATH: &str = "fixtures/b05-module-payload/motion.wang";
const PHYSICS_PATH: &str = "fixtures/b05-module-payload/physics.wang";
const EXPECTED: &str = "9\n10\n20\n-7\n10\n20\n0\n10\n20\n8\n-2\n17\n";

#[test]
fn file_aliases_share_one_checked_case_identity_across_three_modules() {
    let project = build_sources("main.wang", &[
        ("main.wang".into(), PROGRAM.into()),
        (MOTION_PATH.into(), MOTION.into()),
        (PHYSICS_PATH.into(), PHYSICS.into()),
    ]).unwrap();
    let owner = project.modules[project.entry].aliases["one"];
    assert_eq!(project.modules[project.entry].aliases["also"], owner);
    let physics = project.modules[project.entry].aliases["physics"];
    assert_eq!(project.modules[physics].aliases["wire"], owner);
    assert_eq!(project.modules.len(), 3);
    let mut constructors = 0;
    let mut patterns = 0;
    for res in &project.resolutions {
        let case = match res {
            Res::PayloadConstructor(case) => { constructors += 1; case }
            Res::PayloadPattern { case, .. } => { patterns += 1; case }
            _ => continue,
        };
        assert_eq!(case.owner_module(), owner);
        assert_eq!(case.enum_key(), format!("m{owner}::Motion"));
    }
    assert!(constructors >= 5 && patterns == 7, "{constructors}, {patterns}");
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project, false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, EXPECTED);
}

fn rejects(main: &str, imported: &str, code: &str, message: &str) {
    let source = [
        ("main.wang".into(), main.into()),
        ("motion.wang".into(), imported.into()),
        ("other.wang".into(), MOTION.into()),
    ];
    let diagnostics = build_sources("main.wang", &source).unwrap_err();
    assert!(diagnostics.iter().any(|d| d.code.as_deref() == Some(code)
        && d.message.contains(message)), "{diagnostics:?}");
}

#[test]
fn visibility_nominal_identity_and_cross_module_signature_are_closed() {
    rejects(
        r#"import "motion.wang" as a; fn main() { let state = a.motion.Idle(); }"#,
        "enum motion { Idle(), Moving(int32) }",
        "E_PAYLOAD_ENUM_CONTEXT", "private",
    );
    rejects(
        r#"import "motion.wang" as a; fn main() { let state: a.motion = a.motion.Idle(); }"#,
        "enum motion { Idle(), Moving(int32) }",
        "E_PAYLOAD_ENUM_CONTEXT", "private",
    );
    rejects(
        r#"import "motion.wang" as a; import "other.wang" as b;
            fn main() { let value: a.Motion = b.Motion.Idle(); }"#,
        MOTION, "E_PAYLOAD_ENUM_CONTEXT", "declarations are different",
    );
    rejects(
        r#"import "motion.wang" as a; import "other.wang" as b;
            fn main() { let value = match (a.Motion.Moving(1)) { b.Motion.Moving(p) => p, _ => 0 }; }"#,
        MOTION, "E_PAYLOAD_ENUM_PATTERN", "exact enum",
    );
    rejects(
        r#"import "motion.wang" as a;
            fn main() { let value = match (a.Motion.Moving(1)) { a.Motion.Idle() => 0, a.Motion.Moving(v) if (v > 0) => v }; }"#,
        MOTION, "E_MATCH_MISSING", "non-exhaustive",
    );
    rejects(
        r#"import "motion.wang" as a; fn main() { let value = a.private_export(); }"#,
        "enum Motion { Idle(), Moving(int32) } fn private_export() -> Motion { return Motion.Idle(); }",
        "E_PAYLOAD_ENUM_CONTEXT", "private to its defining module",
    );
    rejects(
        r#"import "motion.wang" as a;
            fn main() { let first = a.Motion.Idle(); let a = 1; let value = match (first) { a.Motion.Idle() => 0, _ => 9 }; }"#,
        MOTION, "E_PAYLOAD_ENUM_PATTERN", "exact enum",
    );
}

#[test]
fn package_edges_cannot_confer_file_provenance_even_for_the_same_target() {
    let links = HashMap::from([(("main.wang".into(), "state".into()), "motion.wang".into())]);
    for main in [
        r#"import state as pkg; fn main() { let value = pkg.Motion.Idle(); }"#,
        r#"import "motion.wang" as file; import state as pkg; fn main() { let value = file.Motion.Idle(); }"#,
        r#"import state as pkg; import "motion.wang" as file; fn main() { let value: file.Motion = file.Motion.Idle(); }"#,
    ] {
        let diag = build_sources_with_links("main.wang", &[
            ("main.wang".into(), main.into()),
            ("motion.wang".into(), MOTION.into()),
        ], &links).unwrap_err();
        assert!(diag.iter().any(|d| d.code.as_deref() == Some("E_PAYLOAD_ENUM_CONTEXT")
            && d.message.contains("direct project source-file")), "{diag:?}");
    }
}

#[test]
fn ambiguous_archive_imports_never_prove_payload_identity() {
    let sources = |body: &str| [
        ("main.wang".into(), format!(
            r#"import "first.wang" as a; import "motion.wang" as a; {body}"#,
        )),
        ("first.wang".into(), MOTION.into()),
        ("motion.wang".into(), MOTION.into()),
    ];
    // Do not change legacy archive behavior for unrelated declarations.
    assert!(build_sources("main.wang", &sources("fn main() { Io.Println(a.Legacy.Active); }")).is_ok());
    let diags = build_sources("main.wang",
        &sources("fn main() { let state = a.Motion.Idle(); }")).unwrap_err();
    assert!(diags.iter().any(|d| d.code.as_deref() == Some("E_PAYLOAD_ENUM_CONTEXT")
        && d.message.contains("unproven alias")), "{diags:?}");
}
