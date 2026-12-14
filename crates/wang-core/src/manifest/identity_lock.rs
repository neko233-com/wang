//! Strict read-only Git provenance for durable queries; regular resolution
//! retains its historical cache/lock behavior.

use super::{load_lock, package_cache_dir, resolve_dependency, Dependency};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LockedGit {
    pub(crate) origin: String,
    pub(crate) commit: String,
}

fn origin(url: &str) -> Option<String> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        || host.starts_with('.')
        || host.ends_with('.')
    {
        return None;
    }
    let path = path.strip_suffix(".git").unwrap_or(path);
    if !path.split('/').all(|part| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    }) {
        return None;
    }
    Some(format!("https://{host}/{path}"))
}

fn git(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let output = Command::new("git")
        .args([
            "--no-optional-locks",
            "-c",
            "core.fsmonitor=false",
            "-c",
            "core.untrackedCache=false",
        ])
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .output()
        .map_err(|_| "cannot run Git for checked identity".to_string())?;
    if !output.status.success() {
        return Err(format!(
            "cannot read Git {} in the installed identity cache",
            args[0]
        ));
    }
    Ok(output.stdout)
}

pub(crate) fn resolve(
    parent: &Path,
    name: &str,
    dependency: &Dependency,
) -> Result<(PathBuf, Option<LockedGit>), String> {
    if dependency.path.is_some() {
        return resolve_dependency(parent, dependency).map(|root| (root, None));
    }
    let declared = dependency
        .git
        .as_deref()
        .ok_or("dependency needs either git or path")?;
    let origin_id =
        origin(declared).ok_or("stable identity requires a credential-free HTTPS Git origin")?;
    let lock = load_lock(parent)?
        .ok_or_else(|| format!("dependency {name} requires an existing wang.lock pin"))?;
    let mut matching = lock
        .packages
        .iter()
        .filter(|p| p.name == name && p.git.as_deref() == Some(declared));
    let pin = matching
        .next()
        .ok_or_else(|| format!("dependency {name} is not pinned by this wang.lock"))?;
    if matching.next().is_some() {
        return Err(format!("ambiguous wang.lock entries for dependency {name}"));
    }
    let reference = dependency.tag.as_deref().or(dependency.branch.as_deref());
    if pin.tag.as_deref() != reference {
        return Err(format!(
            "wang.lock reference does not match dependency {name}"
        ));
    }
    let commit = pin
        .commit
        .as_ref()
        .filter(|hex| {
            matches!(hex.len(), 40 | 64)
                && hex
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or_else(|| format!("dependency {name} requires a full lowercase Git commit pin"))?;

    // Do not clone, fetch, update refs, replace the worktree, or fall back to
    // the declared tag. The normal package resolver is not a query primitive.
    let cache = package_cache_dir(declared, reference)
        .canonicalize()
        .map_err(|_| format!("locked dependency {name} is not installed in the package cache"))?;
    let cache_root = super::wang_home()
        .join("pkg")
        .canonicalize()
        .map_err(|_| "cannot locate installed package cache".to_string())?;
    if !cache.starts_with(&cache_root) || !cache.join(".git").exists() {
        return Err(format!(
            "locked dependency {name} is not an installed Git worktree"
        ));
    }
    let actual_url = git(&cache, &["config", "--local", "--get", "remote.origin.url"])?;
    if std::str::from_utf8(&actual_url)
        .ok()
        .and_then(|s| origin(s.trim()))
        .as_deref()
        != Some(&origin_id)
    {
        return Err(format!(
            "installed Git origin disagrees with the locked dependency {name}"
        ));
    }
    let head = git(&cache, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    if std::str::from_utf8(&head).map(str::trim).ok() != Some(commit.as_str()) {
        return Err(format!(
            "installed Git HEAD is not the locked commit for dependency {name}"
        ));
    }
    if !git(
        &cache,
        &[
            "status",
            "--porcelain=v1",
            "--untracked-files=all",
            "--ignore-submodules=none",
        ],
    )?
    .is_empty()
    {
        return Err(format!("installed worktree for dependency {name} is dirty"));
    }

    let identity = LockedGit {
        origin: origin_id,
        commit: commit.clone(),
    };
    verify_file(
        &cache,
        &identity,
        "wang.toml",
        &std::fs::read(cache.join("wang.toml"))
            .map_err(|_| "cannot read the locked dependency manifest".to_string())?,
    )?;
    Ok((cache, Some(identity)))
}

/// A clean index does not establish provenance for an ignored imported file.
/// Bind checked source bytes to a blob in the exact locked tree.
pub(crate) fn verify_file(
    root: &Path,
    pin: &LockedGit,
    module: &str,
    source: &[u8],
) -> Result<(), String> {
    let spec = format!("{}:{module}", pin.commit);
    if git(root, &["cat-file", "blob", &spec])? != source {
        return Err(format!(
            "checked {module} bytes do not match the locked Git blob"
        ));
    }
    Ok(())
}
