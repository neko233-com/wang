//! Multi-project workspaces described by `wang.project.toml`.
//!
//! A workspace file sits at the repository root and lists member package
//! globs. By default, discovery recursively collects nested packages under
//! those bases. With `[workspace] recursive = false`, the resolved directories
//! must directly contain their package manifests and are never descended into.
//! A single-segment glob still enumerates its immediate parent. Without a
//! workspace file the CLI uses ordinary single-package discovery.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::manifest::{Manifest, Project};

mod local_boundary;
pub mod local_plan;
use local_boundary::ordinary_metadata;
pub use local_boundary::LocalWorkspaceRoot;

/// File name that marks a workspace root.
pub const PROJECT_FILE: &str = "wang.project.toml";

#[derive(Default, Deserialize)]
struct WorkspaceFile {
    #[serde(default)]
    workspace: WorkspaceSection,
}

#[derive(Deserialize)]
struct WorkspaceSection {
    #[serde(default)]
    members: Vec<String>,
    #[serde(default = "recursive_default")]
    recursive: bool,
}

fn recursive_default() -> bool { true }

impl Default for WorkspaceSection {
    fn default() -> Self { Self { members: Vec::new(), recursive: recursive_default() } }
}

/// A discovered workspace: its root and every member package, ordered by path.
pub struct Workspace {
    pub root: PathBuf,
    pub members: Vec<Project>,
}

/// Search upwards from `start` for `wang.project.toml`.
///
/// Returns `Ok(None)` when no workspace file exists; callers must fall back to
/// single-package discovery. Returns `Err` when a workspace file exists but
/// cannot be parsed or its members cannot be resolved.
pub fn discover(start: &Path) -> Result<Option<Workspace>, String> {
    let start = if start.as_os_str().is_empty() {
        Path::new(".")
    } else {
        start
    };
    let mut current = std::fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
    if !current.is_dir() {
        if let Some(parent) = current.parent() {
            current = parent.to_path_buf();
        }
    }
    loop {
        let candidate = current.join(PROJECT_FILE);
        if candidate.exists() {
            return Ok(Some(load_file(&current, &candidate, None)?));
        }
        if !current.pop() {
            return Ok(None);
        }
    }
}

/// Discover only the explicitly selected workspace, under the editor's
/// pre-read local admission. Unlike ordinary discovery, do not search parents.
pub fn discover_local_workspace(root: &LocalWorkspaceRoot) -> Result<Workspace, String> {
    let file = root.admit_file(&root.path().join(PROJECT_FILE))?;
    load_file(root.path(), &file, Some(root))
}

const EDITOR_MAX_MEMBERS: usize = 16;
const EDITOR_MAX_DIRS: usize = 4096;
const EDITOR_MAX_DEPTH: usize = 64;

struct LocalScan<'a> {
    root: &'a LocalWorkspaceRoot,
    visited: BTreeSet<PathBuf>,
}

fn load_file(
    root: &Path, file: &Path, boundary: Option<&LocalWorkspaceRoot>,
) -> Result<Workspace, String> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| format!("cannot read {}: {}", file.display(), e))?;
    let parsed: WorkspaceFile =
        toml::from_str(&text).map_err(|e| format!("invalid {}: {}", file.display(), e))?;

    let exact = !parsed.workspace.recursive;
    // Exact mode accepts only ordinary selected paths in the workspace;
    // legacy discovery keeps its original path and recursion behavior.
    let exact_boundary = if exact && boundary.is_none() {
        Some(LocalWorkspaceRoot::open(root)?)
    } else {
        None
    };
    let selected_boundary = boundary.or(exact_boundary.as_ref());
    let selected_root = exact_boundary.as_ref().map(LocalWorkspaceRoot::path).unwrap_or(root);
    let mut bases: BTreeSet<PathBuf> = BTreeSet::new();
    for pattern in &parsed.workspace.members {
        resolve_pattern(selected_root, pattern, &mut bases, selected_boundary, exact)?;
    }

    let mut members: Vec<Project> = Vec::new();
    if exact {
        let selected = selected_boundary.expect("exact discovery has local admission");
        let mut exact_bases = BTreeSet::new();
        for base in bases {
            let base = selected.admit_dir(&base)?;
            let canonical = base.canonicalize()
                .map_err(|error| format!("cannot identify exact workspace member {}: {error}", base.display()))?;
            let canonical = selected.admit_dir(&canonical)?;
            if boundary.is_some()
                && canonical.strip_prefix(selected.path()).expect("admitted root")
                    .components().count() > EDITOR_MAX_DEPTH
            {
                return Err("workspace editor directory limit exceeded".into());
            }
            exact_bases.insert(canonical);
        }
        if boundary.is_some() && exact_bases.len() > EDITOR_MAX_MEMBERS {
            return Err("workspace editor member limit exceeded".into());
        }
        for base in exact_bases {
            members.push(load_exact_package(selected, &base)?);
        }
    } else {
        let mut scan = boundary.map(|root| LocalScan { root, visited: BTreeSet::new() });
        for base in bases {
            collect_projects(&base, &mut members, scan.as_mut())?;
        }
    }
    members.sort_by(|a, b| a.root.cmp(&b.root));
    members.dedup_by(|a, b| a.root == b.root);
    Ok(Workspace {
        root: root.to_path_buf(),
        members,
    })
}

fn load_exact_package(boundary: &LocalWorkspaceRoot, dir: &Path) -> Result<Project, String> {
    let root = boundary.admit_dir(dir)?;
    let manifest_path = boundary.admit_file(&root.join("wang.toml"))?;
    if !ordinary_metadata(&manifest_path)?.is_some_and(|entry| entry.is_file()) {
        return Err(format!("exact workspace member is missing its direct manifest: {}", manifest_path.display()));
    }
    // Manifest::load opens only this directory's file; it has no synthetic
    // or ancestor fallback even if the selected manifest disappears.
    let manifest = Manifest::load(&root)?;
    let entry = manifest.entry_path(&root);
    Ok(Project { root, entry, manifest, single_file: false })
}

/// Resolve one `members` entry into concrete base directories. Entries without
/// a glob are treated as an explicit relative directory; entries containing
/// `*` match one path segment against immediate children.
fn resolve_pattern(
    root: &Path, pattern: &str, out: &mut BTreeSet<PathBuf>, boundary: Option<&LocalWorkspaceRoot>,
    exact: bool,
) -> Result<(), String> {
    let admit = |path: PathBuf| match boundary {
        Some(boundary) => boundary.admit(&path),
        None => Ok(path),
    };
    let normalized = pattern.replace('\\', "/");
    if exact {
        let path = Path::new(&normalized);
        let relative = !normalized.is_empty()
            && !normalized.contains(':')
            && path.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
        let glob_parent = normalized.rsplit_once('/').map_or("", |(parent, _)| parent);
        if !relative || glob_parent.contains('*') {
            return Err(format!("invalid exact workspace member '{pattern}': expected a relative directory or one final-segment glob"));
        }
    }
    if !normalized.contains('*') {
        let dir = admit(root.join(&normalized))?;
        if !dir.exists() {
            return Err(format!(
                "workspace member `{}` does not exist: {}",
                pattern,
                dir.display()
            ));
        }
        out.insert(dir);
        return Ok(());
    }

    let (parent, glob) = match normalized.rfind('/') {
        Some(idx) => (
            root.join(&normalized[..idx]),
            normalized[idx + 1..].to_string(),
        ),
        None => (root.to_path_buf(), normalized.clone()),
    };
    let parent = admit(parent)?;
    if !parent.exists() {
        return Err(format!(
            "workspace glob parent `{}` does not exist: {}",
            pattern,
            parent.display()
        ));
    }
    let mut found = false;
    for entry in std::fs::read_dir(&parent)
        .map_err(|e| format!("cannot read {}: {}", parent.display(), e))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if glob_match(&glob, &name) {
            let matched = admit(entry.path())?;
            if matched.is_dir() {
                found = true;
                out.insert(matched);
            }
        }
    }
    if exact && !found {
        return Err(format!("exact workspace glob `{pattern}` matched no package directories"));
    }
    Ok(())
}

/// Wildcard match for a single path segment; `*` matches any run of
/// characters except a path separator.
fn glob_match(pattern: &str, name: &str) -> bool {
    let segments: Vec<&str> = pattern.split('*').collect();
    if segments.len() == 1 {
        return pattern == name;
    }
    let mut rest = name;
    if !rest.starts_with(segments[0]) {
        return false;
    }
    rest = &rest[segments[0].len()..];
    for seg in &segments[1..segments.len() - 1] {
        match rest.find(seg) {
            Some(idx) => rest = &rest[idx + seg.len()..],
            None => return false,
        }
    }
    rest.ends_with(segments[segments.len() - 1])
}

fn collect_projects(
    dir: &Path, out: &mut Vec<Project>, mut local: Option<&mut LocalScan<'_>>,
) -> Result<(), String> {
    let admitted;
    let dir = if let Some(scan) = local.as_deref_mut() {
        let local_dir = scan.root.admit_dir(dir)?;
        let canonical = local_dir.canonicalize().map_err(|_| "cannot identify a local workspace directory")?;
        admitted = scan.root.admit_dir(&canonical)?;
        let depth = admitted.strip_prefix(scan.root.path()).expect("admitted root").components().count();
        if !scan.visited.insert(admitted.clone()) {
            return Ok(());
        }
        if scan.visited.len() > EDITOR_MAX_DIRS || depth > EDITOR_MAX_DEPTH {
            return Err("workspace editor directory limit exceeded".into());
        }
        admitted.as_path()
    } else {
        dir
    };
    let manifest = dir.join("wang.toml");
    if let Some(scan) = local.as_deref() {
        scan.root.admit_file(&manifest)?;
    }
    if manifest.exists() {
        if local.is_some() && out.len() == EDITOR_MAX_MEMBERS {
            return Err("workspace editor member limit exceeded".into());
        }
        let project = Project::discover(dir)?;
        out.push(project);
        // Keep descending: nested packages may live below a member package.
    }
    let read_dir = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) if local.is_some() => return Err("cannot read a local workspace directory".into()),
        Err(_) => return Ok(()),
    };
    for entry in read_dir {
        let entry = entry.map_err(|e| e.to_string())?;
        let child = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if local.is_some() {
            if matches!(name.as_str(), "build" | "dist" | "target" | ".git" | ".deploy") {
                continue;
            }
            if !entry.file_type().map_err(|e| e.to_string())?.is_dir() {
                continue;
            }
            if ordinary_metadata(&child)?.is_some_and(|metadata| metadata.is_dir()) {
                collect_projects(&child, out, local.as_deref_mut())?;
            }
        } else {
            let Ok(metadata) = std::fs::metadata(&child) else { continue };
            if metadata.is_dir()
                && !matches!(name.as_str(), "build" | "dist" | "target" | ".git" | ".deploy")
            {
                collect_projects(&child, out, None)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod exact_tests;
