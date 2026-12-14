use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};
use wang_core::project::Workspace;

/// Preflight every explicit workspace output before any lifecycle hook or
/// build can write. Only already-discovered member roots participate.
pub fn plan(workspace: &Workspace, out: &Path) -> Result<BTreeMap<PathBuf, PathBuf>, String> {
    let root = canonical_root(&workspace.root)?;
    check_directory(out)?;
    let mut slots = BTreeSet::new();
    let mut outputs = BTreeMap::new();
    for member in &workspace.members {
        let member_root = canonical_root(&member.root)?;
        let relative = member_root.strip_prefix(&root).map_err(|_| {
            format!(
                "cannot place workspace member {} under --out: outside workspace root {}",
                member.root.display(),
                workspace.root.display()
            )
        })?;
        let slot = if relative.as_os_str().is_empty() {
            "workspace-root".into()
        } else {
            let mut components = Vec::new();
            for component in relative.components() {
                match component {
                    Component::Normal(name) => components.push(name.to_str().ok_or_else(|| {
                        format!(
                            "cannot place workspace member {} under --out: path is not Unicode",
                            member.root.display()
                        )
                    })?),
                    _ => {
                        return Err(format!(
                            "cannot place workspace member {} under --out: invalid relative path",
                            member.root.display()
                        ));
                    }
                }
            }
            format!(
                "member-{:x}",
                Sha256::digest(components.join("/").as_bytes())
            )
        };
        if !slots.insert(slot.clone()) {
            return Err(format!(
                "workspace output collision for member {} at {}",
                member.root.display(),
                out.join(slot).display()
            ));
        }
        let dir = out.join(slot);
        check_directory(&dir)?;
        outputs.insert(member.root.clone(), dir);
    }
    Ok(outputs)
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
