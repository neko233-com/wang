use wang_core::{
    driver::build_sources,
    ir::{checked_result_temporary_call, executable_body, Call, CallTarget, Statement},
    checker::CheckedProject,
    Diagnostic,
};
use std::sync::Arc;

const SOURCE: &str = include_str!("../../../tests/fixtures/result-reader-stat-check.wang");
const READ: &str = "    let proposed = read_stat(player, bonus);";
const MODULE_READER: &str = "pub fn read_stat(player: Arc<int64>, bonus: int64) -> int64 { return player.Get() + bonus; }\n";

fn check(text: &str, other: Option<&str>) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    let mut files = vec![("main.wang".into(), text.into())];
    if let Some(source) = other {
        files.push(("reader.wang".into(), source.into()));
    }
    build_sources("main.wang", &files)
}

#[test]
fn one_reader_hop_preserves_the_exact_result_temporary_slot() {
    let project = check(SOURCE, None).expect("legal stat validator");
    let public_main = project.entry;
    let commit = &project.functions[&format!("m{public_main}::commit_stat")];
    let body = executable_body(&project, commit).unwrap().unwrap();
    let Statement::PropagateResult { operand, .. } = &body.instructions[0].op
        else { panic!("expected the existing checked propagation edge"); };
    let certificate = checked_result_temporary_call(&project, operand).unwrap().unwrap();
    assert_eq!((certificate.module, certificate.name), (public_main, "validate_stat"));
    assert_eq!(certificate.owned, [1]);

    let observed = &project.functions[&format!("m{public_main}::validate_stat")];
    let body = executable_body(&project, observed).unwrap().unwrap();
    let Statement::Bind { init, .. } = &body.instructions[0].op
        else { panic!("expected the copied reader result"); };
    let call = Call::lower(init, &project.resolutions[init.id as usize]).unwrap();
    assert!(matches!(
        call.target,
        CallTarget::Function { module, name: "read_stat", is_extern: false } if module == public_main
    ));
    assert_eq!(call.arguments().len(), 2);
}

#[test]
fn reader_hop_budget_and_nonretention_are_not_general_authority() {
    assert_eq!(SOURCE.matches(READ).count(), 1);
    for (text, other) in [
        (SOURCE.replace(READ, "    let proposed = read_stat(player, bonus) + read_stat(player, bonus);"), None),
        (SOURCE.replace("fn read_stat(", "pub fn read_stat("), None),
        (SOURCE.replace("    return player.Get() + bonus;", "    trace = 8; return player.Get() + bonus;"), None),
        (SOURCE.replace(READ, "    let proposed = reader.read_stat(player, bonus);")
            .replacen("var trace", "import \"reader.wang\" as reader;\nvar trace", 1),
            Some(MODULE_READER)),
        (SOURCE.replace("    return player.Get() + bonus;", "    return recurse(player, bonus);")
            .replace("fn validate_stat(", "fn recurse(value: Arc<int64>, extra: int64) -> int64 { return read_stat(value, extra); }\n\nfn validate_stat("), None),
    ] {
        let errors = check(&text, other).expect_err("unproved reader must be a compile-time refusal");
        let finding = errors.iter().find(|d| d.code.as_deref() == Some("E_RESULT_TEMP_BORROW"))
            .unwrap_or_else(|| panic!("{errors:?}"));
        let span = finding.span.expect("original owning operand span");
        assert_eq!(&text[span.start as usize..span.end as usize], "player.Clone()");
    }
}
