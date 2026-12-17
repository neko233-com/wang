//! Only explicit Git updates advance beyond the current pin.
use super::{identity_lock::{git_read, offline_git_command}, git_head, is_commit_id, Dependency, LockPackage, LockSelector};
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
    // Ambiguous legacy pins retain the conservative immutable-tag guard.
    if let Some(old) = pin.filter(|p| dep.tag.is_some() && p.tag == dep.tag
        && p.selector != Some(LockSelector::Branch))
    {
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
    if dep.tag.is_some() || dep.branch.is_some() {
        // Retain provenance for a later offline lock of this detached tip.
        run(&["config", "--local", "wang.selector-tip", commit], "record the selected Git tip")?;
    }
    Ok(commit.to_owned())
}

fn check_named_origin(repo: &Path, name: &str, origin: &str) -> Result<(), String> {
    let url = git_read(repo, &["config", "--local", "--no-includes", "--get-all", "remote.origin.url"])?;
    if std::str::from_utf8(&url).ok().and_then(|out| {
        let mut lines = out.lines();
        let first = lines.next()?;
        lines.next().is_none().then_some(first)
    }) != Some(origin) {
        return Err(format!("typed Git cache origin does not match dependency {name}"));
    }
    Ok(())
}

fn detached_head(repo: &Path) -> Option<String> {
    let status = offline_git_command(repo, &["symbolic-ref", "--quiet", "HEAD"]).output().ok()?;
    if status.status.code() != Some(1) { return None; }
    let raw = git_read(repo, &["rev-parse", "--verify", "HEAD^{commit}"]).ok()?;
    let head = std::str::from_utf8(&raw).ok()?.trim();
    is_commit_id(head).then(|| head.to_owned())
}

pub(super) fn admitted_named_tip(repo: &Path, name: &str, origin: &str) -> Result<String, String> {
    check_named_origin(repo, name, origin)?;
    let invalid = || format!(
        "no admitted Git tip for dependency {name}; run wang get --update in the lock-owning package"
    );
    let stamp = git_read(repo, &["config", "--local", "--no-includes", "--get-all", "wang.selector-tip"])
        .map_err(|_| invalid())?;
    let stamp = std::str::from_utf8(&stamp).map_err(|_| invalid())?.trim();
    if !is_commit_id(stamp) || detached_head(repo).as_deref() != Some(stamp) {
        return Err(invalid());
    }
    Ok(stamp.to_owned())
}

pub(super) fn ensure_named_pin(repo: &Path, name: &str, origin: &str, pin: &str) -> Result<(), String> {
    check_named_origin(repo, name, origin)?;
    if detached_head(repo).as_deref() == Some(pin) { return Ok(()); }
    let invalid = || format!(
        "cannot restore pinned commit offline for dependency {name}; provision its exact object in the typed cache"
    );
    let object = format!("{pin}^{{commit}}");
    let bytes = git_read(repo, &["rev-parse", "--verify", &object]).map_err(|_| invalid())?;
    if std::str::from_utf8(&bytes).map(str::trim).ok() != Some(pin)
        || git_read(repo, &["cat-file", "-e", &object]).is_err()
        || git_read(repo, &["checkout", "--no-recurse-submodules", "--detach", pin]).is_err()
        || detached_head(repo).as_deref() != Some(pin)
    {
        return Err(invalid());
    }
    Ok(())
}
