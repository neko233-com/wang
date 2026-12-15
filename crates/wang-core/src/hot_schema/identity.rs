//! One comparison only: a writer can renumber its external package folders.
//! A folder is a transport coordinate, never proof of a package or symbol ID.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::{diag, CheckedProject, Diagnostic, INCOMPATIBLE};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum Module<'a> {
    Entry,
    File(&'a str),
    Relocated { binding: &'a str, relative: &'a str },
    // Only the old side can have this key. Never fall back to the new
    // occupant of that path, even for a class retained from another module.
    Unpaired(&'a str),
}

#[derive(Default)]
pub(crate) struct Identity<'a> {
    pub(crate) old: Vec<Module<'a>>,
    pub(crate) new: Vec<Module<'a>>,
}

fn normal(project: &CheckedProject) -> Vec<Module<'_>> {
    project
        .modules
        .iter()
        .map(|m| {
            if m.id == project.entry {
                Module::Entry
            } else {
                Module::File(&m.path)
            }
        })
        .collect()
}

// Only virtual linked inputs use this spelling. File imports can legitimately
// occupy the same namespace; a syntactic match does not make them packages.
fn slot(project: &CheckedProject, id: usize) -> Option<(&str, &str)> {
    let m = &project.modules[id];
    if id == project.entry || m.package_root.as_path() != Path::new(".") {
        return None;
    }
    let (folder, file) = m.path.strip_prefix("deps/")?.split_once('/')?;
    let index = folder.strip_prefix("pkg")?;
    if index.is_empty()
        || (index.starts_with('0') && index.len() > 1)
        || !index.bytes().all(|c| c.is_ascii_digit())
        || file.split('/').any(|s| matches!(s, "" | "." | ".."))
    {
        return None;
    }
    Some((folder, file))
}

#[derive(Default)]
struct Folder<'a> {
    files: BTreeMap<&'a str, usize>,
    // Checked importer (None = root), original import key, relative target.
    bindings: Vec<(Option<&'a str>, &'a str, &'a str)>,
    edges: BTreeSet<(&'a str, &'a str, &'a str)>,
    children: BTreeSet<&'a str>,
    incoming: usize,
    mixed: bool,
    ambiguous: bool,
}

impl<'a> Folder<'a> {
    fn direct(&self) -> Option<&'a str> {
        match self.bindings.as_slice() {
            [(None, name, _)] if self.incoming == 1 && !self.mixed && !self.ambiguous => {
                Some(*name)
            }
            _ => None,
        }
    }

    fn same_tree(&self, other: &Self, previous: &CheckedProject, next: &CheckedProject) -> bool {
        self.bindings == other.bindings
            && self.edges == other.edges
            && self.files.len() == other.files.len()
            && self.files.iter().all(|(relative, &id)| {
                other.files.get(relative).is_some_and(|&new_id| {
                    previous.modules[id].source.text == next.modules[new_id].source.text
                })
            })
    }
}

fn unique_keys(project: &CheckedProject) -> BTreeSet<&str> {
    let mut keys = BTreeMap::new();
    for (name, _) in &project.modules[project.entry].package_imports {
        keys.entry(name.as_str())
            .and_modify(|v| *v = false)
            .or_insert(true);
    }
    keys.into_iter()
        .filter_map(|(name, unique)| unique.then_some(name))
        .collect()
}

fn folders(project: &CheckedProject) -> BTreeMap<&str, Folder<'_>> {
    let mut result: BTreeMap<&str, Folder<'_>> = BTreeMap::new();
    for m in &project.modules {
        let own = slot(project, m.id);
        if let Some((root, file)) = own {
            let group = result.entry(root).or_default();
            group.files.insert(file, m.id);
            group.mixed |= !m.package_imports.is_empty();
            group.ambiguous |= m.ambiguous_link_target;
        }
        for (name, target) in &m.package_imports {
            if let Some((root, file)) = slot(project, *target) {
                let origin = (m.id != project.entry).then_some(m.path.as_str());
                result
                    .entry(root)
                    .or_default()
                    .bindings
                    .push((origin, name.as_str(), file));
            }
        }
        for (alias, &target) in &m.aliases {
            let dest = slot(project, target);
            let checked_file = m.source_file_aliases.contains(alias);
            if let Some((root, file)) = own {
                let group = result.entry(root).or_default();
                match dest {
                    Some((to, path)) if root == to && checked_file => {
                        group.edges.insert((file, alias.as_str(), path));
                    }
                    Some((to, _)) if root != to => {
                        group.children.insert(to);
                        group.mixed = true;
                    }
                    _ => group.mixed = true,
                }
            }
            if let Some((root, _)) = dest {
                if own.map(|(from, _)| from) != Some(root) {
                    let group = result.entry(root).or_default();
                    group.incoming += 1;
                    group.mixed |= checked_file || m.id != project.entry;
                }
            }
        }
    }
    for folder in result.values_mut() {
        folder.bindings.sort_unstable();
    }
    result
}

impl<'a> Identity<'a> {
    pub(crate) fn pair(previous: &'a CheckedProject, next: &'a CheckedProject) -> Self {
        let mut ids = Self {
            old: normal(previous),
            new: normal(next),
        };
        if previous.modules[previous.entry].package_root.as_path() != Path::new(".")
            || next.modules[next.entry].package_root.as_path() != Path::new(".")
        {
            return ids;
        }
        let before = folders(previous);
        if before.is_empty() {
            return ids;
        }
        let after = folders(next);
        // A nested package can have the same apparent importer path even
        // after its importer changed owners. Invalidate that branch too.
        let mut changed = BTreeSet::new();
        let mut pending = Vec::new();
        for (&root, old) in &before {
            let unchanged = match after.get(root) {
                Some(group) => !group.ambiguous && group.bindings == old.bindings,
                None => old.bindings.is_empty(),
            };
            if !unchanged || old.ambiguous {
                pending.push(root);
            }
        }
        while let Some(root) = pending.pop() {
            if changed.insert(root) {
                pending.extend(before[root].children.iter().copied());
            }
        }
        // The checked archive link table is functional by (importer, key).
        // Require the inverse as well: one root key and one incoming edge.
        let old_keys = unique_keys(previous);
        let new_keys = unique_keys(next);
        let direct: BTreeMap<_, _> = after
            .values()
            .filter_map(|group| Some((group.direct()?, group)))
            .collect();
        for (root, old) in before {
            if !changed.contains(root) {
                continue; // unchanged binding or an ordinary local file
            }
            let moved = old.direct().and_then(|binding| {
                if !old_keys.contains(binding) || !new_keys.contains(binding) {
                    return None;
                }
                let new = direct.get(binding)?;
                old.same_tree(new, previous, next).then_some((binding, *new))
            });
            for (relative, id) in old.files {
                if let Some((binding, new)) = moved {
                    let key = Module::Relocated { binding, relative };
                    ids.old[id] = key;
                    ids.new[new.files[relative]] = key;
                } else {
                    ids.old[id] = Module::Unpaired(&previous.modules[id].path);
                }
            }
        }
        ids
    }

    pub(crate) fn check_retained(&self, previous: &CheckedProject) -> Result<(), Diagnostic> {
        for global in previous.globals_in_initialization_order().filter(|g| g.hot) {
            if let Module::Unpaired(path) = self.old[global.module] {
                return Err(diag(
                    previous,
                    global.module,
                    global.span,
                    INCOMPATIBLE,
                    format!(
                        "cannot prove archived package relocation for hot global `{}` in `{path}`; \
                         reload the unchanged package first or load cold",
                        global.name
                    ),
                ));
            }
        }
        Ok(())
    }
}
