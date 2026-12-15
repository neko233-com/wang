//! JSONL diagnostics for one explicit, non-watching run. Watch lifecycle
//! events and the program's own stderr are not CLI diagnostics.
use std::path::Path;
use std::process::exit;

use super::{emit_diagnostics, validate_profile};
use wang_core::{
    driver::build_project, host::StdHost, interp::FreshCliFailure, manifest::Project,
    source::Diagnostic, Vm,
};

pub(super) fn run_source(path: &Path, args: Vec<String>, profile: Option<&str>) {
    let result = || -> Result<i32, Vec<Diagnostic>> {
        let setup_failure = |message| vec![Diagnostic::error_plain(message)];
        let project = Project::discover(path).map_err(setup_failure)?;
        validate_profile(&project, profile).map_err(setup_failure)?;
        let build = build_project(&project, profile)?;
        Vm::<StdHost>::run_fresh_cli(build.program, build.allowed_modules.as_ref(), args)
            .map_err(fresh_diagnostics)
    };
    finish(result(), "source run failed");
}

pub(super) fn run_archive(path: &Path, args: Vec<String>) {
    let result = || -> Result<i32, Vec<Diagnostic>> {
        // Same interpreter target, ABI and capability checks as a text run.
        // The opener returns one string, not structured source locations.
        let package = wang_core::wanglib::open(path)
            .map_err(|message| vec![Diagnostic::error_plain(message)])?;
        let allowed = package.runtime_capability_ceiling();
        Vm::<StdHost>::run_fresh_cli(package.program, allowed.as_ref(), args).map_err(fresh_diagnostics)
    };
    finish(result(), "archive run failed");
}

fn fresh_diagnostics(failure: FreshCliFailure) -> Vec<Diagnostic> {
    match failure {
        FreshCliFailure::Load(diagnostics) | FreshCliFailure::Run(diagnostics) => diagnostics,
    }
}

// The VM and its loaded program leave scope before an explicit process exit.
fn finish(result: Result<i32, Vec<Diagnostic>>, fallback: &str) {
    match result {
        Ok(0) => {}
        Ok(code) => exit(code),
        Err(mut diagnostics) => {
            if diagnostics.is_empty() {
                diagnostics.push(Diagnostic::error_plain(fallback));
            }
            emit_diagnostics(&diagnostics, "json");
            // A returned error string would add a non-JSON footer in main.
            exit(1);
        }
    }
}
