//! Only explicit Git updates advance beyond the current pin.
use super::{git_head, is_commit_id, Dependency, LockPackage};
use std::path::Path;
use std::process::Command;

pub(super) fn remote_ref(name: &str, dep: &Dependency) -> Result<String, String> {
    let source = if let Some(tag) = &dep.tag {
        format!("refs/tags/{tag}")
    } else if let Some(branch) = &dep.branch {
        format!("refs/heads/{branch}")
    } else {
        return Ok("HEAD".to_owned());
    };
    // Check the full name (not --branch shorthand). In particular, reject
    // refspec patterns, destinations and revisions before resolving the cache.
    let valid = Command::new("git")
        .args(["check-ref-format", &source])
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !valid.status.success() {
        return Err(format!("invalid Git reference for dependency {name}"));
    }
    Ok(source)
}

pub(super) fn check_tag(
    name: &str,
    dep: &Dependency,
    pin: Option<&LockPackage>,
    commit: &str,
) -> Result<(), String> {
    // Lock v1 uses the same field for branches and tags. When the current
    // declaration is a tag, a pin with that name must still peel to it.
    if let Some(old) = pin.filter(|p| dep.tag.is_some() && p.tag == dep.tag) {
        if old.commit.as_deref() != Some(commit) {
            return Err(format!(
                "locked Git tag changed for dependency {name}; select a different tag explicitly"
            ));
        }
    }
    Ok(())
}

pub(super) fn refresh_to_tip(
    repo: &Path,
    name: &str,
    dep: &Dependency,
    pin: Option<&LockPackage>,
    source: &str,
    owner: Option<&str>,
) -> Result<String, String> {
    let run = |args: &[&str], step: &str| -> Result<Vec<u8>, String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .map_err(|e| format!("cannot run git: {e}"))?;
        if !output.status.success() {
            // Remote diagnostics may include a credential-bearing URL.
            return Err(format!("cannot {step} for dependency {name}"));
        }
        Ok(output.stdout)
    };

    // A single explicit source, no opportunistic tags or tracking refspecs,
    // and replace (never append to) FETCH_HEAD. Do not read it on failure.
    run(
        &[
            "fetch",
            "--no-tags",
            "--refmap=",
            "--write-fetch-head",
            "origin",
            source,
        ],
        "fetch the requested Git reference",
    )?;
    let raw = run(
        &["rev-parse", "--verify", "FETCH_HEAD^{commit}"],
        "resolve the fetched Git commit",
    )?;
    let commit = std::str::from_utf8(&raw)
        .ok()
        .map(str::trim)
        .filter(|oid| is_commit_id(oid))
        .ok_or_else(|| format!("invalid fetched Git commit for dependency {name}"))?;

    check_tag(name, dep, pin, commit)?;
    if owner.is_some_and(|required| required != commit) {
        return Err(format!(
            "fetched Git commit disagrees with declaring package lock for dependency {name}"
        ));
    }
    run(&["checkout", "--detach", commit], "check out the fetched Git commit")?;
    if git_head(repo)? != commit {
        return Err(format!("Git HEAD disagrees with the fetched commit for dependency {name}"));
    }
    Ok(commit.to_owned())
}
