//! Machine-readable diagnostics for an ordinary, non-watching source run.
//! Archive and watch entry points also report lifecycle events; they don't
//! use this single-run JSONL stream.
use std::path::Path;
use std::process::exit;

use super::{emit_diagnostics, validate_profile};
use wang_core::{driver::build_project, host::StdHost, manifest::Project, source::Diagnostic, Vm};

pub(super) fn run_source(path: &Path, args: Vec<String>, profile: Option<&str>) {
    let result = || -> Result<i32, Vec<Diagnostic>> {
        let setup_failure = |message| vec![Diagnostic::error_plain(message)];
        let project = Project::discover(path).map_err(setup_failure)?;
        validate_profile(&project, profile).map_err(setup_failure)?;
        let build = build_project(&project, profile)?;
        let mut vm = Vm::new(StdHost::with_args(args));
        vm.set_allowed_modules(build.allowed_modules.as_ref());
        vm.load(build.program, false)?;
        vm.run()
    };
    match result() {
        Ok(0) => {}
        Ok(code) => exit(code),
        Err(mut diagnostics) => {
            if diagnostics.is_empty() {
                diagnostics.push(Diagnostic::error_plain("source run failed"));
            }
            emit_diagnostics(&diagnostics, "json");
            // A returned error string would add a non-JSON footer in main.
            exit(1);
        }
    }
}
