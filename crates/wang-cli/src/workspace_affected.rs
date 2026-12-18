//! One buffered result of checking explicitly selected declared entry roots.
use std::{
    io::{self, Write},
    path::{Path, PathBuf},
};

use serde_json::{json, Value};
use wang_core::driver::{check_workspace_affected, WorkspaceAffectedCheck};

use crate::inspect::check_session::bounded_source_diagnostics;

const FORMAT: &str = "wang-workspace-affected-check/1";
const OUTPUT_BYTES: usize = 256 * 1024;

fn refused(diagnostics: Value) -> Value {
    json!({
        "format": FORMAT, "ok": false,
        "scope": "declared-local-workspace-entry-check", "may_skip_unlisted": false,
        "production_full_gate": false, "selection": null, "checked": [],
        "failed": null, "unselected": [], "not_attempted": [], "diagnostics": diagnostics,
    })
}

fn success_or_member_error(result: WorkspaceAffectedCheck) -> Value {
    let WorkspaceAffectedCheck { root, impact, checked, unselected, not_attempted, failure } = result;
    let ok = failure.is_none();
    let (failed, diagnostics) = match failure {
        Some(failed) => (Some(failed.member), bounded_source_diagnostics(&root, failed.diagnostics)),
        None => (None, json!({"items":[],"truncated":false})),
    };
    json!({
        "format": FORMAT, "ok": ok,
        "scope": "declared-local-workspace-entry-check", "may_skip_unlisted": false,
        "production_full_gate": false, "selection": impact,
        "checked": checked, "failed": failed, "unselected": unselected,
        "not_attempted": not_attempted, "diagnostics": diagnostics,
    })
}

pub(crate) fn run(root: &Path, changed: &[PathBuf]) -> i32 {
    let result = match check_workspace_affected(root, changed) {
        Ok(result) => success_or_member_error(result),
        Err(errors) => refused(bounded_source_diagnostics(root, errors)),
    };
    let mut ok = result["ok"].as_bool() == Some(true);
    let mut bytes = match serde_json::to_vec(&result) {
        Ok(bytes) if bytes.len() < OUTPUT_BYTES => bytes,
        _ => {
            ok = false;
            // Fixed one-entry diagnostic, not a prefix of an oversized reply.
            serde_json::to_vec(&refused(json!({"items":[{
                "code":"E_WORKSPACE_AFFECTED_OUTPUT",
                "severity":"error",
                "message":"bounded affected-check output limit exceeded",
                "location":null
            }],"truncated":true}))).expect("fixed affected-check response")
        }
    };
    bytes.push(b'\n');
    let mut stdout = io::stdout().lock();
    if stdout.write_all(&bytes).and_then(|()| stdout.flush()).is_err() {
        eprintln!("E_WORKSPACE_AFFECTED_OUTPUT: could not deliver the checked response");
        return 1;
    }
    if ok { 0 } else { 1 }
}
