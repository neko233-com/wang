//! Multi-project workspaces described by `wang.project.toml`.
//!
//! A workspace file sits at the repository root and lists member package
//! globs. Discovery recursively collects every nested directory that carries
//! a `wang.toml`. When no `wang.project.toml` is found, the CLI behaves as a
//! single-package project (see [`crate::manifest::Project::discover`]).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::manifest::Project;

/// File name that marks a workspace root.
pub const PROJECT_FILE: &str = "wang.project.toml";

#[derive(Default, Deserialize)]
struct WorkspaceFile {
    #[serde(default)]
    workspace: WorkspaceSection,
}

#[derive(Default, Deserialize)]
struct WorkspaceSection {
    #[serde(default)]
    members: Vec<String>,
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
            return Ok(Some(load_file(&current, &candidate)?));
        }
        if !current.pop() {
            return Ok(None);
        }
    }
}

fn load_file(root: &Path, file: &Path) -> Result<Workspace, String> {
    let text = std::fs::read_to_string(file)
        .map_err(|e| format!("cannot read {}: {}", file.display(), e))?;
    let parsed: WorkspaceFile =
        toml::from_str(&text).map_err(|e| format!("invalid {}: {}", file.display(), e))?;

    let mut bases: BTreeSet<PathBuf> = BTreeSet::new();
    for pattern in &parsed.workspace.members {
        resolve_pattern(root, pattern, &mut bases)?;
    }

    let mut members: Vec<Project> = Vec::new();
    for base in bases {
        collect_projects(&base, &mut members)?;
    }
    members.sort_by(|a, b| a.root.cmp(&b.root));
    members.dedup_by(|a, b| a.root == b.root);
    Ok(Workspace {
        root: root.to_path_buf(),
        members,
    })
}

/// Resolve one `members` entry into concrete base directories. Entries without
/// a glob are treated as an explicit relative directory; entries containing
/// `*` match one path segment against immediate children.
fn resolve_pattern(root: &Path, pattern: &str, out: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    let normalized = pattern.replace('\\', "/");
    if !normalized.contains('*') {
        let dir = root.join(&normalized);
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
    if !parent.exists() {
        return Err(format!(
            "workspace glob parent `{}` does not exist: {}",
            pattern,
            parent.display()
        ));
    }
    for entry in std::fs::read_dir(&parent)
        .map_err(|e| format!("cannot read {}: {}", parent.display(), e))?
    {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.path().is_dir() && glob_match(&glob, &name) {
            out.insert(entry.path());
        }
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

fn collect_projects(dir: &Path, out: &mut Vec<Project>) -> Result<(), String> {
    let manifest = dir.join("wang.toml");
    if manifest.exists() {
        let project = Project::discover(dir)?;
        out.push(project);
        // Keep descending: nested packages may live below a member package.
    }
    let read_dir = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(()),
    };
    for entry in read_dir {
        let entry = entry.map_err(|e| e.to_string())?;
        let child = entry.path();
        let Ok(metadata) = std::fs::metadata(&child) else {
            continue;
        };
        if !metadata.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if matches!(name.as_str(), "build" | "dist" | "target" | ".git" | ".deploy") {
            continue;
        }
        collect_projects(&child, out)?;
    }
    Ok(())
}
