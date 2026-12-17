//! One dependency selection per load/get. The application's lock and an
//! independently maintained declaring package lock are distinct inputs.
use super::{
    ambiguous_git_pin, ensure_commit, git_head, load_lock, ref_tip, resolve_dependency, update,
    Dependency, LockFile, LockPackage, LockSelector, Manifest, Project, LOCK_VERSION,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Load,
    Get,
    Update,
}

struct Checkout {
    origin: String,
    reference: Option<String>,
    is_tag: bool,
    // Unpinned source loading does not require a Git query. If a later
    // parent demands a pin, compare to this checkout, never replace it.
    commit: Option<String>,
}

#[derive(Default)]
pub(crate) struct Selections {
    by_location: HashMap<PathBuf, Checkout>,
    by_key: HashMap<(String, String), PathBuf>,
}

pub(super) fn conflict(name: &str) -> String {
    format!("conflicting wang.lock pins for dependency {name}; align the application and declaring package locks")
}

pub(super) fn select<'a>(
    lock: Option<&'a LockFile>,
    name: &str,
    origin: &str,
) -> Result<Option<&'a LockPackage>, String> {
    let Some(lock) = lock else {
        return Ok(None);
    };
    let row = lock.git_entry(name, origin)?;
    if row.is_some_and(|p| !p.commit.as_deref().is_some_and(super::is_commit_id)) {
        return Err(format!("invalid wang.lock commit for dependency {name}"));
    }
    Ok(row)
}

fn declared_selector(name: &str, dep: &Dependency) -> Result<LockSelector, String> {
    if dep.tag.as_deref().or(dep.branch.as_deref())
        .is_some_and(|reference| !super::valid_lock_ref_name(reference)) {
        return Err(format!("invalid Git reference for dependency {name}"));
    }
    Ok(match (&dep.tag, &dep.branch) {
        (Some(_), _) => LockSelector::Tag,
        (None, Some(_)) => LockSelector::Branch,
        (None, None) => LockSelector::Head,
    })
}

/// Legacy default HEAD is unambiguous; a named v1 pin cannot prove its kind.
pub(super) fn check_reference(
    name: &str, selected: Option<&LockPackage>, dependency: &Dependency,
) -> Result<(), String> {
    let reference = dependency.tag.as_deref().or(dependency.branch.as_deref());
    let kind = declared_selector(name, dependency)?;
    if selected.is_some_and(|pin| pin.tag.as_deref() != reference
        || pin.selector.is_some_and(|selector| selector != kind)) {
        return Err(format!(
            "wang.lock reference does not match dependency {name}; align its declaring lock or explicitly update the application lock"
        ));
    }
    if selected.is_some_and(|pin| pin.selector.is_none() && pin.tag.is_some()) {
        return Err(format!(
            "legacy named Git pin for dependency {name} has no selector kind; run wang get --update in the lock-owning package"
        ));
    }
    Ok(())
}

impl Selections {
    /// The loader supplies the same validated snapshots it uses for watch
    /// baselines. An edge from the application has no separate parent lock.
    pub(crate) fn load(
        &mut self,
        root: &Path,
        name: &str,
        dep: &Dependency,
        app: Option<&LockFile>,
        parent: Option<&LockFile>,
    ) -> Result<(PathBuf, Option<(PathBuf, String)>), String> {
        self.edge(root, name, dep, app, parent, Mode::Load)
            .map(|(path, _, pin)| (path, pin))
    }

    fn edge(
        &mut self,
        root: &Path,
        name: &str,
        dep: &Dependency,
        app: Option<&LockFile>,
        parent: Option<&LockFile>,
        mode: Mode,
    ) -> Result<(PathBuf, Option<LockPackage>, Option<(PathBuf, String)>), String> {
        let Some(origin) = dep.git.as_deref().filter(|_| dep.path.is_none()) else {
            return resolve_dependency(root, dep).map(|p| (p, None, None));
        };
        // Select both exact keys before any access to this dependency cache.
        let project = select(app, name, origin)?;
        let declaring = select(parent, name, origin)?;
        check_reference(name, declaring, dep)?;
        if mode != Mode::Update {
            check_reference(name, project, dep)?;
        }
        let owner = declaring.and_then(|p| p.commit.as_deref());
        let old = project.and_then(|p| p.commit.as_deref());
        if mode != Mode::Update && owner.is_some() && old.is_some() && owner != old {
            return Err(conflict(name));
        }
        let required = if mode == Mode::Update {
            owner
        } else {
            old.or(owner)
        };
        let selector = declared_selector(name, dep)?;
        let named = selector != LockSelector::Head;
        let cache = super::package_cache_dir_under(&super::wang_home(), origin,
            dep.tag.as_deref(), dep.branch.as_deref());

        let source = (mode == Mode::Update)
            .then(|| update::remote_ref(name, dep))
            .transpose()?;
        let path = if named && mode != Mode::Update {
            // No acquiring resolver here: a vanished or unsafe slot is an
            // offline refusal, not a reason to clone or use an ancestor Git dir.
            update::installed_named_slot(&cache, name)?
        } else {
            let acquired = resolve_dependency(root, dep)?;
            if named { update::installed_named_slot(&acquired, name)? } else { acquired }
        };
        let location = path.canonicalize().map_err(|e| {
            format!("cannot identify Git checkout for dependency {name}: {e}")
        })?;
        let key = (name.to_owned(), origin.to_owned());
        if self.by_key.get(&key).is_some_and(|prior| prior != &location) {
            return Err(ambiguous_git_pin(name));
        }
        let reference = dep.tag.as_ref().or(dep.branch.as_ref());
        let commit = if let Some(first) = self.by_location.get_mut(&location) {
            if first.origin != origin
                || first.reference.as_ref() != reference
                || first.is_tag != dep.tag.is_some()
            {
                return Err(conflict(name));
            }
            if required.is_some() && first.commit.is_none() {
                first.commit = Some(git_head(&path)?);
            }
            if required.is_some() && required != first.commit.as_deref() {
                return Err(conflict(name));
            }
            if mode == Mode::Update {
                // A second alias may itself have an immutable tag constraint.
                let tip = first.commit.as_deref().ok_or("missing verified Git update")?;
                update::check_tag(name, dep, project, tip)?;
            }
            first.commit.clone()
        } else {
            let commit = if let Some(source) = source {
                let tip = update::refresh_to_tip(&path, name, dep, project, &source, owner)?;
                Some(tip)
            } else if let Some(pin) = required {
                if named {
                    update::ensure_named_pin(&path, name, origin, pin)?;
                } else {
                    ensure_commit(&path, pin)?;
                }
                if let Some(reference) = reference {
                    if ref_tip(&path, reference).is_some_and(|tip| tip != pin) {
                        eprintln!(
                            "[wang] lock: `{name}` reference `{reference}` moved; keeping pinned commit {pin} (use `wang get --update` to advance)"
                        );
                    }
                }
                Some(pin.to_owned())
            } else if named {
                Some(update::admitted_named_tip(&path, name, origin)?)
            } else if mode == Mode::Get {
                Some(git_head(&path)?)
            } else {
                None
            };
            self.by_location.insert(location.clone(), Checkout {
                origin: origin.to_owned(),
                reference: reference.cloned(),
                is_tag: dep.tag.is_some(),
                commit: commit.clone(),
            });
            commit
        };
        let consumed_pin = if mode == Mode::Load {
            required.map(str::to_owned).or_else(|| if named { commit.clone() } else { None })
                .map(|pin| (location.clone(), pin))
        } else {
            None
        };
        let first_key = self.by_key.insert(key, location).is_none();
        let row = if first_key && mode != Mode::Load {
            let commit = commit.ok_or("cannot record an unverified Git checkout")?;
            Some(LockPackage {
                name: name.to_owned(),
                git: Some(origin.to_owned()),
                selector: Some(selector),
                tag: reference.cloned(),
                commit: Some(commit),
            })
        } else {
            None
        };
        Ok((path, row, consumed_pin))
    }
}

pub(super) fn direct(
    root: &Path,
    name: &str,
    dep: &Dependency,
    update: bool,
) -> Result<PathBuf, String> {
    if dep.path.is_some() || dep.git.is_none() {
        return resolve_dependency(root, dep);
    }
    let mode = if update { Mode::Update } else { Mode::Load };
    Selections::default()
        .edge(root, name, dep, load_lock(root)?.as_ref(), None, mode)
        .map(|v| v.0)
}

struct Walk<'a> {
    app: Option<&'a LockFile>,
    mode: Mode,
    selections: Selections,
    visited: HashSet<PathBuf>,
    packages: Vec<PathBuf>,
    rows: Vec<LockPackage>,
}

impl Walk<'_> {
    fn visit(
        &mut self,
        root: &Path,
        manifest: &Manifest,
        parent: Option<&LockFile>,
    ) -> Result<(), String> {
        for (name, dep) in &manifest.dependencies {
            let (path, row, _) = self
                .selections
                .edge(root, name, dep, self.app, parent, self.mode)?;
            if let Some(row) = row {
                // Different aliases need separate v1 keys even when they
                // share the same already resolved checkout and module.
                self.rows.push(row);
            }
            if !self.visited.insert(path.clone()) {
                continue;
            }
            let child = Manifest::load(&path)?;
            // Validate all children, including a Git leaf with no imports.
            let child_lock = load_lock(&path)?;
            if dep.path.is_some() {
                self.rows.push(LockPackage {
                    name: name.clone(),
                    git: None,
                    selector: None,
                    tag: None,
                    commit: None,
                });
            }
            self.packages.push(path.clone());
            self.visit(&path, &child, child_lock.as_ref())?;
        }
        Ok(())
    }
}

pub(super) fn collect(project: &Project, update: bool) -> Result<Vec<PathBuf>, String> {
    let existing = load_lock(&project.root)?;
    let mut walk = Walk {
        app: existing.as_ref(),
        mode: if update { Mode::Update } else { Mode::Get },
        selections: Selections::default(),
        visited: HashSet::new(),
        packages: Vec::new(),
        rows: Vec::new(),
    };
    walk.visit(&project.root, &project.manifest, None)?;
    // The only write follows graph validation and v1 serialization. This
    // does not roll back cache fetches/checkouts or promise crash durability.
    if walk.rows.iter().any(|row| row.git.is_some()) {
        let lock = LockFile {
            version: LOCK_VERSION,
            packages: walk.rows,
        };
        let text = lock.encode()?;
        std::fs::write(project.root.join("wang.lock"), text)
            .map_err(|e| format!("cannot write wang.lock: {e}"))?;
    }
    Ok(walk.packages)
}
