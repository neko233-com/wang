//! Read-only test discovery for IDEs and Wang tools. No lifecycle, VM, or AOT.
use super::{build_project, validate_profile, Project};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use wang_core::driver::{Build, SourceWatchSession};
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
    collect_checked(root, &paths, filter, profile, build_project)
}

fn collect_checked(
    root: &Path,
    paths: &[PathBuf],
    filter: Option<&str>,
    profile: Option<&str>,
    mut load: impl FnMut(&Project, Option<&str>) -> Result<Build, Vec<Diagnostic>>,
) -> Result<(usize, Vec<Test>, Vec<Excluded>), Vec<Diagnostic>> {
    let mut tests = Vec::new();
    let mut excluded = Vec::new();
    for path in paths {
        let relative = if path == root {
            Path::new(path.file_name().unwrap_or_default())
        } else {
            path.strip_prefix(root).unwrap_or(path)
        };
        let file = relative.to_string_lossy().replace('\\', "/");
        let leaf = testing::group_name(root, path);
        let project = Project::discover(path).map_err(failure)?;
        validate_profile(&project, profile).map_err(failure)?;
        let build = load(&project, profile)?;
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

#[derive(Serialize)]
struct WorkspaceMember {
    path: String,
    package: String,
    files: usize,
    total: usize,
    skipped: usize,
    runnable: usize,
    tests: Vec<Test>,
    excluded: Vec<Excluded>,
}

#[derive(Serialize)]
struct WorkspaceManifest {
    format: &'static str,
    ok: bool,
    host: &'static str,
    members: Vec<WorkspaceMember>,
    diagnostics: Vec<Value>,
}

fn workspace_catalog(
    path: &Path,
    filter: Option<&str>,
    group: Option<&str>,
    profile: Option<&str>,
) -> Result<Vec<WorkspaceMember>, Vec<Diagnostic>> {
    let workspace = wang_core::project::discover(path)
        .map_err(failure)?
        .ok_or_else(|| failure("workspace test discovery requires a wang.project.toml".into()))?;
    let roots: BTreeSet<_> = workspace.members.iter().map(|member| member.root.clone()).collect();
    let mut paths = Vec::with_capacity(workspace.members.len());
    for member in &workspace.members {
        let relative = member.root.strip_prefix(&workspace.root).map_err(|_| {
            failure("workspace test discovery requires member roots below the workspace".into())
        })?;
        let relative = relative.to_str().ok_or_else(|| {
            failure("workspace member path is not valid UTF-8".into())
        })?;
        let label = if relative.is_empty() { ".".into() } else { relative.replace('\\', "/") };
        paths.push((member, label));
    }

    let mut catalog = Vec::with_capacity(paths.len());
    for (member, label) in paths {
        // The selector is identical to workspace execution, but checking here
        // uses the local-only loader and never reaches a lifecycle or a VM.
        let checked = || {
            let selected = testing::selected_member_files(&member.root, group, &roots).map_err(failure)?;
            let mut front = SourceWatchSession::local_only();
            collect_checked(&member.root, &selected, filter, profile, |project, selected_profile| {
                front.build_project(project, selected_profile)
            })
        };
        let (files, tests, excluded) = checked().map_err(|mut diagnostics| {
            let note = format!("workspace member {} ({label})", member.name());
            for diagnostic in &mut diagnostics {
                diagnostic.notes.push(note.clone());
            }
            diagnostics
        })?;
        let skipped = tests.iter().filter(|case| case.skip_reason.is_some()).count();
        catalog.push(WorkspaceMember {
            path: label,
            package: member.name().to_owned(),
            files,
            total: tests.len(),
            runnable: tests.len() - skipped,
            skipped,
            tests,
            excluded,
        });
    }
    Ok(catalog)
}

pub fn query_workspace(
    path: &Path,
    filter: Option<&str>,
    group: Option<&str>,
    profile: Option<&str>,
    compact: bool,
) {
    let (ok, members, diagnostics) = match workspace_catalog(path, filter, group, profile) {
        Ok(members) => (true, members, vec![]),
        Err(errors) => (false, vec![], errors.iter().map(|d| {
            serde_json::from_str(&d.json_line()).expect("valid diagnostic JSON")
        }).collect()),
    };
    let doc = WorkspaceManifest {
        format: "wang-workspace-tests/1",
        ok,
        host: std::env::consts::OS,
        members,
        diagnostics,
    };
    let text = if compact {
        serde_json::to_string(&doc)
    } else {
        serde_json::to_string_pretty(&doc)
    };
    println!("{}", text.expect("workspace test manifest is serializable"));
    if !ok {
        std::process::exit(1);
    }
}
