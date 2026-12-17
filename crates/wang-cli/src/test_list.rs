//! Read-only test discovery for IDEs and Wang tools. No lifecycle, VM, or AOT.
use super::{build_project, validate_profile, Project};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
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
    let paths = testing::selected_files(root, None).map_err(failure)?;
    let selected = select_paths(root, paths, group)?;
    collect_checked(selected, filter, profile, build_project)
}

// A catalog name must identify exactly one path. Serialize separators only
// between actual components, never by rewriting a filename's contents.
fn portable_label(relative: &Path) -> Result<String, Vec<Diagnostic>> {
    let invalid = || failure("test catalog requires unambiguous UTF-8 relative paths".into());
    let mut pieces = Vec::new();
    for part in relative.components() {
        let Component::Normal(name) = part else {
            return Err(invalid());
        };
        let name = name.to_str().ok_or_else(invalid)?;
        if name.contains([':', '\\']) || name.chars().any(char::is_control) {
            return Err(invalid());
        }
        pieces.push(name);
    }
    Ok(pieces.join("/"))
}

struct SelectedPath {
    path: PathBuf,
    file: String,
    group: String,
}

fn select_paths(
    root: &Path,
    paths: Vec<PathBuf>,
    group: Option<&str>,
) -> Result<Vec<SelectedPath>, Vec<Diagnostic>> {
    let mut selected = Vec::with_capacity(paths.len());
    for path in paths {
        let relative = if path == root {
            Path::new(path.file_name().unwrap_or_default())
        } else {
            path.strip_prefix(root).map_err(|_| {
                failure("test catalog requires paths below the selected root".into())
            })?
        };
        let file = portable_label(relative)?;
        if file.is_empty() {
            return Err(failure("test catalog requires a source file name".into()));
        }
        let group = file.strip_suffix(".test.wang").unwrap_or(&file).to_owned();
        selected.push(SelectedPath { path, file, group });
    }
    if let Some(group) = group {
        // Retain the CLI spelling of either slash in a query; identities are
        // built only from verified components, never from rewritten names.
        let group = group.replace('\\', "/");
        let group = group.trim_end_matches('/');
        let prefix = format!("{group}/");
        selected.retain(|entry| entry.group == group || entry.group.starts_with(&prefix));
        if selected.is_empty() {
            return Err(failure(format!("unknown test group: {group}")));
        }
    }
    Ok(selected)
}

fn collect_checked(
    selected: Vec<SelectedPath>,
    filter: Option<&str>,
    profile: Option<&str>,
    mut load: impl FnMut(&Project, Option<&str>) -> Result<Build, Vec<Diagnostic>>,
) -> Result<(usize, Vec<Test>, Vec<Excluded>), Vec<Diagnostic>> {
    let mut tests = Vec::new();
    let mut excluded = Vec::new();
    let count = selected.len();
    for SelectedPath { path, file, group } in selected {
        let project = Project::discover(&path).map_err(failure)?;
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
            group: group.clone(),
            function: case.name,
            module: case.module,
            platform: case.platform,
            skip_reason: case.skip_reason,
        }));
    }
    Ok((count, tests, excluded))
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
        let relative = portable_label(relative)?;
        let label = if relative.is_empty() { ".".into() } else { relative };
        // Preserve workspace member boundaries, but preflight all catalog
        // labels before loading any project for checking.
        let selected = testing::selected_member_files(&member.root, None, &roots)
            .map_err(failure)
            .and_then(|files| select_paths(&member.root, files, group))
            .map_err(|errors| member_diagnostics(member, &label, errors))?;
        paths.push((member, label, selected));
    }

    let mut catalog = Vec::with_capacity(paths.len());
    for (member, label, selected) in paths {
        let mut front = SourceWatchSession::local_only();
        let (files, tests, excluded) = collect_checked(selected, filter, profile, |project, selected_profile| {
            front.build_project(project, selected_profile)
        }).map_err(|errors| member_diagnostics(member, &label, errors))?;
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

fn member_diagnostics(member: &Project, label: &str, mut diagnostics: Vec<Diagnostic>) -> Vec<Diagnostic> {
    let note = format!("workspace member {} ({label})", member.name());
    for diagnostic in &mut diagnostics {
        diagnostic.notes.push(note.clone());
    }
    diagnostics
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
