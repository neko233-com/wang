//! Read-only test discovery for IDEs and Wang tools. No lifecycle, VM, or AOT.
use super::{build_project, validate_profile, Project};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use wang_core::{testing, Diagnostic};

#[derive(Serialize)]
struct Test {
    file: String,
    group: String,
    function: String,
    module: usize,
    platform: Option<String>,
    skip_reason: Option<&'static str>,
}

#[derive(Serialize)]
struct Excluded {
    file: String,
    function: String,
    module: usize,
    reason: &'static str,
}

#[derive(Serialize)]
struct Manifest {
    format: &'static str,
    ok: bool,
    host: &'static str,
    files: usize,
    total: usize,
    skipped: usize,
    runnable: usize,
    tests: Vec<Test>,
    excluded: Vec<Excluded>,
    diagnostics: Vec<Value>,
}

fn failure(message: String) -> Vec<Diagnostic> {
    vec![Diagnostic::error_plain(message)]
}

fn collect(
    root: &Path,
    filter: Option<&str>,
    group: Option<&str>,
    profile: Option<&str>,
) -> Result<(usize, Vec<Test>, Vec<Excluded>), Vec<Diagnostic>> {
    let paths = testing::selected_files(root, group).map_err(failure)?;
    let mut tests = Vec::new();
    let mut excluded = Vec::new();
    for path in &paths {
        let relative = if path == root {
            Path::new(path.file_name().unwrap_or_default())
        } else {
            path.strip_prefix(root).unwrap_or(path)
        };
        let file = relative.to_string_lossy().replace('\\', "/");
        let leaf = testing::group_name(root, path);
        let project = Project::discover(path).map_err(failure)?;
        validate_profile(&project, profile).map_err(failure)?;
        let build = build_project(&project, profile)?;
        let first = excluded.len();
        let mut cases = testing::discover_cases(&build.program, filter, |name, module, reason| {
            excluded.push(Excluded {
                file: file.clone(),
                function: name.to_owned(),
                module,
                reason,
            });
        })
        .map_err(|e| failure(format!("{file}: {e}")))?;
        cases.sort_by(|a, b| (&a.name, a.module).cmp(&(&b.name, b.module)));
        excluded[first..].sort_by(|a, b| (&a.function, a.module).cmp(&(&b.function, b.module)));
        tests.extend(cases.into_iter().map(|case| Test {
            file: file.clone(),
            group: leaf.clone(),
            function: case.name,
            module: case.module,
            platform: case.platform,
            skip_reason: case.skip_reason,
        }));
    }
    Ok((paths.len(), tests, excluded))
}

pub fn query(
    root: &Path,
    filter: Option<&str>,
    group: Option<&str>,
    profile: Option<&str>,
    compact: bool,
) {
    let (ok, files, tests, excluded, diagnostics) = match collect(root, filter, group, profile) {
        Ok((files, tests, excluded)) => (true, files, tests, excluded, vec![]),
        Err(errors) => {
            let diagnostics = errors
                .iter()
                .map(|d| serde_json::from_str(&d.json_line()).expect("valid diagnostic JSON"))
                .collect();
            (false, 0, vec![], vec![], diagnostics)
        }
    };
    let skipped = tests
        .iter()
        .filter(|case| case.skip_reason.is_some())
        .count();
    let doc = Manifest {
        format: "wang-tests/1",
        ok,
        host: std::env::consts::OS,
        files,
        total: tests.len(),
        skipped,
        runnable: tests.len() - skipped,
        tests,
        excluded,
        diagnostics,
    };
    let text = if compact {
        serde_json::to_string(&doc)
    } else {
        serde_json::to_string_pretty(&doc)
    };
    println!("{}", text.expect("test manifest is serializable"));
    if !ok {
        std::process::exit(1);
    }
}
