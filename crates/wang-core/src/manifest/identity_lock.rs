//! Read-only Git provenance for durable queries and pinned source inputs.
//! Ordinary acquisition still belongs to the package resolver.

use super::{graph, is_commit_id, package_cache_dir, resolve_dependency, Dependency, LockFile};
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
    git_read(root, args, false)
}

fn git_read(root: &Path, args: &[&str], installed_archive: bool) -> Result<Vec<u8>, String> {
    let mut git = Command::new("git");
    if installed_archive {
        // This path never uses a remote, even for an incomplete local object store.
        git.arg("--literal-pathspecs").env("GIT_ALLOW_PROTOCOL", "")
            .env("GIT_NO_REPLACE_OBJECTS", "1");
    }
    let output = git.args([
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
    declaring: Option<&LockFile>,
    application: Option<&LockFile>,
) -> Result<(PathBuf, Option<LockedGit>), String> {
    resolve_with_mode(parent, name, dependency, declaring, application, false)
}

pub(crate) fn resolve_installed(
    parent: &Path,
    name: &str,
    dependency: &Dependency,
    declaring: Option<&LockFile>,
    application: Option<&LockFile>,
) -> Result<(PathBuf, Option<LockedGit>), String> {
    resolve_with_mode(parent, name, dependency, declaring, application, true)
}

fn resolve_with_mode(
    parent: &Path,
    name: &str,
    dependency: &Dependency,
    declaring: Option<&LockFile>,
    application: Option<&LockFile>,
    installed_archive: bool,
) -> Result<(PathBuf, Option<LockedGit>), String> {
    if dependency.path.is_some() {
        return resolve_dependency(parent, dependency).map(|root| (root, None));
    }
    let read_git = |root: &Path, args: &[&str]| git_read(root, args, installed_archive);
    let declared = dependency
        .git
        .as_deref()
        .ok_or("dependency needs either git or path")?;
    let origin_id =
        origin(declared).ok_or("stable identity requires a credential-free HTTPS Git origin")?;
    let lock = declaring
        .ok_or_else(|| format!("dependency {name} requires an existing wang.lock pin"))?;
    let pin = lock.git_entry(name, declared)?
        .ok_or_else(|| format!("dependency {name} is not pinned by this wang.lock"))?;
    let reference = dependency.tag.as_deref().or(dependency.branch.as_deref());
    if pin.tag.as_deref() != reference {
        return Err(format!(
            "wang.lock reference does not match dependency {name}"
        ));
    }
    let commit = pin
        .commit
        .as_ref()
        .filter(|hex| is_commit_id(hex))
        .ok_or_else(|| format!("dependency {name} requires a full lowercase Git commit pin"))?;

    // Compare the raw declaration, not the normalized origin used in IDs.
    // No optional row can replace the mandatory declaring lock above.
    if graph::select(application, name, declared)?
        .is_some_and(|row| row.commit.as_ref() != Some(commit))
    {
        return Err(graph::conflict(name));
    }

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
    let actual_url = read_git(&cache, &["config", "--local", "--get", "remote.origin.url"])?;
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
    let head = read_git(&cache, &["rev-parse", "--verify", "HEAD^{commit}"])?;
    if std::str::from_utf8(&head).map(str::trim).ok() != Some(commit.as_str()) {
        return Err(format!(
            "installed Git HEAD is not the locked commit for dependency {name}"
        ));
    }
    if !read_git(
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
    if !installed_archive {
        verify_file(
            &cache,
            &identity,
            "wang.toml",
            &std::fs::read(cache.join("wang.toml"))
                .map_err(|_| "cannot read the locked dependency manifest".to_string())?,
        )?;
    }
    // Installed archive comparison verifies the actual consumed manifest (and
    // any declaring lock) before using it, rather than an earlier disk read.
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

fn installed_relative(root: &Path, file: &Path) -> Result<String, String> {
    let relative = file.strip_prefix(root)
        .map_err(|_| "installed input is outside its checked package root")?;
    if relative.as_os_str().is_empty()
        || !relative.components().all(|part| matches!(part, std::path::Component::Normal(_)))
    {
        return Err("installed input is not a normal in-package path".into());
    }
    let relative = relative.to_str().ok_or("installed input path is not UTF-8")?;
    if relative.chars().any(char::is_control) {
        return Err("installed input path contains a control character".into());
    }
    Ok(relative.replace('\\', "/"))
}

/// Check the ordinary worktree file before opening it. An optional absent
/// lock is also checked against the pinned tree by verify_installed_input.
pub(crate) fn installed_input_present(root: &Path, file: &Path) -> Result<bool, String> {
    let relative = installed_relative(root, file)?;
    match std::fs::symlink_metadata(file) {
        Ok(meta) if meta.is_file() && file.canonicalize().ok().as_deref() == Some(file) => Ok(true),
        Ok(_) => Err(format!("installed input {relative} is not a regular in-package file")),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("cannot inspect installed input {relative}: {error}")),
    }
}

/// Authenticate the bytes actually consumed, including an absent optional
/// lock. Only exact regular-file entries are accepted, not symlinks or trees.
pub(crate) fn verify_installed_input(
    root: &Path,
    pin: &LockedGit,
    file: &Path,
    consumed: Option<&[u8]>,
) -> Result<(), String> {
    let relative = installed_relative(root, file)?;
    let blob = pinned_regular_blob(root, &pin.commit, &relative)?;
    if blob.as_deref() != consumed {
        return Err(format!("installed input {relative} does not match its locked Git entry"));
    }
    Ok(())
}

fn pinned_regular_blob(root: &Path, commit: &str, relative: &str) -> Result<Option<Vec<u8>>, String> {
    let entry = git_read(root, &["ls-tree", "--full-tree", "-z", commit, "--", relative], true)?;
    if entry.is_empty() {
        return Ok(None);
    }
    let invalid = || format!("installed input {relative} does not match its locked Git entry");
    let suffix = format!("\t{relative}\0");
    let head = std::str::from_utf8(&entry).ok().and_then(|entry| entry.strip_suffix(&suffix))
        .ok_or_else(&invalid)?;
    let oid = head.strip_prefix("100644 blob ").or_else(|| head.strip_prefix("100755 blob "))
        .filter(|oid| is_commit_id(oid)).ok_or_else(&invalid)?;
    git_read(root, &["cat-file", "blob", oid], true).map(Some)
}

/// Read one admitted cache input once and feed its canonical Git text to
/// the compiler. Keep the observed disk digest separately for polls.
pub(crate) fn read_pinned_checkout_text(
    root: &Path,
    commit: &str,
    file: &Path,
) -> Result<Option<(String, [u8; 32])>, String> {
    use sha2::{Digest, Sha256};

    let relative = installed_relative(root, file)?;
    let expected = pinned_regular_blob(root, commit, &relative)?;
    let present = installed_input_present(root, file)?;
    let mismatch = || format!("pinned dependency input `{relative}` does not match its locked Git blob");
    let Some(expected) = expected else {
        return if present { Err(mismatch()) } else { Ok(None) };
    };
    if !present {
        return Err(mismatch());
    }
    let observed = std::fs::read(file)
        .map_err(|err| format!("cannot read pinned dependency input `{relative}`: {err}"))?;
    if expected != observed && !windows_checkout_rendering(&expected, &observed) {
        return Err(mismatch());
    }
    let digest = Sha256::digest(&observed).into();
    let text = String::from_utf8(expected)
        .map_err(|_| format!("pinned dependency input `{relative}` is not valid UTF-8"))?;
    Ok(Some((text, digest)))
}

fn windows_checkout_rendering(blob: &[u8], worktree: &[u8]) -> bool {
    if !cfg!(windows) || blob.contains(&b'\r') {
        return false;
    }
    let mut observed = worktree.iter().copied();
    for byte in blob.iter().copied() {
        if byte == b'\n' && observed.next() != Some(b'\r') {
            return false;
        }
        if observed.next() != Some(byte) {
            return false;
        }
    }
    observed.next().is_none()
}
