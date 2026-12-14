use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use wang_core::project::Workspace;

/// Preflight before any member's hooks. An empty map preserves the command's
/// usual single-output or already member-local behavior.
pub fn plan(
    workspace: &Workspace,
    out: Option<&Path>,
    target: &str,
    mode: &str,
) -> Result<BTreeMap<PathBuf, PathBuf>, String> {
    let library = target == "native" && mode.eq_ignore_ascii_case("lib");
    if workspace.members.len() < 2 || (out.is_none() && !library) {
        return Ok(BTreeMap::new());
    }
    let root = canonical_root(&workspace.root)?;
    if let Some(out) = out {
        check_directory(out)?;
    }
    let mut slots = BTreeSet::new();
    let mut outputs = BTreeMap::new();
    for member in &workspace.members {
        let member_root = canonical_root(&member.root)?;
        let relative = member_root.strip_prefix(&root).map_err(|_| {
            let suffix = if out.is_some() { " under --out" } else { "" };
            format!(
                "cannot place workspace member {}{suffix}: outside workspace root {}",
                member.root.display(),
                workspace.root.display()
            )
        })?;
        // Unlike native and wasm, an unspecified library output is relative
        // to the invoking process, not the member. Never share that fallback.
        let dir = match out {
            Some(out) => out.join(shared_slot(relative, &member.root)?),
            None => member_root.join("build"),
        };
        if !slots.insert(dir.clone()) {
            return Err(format!(
                "workspace output collision for member {} at {}",
                member.root.display(),
                dir.display()
            ));
        }
        check_directory(&dir)?;
        outputs.insert(member.root.clone(), dir);
    }
    Ok(outputs)
}

fn shared_slot(relative: &Path, member: &Path) -> Result<String, String> {
    if relative.as_os_str().is_empty() {
        return Ok("workspace-root".into());
    }
    let mut components = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(name) => components.push(name.to_str().ok_or_else(|| {
                format!(
                    "cannot place workspace member {} under --out: path is not Unicode",
                    member.display()
                )
            })?),
            _ => {
                return Err(format!(
                    "cannot place workspace member {} under --out: invalid relative path",
                    member.display()
                ));
            }
        }
    }
    Ok(format!(
        "member-{:x}",
        Sha256::digest(components.join("/").as_bytes())
    ))
}

fn canonical_root(path: &Path) -> Result<PathBuf, String> {
    std::fs::canonicalize(path)
        .map_err(|error| format!("cannot resolve workspace path {}: {error}", path.display()))
}

fn check_directory(path: &Path) -> Result<(), String> {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(format!(
                "cannot inspect workspace output {}: {error}",
                path.display()
            ))
        }
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return Err(format!(
                "workspace output {} is a reparse point",
                path.display()
            ));
        }
    }
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(format!(
            "workspace output {} is not a plain directory",
            path.display()
        ));
    }
    Ok(())
}
