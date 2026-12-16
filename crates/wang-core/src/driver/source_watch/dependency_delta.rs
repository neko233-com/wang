//! Bounded, process-local impact planning for successful SourceWatch loads.

use super::{Build, ConfigInputs, Fingerprint, LastCheck, SourceWatchError, SourceWatchSession};
use crate::checker::CheckedModule;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    io,
    path::{Path, PathBuf},
};

const MAX_MODULES: usize = 16 * 1024;
const MAX_EDGES: usize = 256 * 1024;
const MAX_KEY_BYTES: usize = 4 * 1024 * 1024;

/// The boundary of the source/import report, not a compiled-artifact grant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceDependencyScope {
    ImportClosure,
    AllAfterAuthorityChange,
    AllAfterModuleReindex,
}

/// Deterministic local paths from the two successful checks.
#[derive(Debug, PartialEq, Eq)]
pub struct SourceDependencyImpact {
    pub scope: SourceDependencyScope,
    /// New modules or current modules whose source/owner/edge bindings changed.
    pub changed: Vec<PathBuf>,
    /// Removed modules whose stale consumer records should be discarded.
    pub removed: Vec<PathBuf>,
    /// Current modules selected by the invalidation scope, including direct changes.
    pub affected: Vec<PathBuf>,
}

/// Compact local planning record with no old program or filesystem handle.
/// A module absent from the result is only unchanged in this source/import
/// report. Whole-program reflection, lowering, retention and native artifacts
/// still require their own exact compiler-specific provenance.
pub struct SourceDependencySnapshot {
    authority: [u8; 32],
    nodes: Vec<Node>,
}

struct Node {
    path: PathBuf,
    signature: [u8; 32],
    owner_scope: [u8; 32],
    dependencies: Vec<usize>,
}

impl SourceWatchSession {
    /// Run the normal watched path load and optionally return a bounded
    /// dependency snapshot from that same successful check. No extra file
    /// opens or inferred config receipts are used. If complete evidence does
    /// not fit, no snapshot is returned and callers must invalidate broadly.
    pub fn build_path_with_dependency_snapshot(
        &mut self, path: &Path, profile: Option<&str>,
    ) -> Result<(Build, Option<SourceDependencySnapshot>), SourceWatchError> {
        let build = self.build_path(path, profile)?;
        let snapshot = self.last.as_ref()
            .filter(|last| last.program.as_ptr() == std::sync::Arc::as_ptr(&build.program))
            .and_then(|last| SourceDependencySnapshot::capture(&build, last, self.local_only));
        Ok((build, snapshot))
    }
}

impl SourceDependencySnapshot {
    fn capture(build: &Build, last: &LastCheck, local_only: bool) -> Option<Self> {
        let modules = &build.program.modules;
        if modules.is_empty() || modules.len() > MAX_MODULES { return None; }
        let entry = modules.get(build.program.entry)?;
        let mut budget = MAX_KEY_BYTES;
        let authority = authority(build, last, local_only, &entry.source.path, &mut budget)?;
        let mut edges = MAX_EDGES;
        let mut unique = BTreeSet::new();
        let mut nodes = Vec::with_capacity(modules.len());
        for (ordinal, module) in modules.iter().enumerate() {
            if module.id != ordinal || !module.source.path.is_absolute()
                || !module.package_root.is_absolute() || module.ambiguous_link_target
                || !last.configs.locks.contains_key(&module.package_root.join("wang.lock"))
                || !unique.insert(module.source.path.as_path())
                || !module.source_file_aliases.iter().all(|alias| module.aliases.contains_key(alias))
            {
                return None;
            }
            edges = edges.checked_sub(module.aliases.len())?.checked_sub(module.package_imports.len())?;
            nodes.push(capture_node(module, modules, &mut budget)?);
        }
        Some(Self { authority, nodes })
    }

    /// Walk reverse imports in both generations. A removed or rebound edge
    /// still dirties its old consumers. Global authority or shared-module
    /// ordinal changes conservatively affect every current module.
    pub fn impact_to(&self, next: &Self) -> SourceDependencyImpact {
        let old_index = by_path(&self.nodes);
        let new_index = by_path(&next.nodes);
        let mut changed = Vec::new();
        let mut removed = Vec::new();
        let mut reindexed = false;
        let mut owner_changed = false;
        for (&path, &id) in &new_index {
            match old_index.get(path) {
                Some(&old) => {
                    reindexed |= old != id;
                    owner_changed |= self.nodes[old].owner_scope != next.nodes[id].owner_scope;
                    if self.nodes[old].signature != next.nodes[id].signature
                        || self.nodes[old].owner_scope != next.nodes[id].owner_scope
                    {
                        changed.push(path);
                    }
                }
                None => changed.push(path),
            }
        }
        for &path in old_index.keys() {
            if !new_index.contains_key(path) { removed.push(path); }
        }
        let scope = if self.authority != next.authority || owner_changed {
            SourceDependencyScope::AllAfterAuthorityChange
        } else if reindexed {
            SourceDependencyScope::AllAfterModuleReindex
        } else {
            SourceDependencyScope::ImportClosure
        };
        let affected = if scope != SourceDependencyScope::ImportClosure {
            new_index.keys().map(|path| path.to_path_buf()).collect()
        } else if changed.is_empty() && removed.is_empty() {
            Vec::new()
        } else {
            let old_reverse = reverse(&self.nodes);
            let new_reverse = reverse(&next.nodes);
            let mut seen = BTreeSet::new();
            let mut queue = VecDeque::new();
            for &path in changed.iter().chain(&removed) {
                if seen.insert(path) { queue.push_back(path); }
            }
            while let Some(path) = queue.pop_front() {
                for (lookup, reverse, nodes) in [
                    (&old_index, &old_reverse, self.nodes.as_slice()),
                    (&new_index, &new_reverse, next.nodes.as_slice()),
                ] {
                    if let Some(&id) = lookup.get(path) {
                        for &importer in &reverse[id] {
                            let path = nodes[importer].path.as_path();
                            if seen.insert(path) { queue.push_back(path); }
                        }
                    }
                }
            }
            seen.into_iter().filter(|path| new_index.contains_key(*path)).map(Path::to_path_buf).collect()
        };
        SourceDependencyImpact {
            scope,
            changed: changed.into_iter().map(Path::to_path_buf).collect(),
            removed: removed.into_iter().map(Path::to_path_buf).collect(),
            affected,
        }
    }
}

fn by_path(nodes: &[Node]) -> BTreeMap<&Path, usize> {
    nodes.iter().enumerate().map(|(id, node)| (node.path.as_path(), id)).collect()
}

fn reverse(nodes: &[Node]) -> Vec<Vec<usize>> {
    let mut reverse = vec![Vec::new(); nodes.len()];
    for (id, node) in nodes.iter().enumerate() {
        for &target in &node.dependencies { reverse[target].push(id); }
    }
    reverse
}

fn capture_node(module: &CheckedModule, modules: &[CheckedModule], budget: &mut usize) -> Option<Node> {
    let mut owner = Framed::new(budget);
    owner.path(&module.package_root)?;
    owner.flag(module.is_dep)?;
    let owner_scope = owner.finish();
    let mut hash = Framed::new(budget);
    hash.field(module.path.as_bytes())?;
    hash.path(&module.source.path)?;
    hash.field(&Sha256::digest(module.source.text.as_bytes()))?;

    let mut dependencies = Vec::with_capacity(module.aliases.len() + module.package_imports.len());
    let aliases: BTreeMap<_, _> = module.aliases.iter().collect();
    hash.count(aliases.len())?;
    for (alias, &target) in aliases {
        hash.field(alias.as_bytes())?;
        hash.flag(module.source_file_aliases.contains(alias))?;
        hash.path(&modules.get(target)?.source.path)?;
        dependencies.push(target);
    }
    hash.count(module.package_imports.len())?;
    for (name, target) in &module.package_imports {
        hash.field(name.as_bytes())?;
        hash.path(&modules.get(*target)?.source.path)?;
        dependencies.push(*target);
    }
    dependencies.sort_unstable();
    dependencies.dedup();
    Some(Node { path: module.source.path.clone(), signature: hash.finish(), owner_scope, dependencies })
}

fn authority(
    build: &Build, last: &LastCheck, local_only: bool, entry: &Path, budget: &mut usize,
) -> Option<[u8; 32]> {
    let ConfigInputs { root_manifest, locks, path_manifests, pinned_sources } = &last.configs;
    let (manifest, observed) = root_manifest.as_ref()?;
    if !build.root.is_absolute() || *manifest != build.root.join("wang.toml")
        || !locks.contains_key(&build.root.join("wang.lock"))
        || locks.len().checked_add(path_manifests.len())?.checked_add(pinned_sources.len())? > MAX_EDGES
    {
        return None;
    }
    // Every consumed non-root package needs both its validated lock record
    // and the manifest bytes the loader actually observed. Never fill an
    // incomplete authority set by sampling current paths.
    for lock in locks.keys() {
        let package = lock.parent()?;
        if package != build.root.as_path() && !path_manifests.contains_key(&package.join("wang.toml")) {
            return None;
        }
    }
    let mut hash = Framed::new(budget);
    hash.field(b"wang-source-dependency-snapshot/1")?;
    hash.path(&build.root)?;
    hash.path(entry)?;
    hash.flag(build.single_file)?;
    hash.flag(local_only)?;
    hash.field(build.name.as_bytes())?;
    hash.field(build.package_version.as_bytes())?;
    hash.flag(last.profile.is_some())?;
    if let Some(profile) = &last.profile { hash.field(profile.as_bytes())?; }
    hash.flag(build.allowed_modules.is_some())?;
    if let Some(allowed) = &build.allowed_modules {
        hash.count(allowed.len())?;
        for name in allowed { hash.field(name.as_bytes())?; }
    }
    hash.count(build.pruned_modules.len())?;
    for name in &build.pruned_modules { hash.field(name.as_bytes())?; }
    hash.path(manifest)?;
    hash.fingerprint(observed)?;
    for inputs in [locks, path_manifests] {
        hash.count(inputs.len())?;
        for (path, fingerprint) in inputs {
            hash.path(path)?;
            hash.fingerprint(fingerprint)?;
        }
    }
    let pinned: BTreeMap<_, _> = pinned_sources.iter().collect();
    hash.count(pinned.len())?;
    for (path, fingerprint) in pinned {
        hash.path(path)?;
        hash.fingerprint(fingerprint)?;
    }
    Some(hash.finish())
}

struct Framed<'a> { hash: Sha256, budget: &'a mut usize }

impl<'a> Framed<'a> {
    fn new(budget: &'a mut usize) -> Self { Self { hash: Sha256::new(), budget } }

    fn field(&mut self, value: &[u8]) -> Option<()> {
        *self.budget = (*self.budget).checked_sub(value.len().checked_add(8)?)?;
        self.hash.update(u64::try_from(value.len()).ok()?.to_le_bytes());
        self.hash.update(value);
        Some(())
    }

    fn count(&mut self, count: usize) -> Option<()> {
        self.field(&u64::try_from(count).ok()?.to_le_bytes())
    }

    fn flag(&mut self, flag: bool) -> Option<()> { self.field(&[u8::from(flag)]) }

    fn path(&mut self, path: &Path) -> Option<()> {
        if !path.is_absolute() { return None; }
        self.field(path.as_os_str().as_encoded_bytes())
    }

    fn fingerprint(&mut self, fingerprint: &Fingerprint) -> Option<()> {
        match fingerprint {
            Fingerprint::Bytes(bytes) => {
                self.flag(true)?;
                self.field(bytes)
            }
            Fingerprint::Unavailable(io::ErrorKind::NotFound) => self.flag(false),
            Fingerprint::Unavailable(_) => None,
        }
    }

    fn finish(self) -> [u8; 32] { self.hash.finalize().into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(authority: u8, rows: &[(&str, u8, &[usize])]) -> SourceDependencySnapshot {
        SourceDependencySnapshot {
            authority: [authority; 32],
            nodes: rows.iter().map(|(path, signature, deps)| Node {
                path: PathBuf::from(*path),
                signature: [*signature; 32], owner_scope: [0; 32], dependencies: deps.to_vec(),
            }).collect(),
        }
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> { names.iter().map(|name| PathBuf::from(*name)).collect() }

    #[test]
    fn source_dependency_impact_follows_old_and_new_edges_and_drops_removed_modules() {
        let old = graph(1, &[("main", 1, &[1]), ("mid", 2, &[3]), ("peer", 3, &[]), ("old", 4, &[])]);
        let next = graph(1, &[("main", 1, &[1]), ("mid", 5, &[3]), ("peer", 3, &[]), ("new", 6, &[])]);
        let impact = old.impact_to(&next);
        assert_eq!(impact.scope, SourceDependencyScope::ImportClosure);
        assert_eq!(impact.changed, paths(&["mid", "new"]));
        assert_eq!(impact.removed, paths(&["old"]));
        assert_eq!(impact.affected, paths(&["main", "mid", "new"]));

        let before = graph(1, &[("main", 1, &[1]), ("mid", 2, &[3]), ("peer", 3, &[]), ("old", 4, &[])]);
        let after = graph(1, &[("main", 1, &[1]), ("mid", 5, &[]), ("peer", 3, &[]), ("old", 6, &[])]);
        assert_eq!(before.impact_to(&after).affected, paths(&["main", "mid", "old"]));
        assert!(after.impact_to(&after).affected.is_empty());
    }

    #[test]
    fn source_dependency_node_hashes_complete_bytes_and_checked_binding() {
        let root = if cfg!(windows) { PathBuf::from(r"C:\Small") } else { PathBuf::from("/Small") };
        let build = |id, name: &str, text: &str| CheckedModule {
            id,
            path: name.to_owned(),
            source: crate::source::SourceFile::new(root.join(name), text),
            aliases: Default::default(),
            source_file_aliases: Default::default(),
            ambiguous_link_target: false,
            package_imports: Vec::new(),
            package_root: root.clone(),
            is_dep: false,
        };
        let mut modules = [
            build(0, "main.wang", "fn main() {}"),
            build(1, "a.wang", "fn hidden() { Io.Println(1); }"),
            build(2, "b.wang", "fn hidden() { Io.Println(2); }"),
        ];
        modules[0].aliases.insert("dep".to_owned(), 1);
        modules[0].source_file_aliases.insert("dep".to_owned());
        let capture = |modules: &[CheckedModule]| {
            let mut budget = MAX_KEY_BYTES;
            capture_node(&modules[0], modules, &mut budget)
        };
        let original = capture(&modules).unwrap();
        assert_eq!(original.dependencies, [1]);
        modules[0].aliases.insert("dep".to_owned(), 2);
        let rebind = capture(&modules).unwrap();
        assert_eq!(rebind.dependencies, [2]);
        assert_ne!(original.signature, rebind.signature);
        modules[0].source = crate::source::SourceFile::new(root.join("main.wang"), "fn main() {} // text changed");
        assert_ne!(rebind.signature, capture(&modules).unwrap().signature);
        let mut tiny = 2;
        assert!(capture_node(&modules[0], &modules, &mut tiny).is_none());
        modules[0].aliases.insert("dep".to_owned(), 99);
        assert!(capture(&modules).is_none());
    }

    #[test]
    fn source_dependency_impact_invalidates_all_after_lock_or_ordinal_change() {
        let old = graph(1, &[("main", 1, &[1]), ("mid", 2, &[]), ("peer", 3, &[])]);
        let relocked = graph(2, &[("main", 1, &[1]), ("mid", 2, &[]), ("peer", 3, &[])]);
        let shuffled = graph(1, &[("main", 1, &[2]), ("peer", 3, &[]), ("mid", 2, &[])]);
        let relocked = old.impact_to(&relocked);
        assert_eq!(relocked.scope, SourceDependencyScope::AllAfterAuthorityChange);
        assert!(relocked.changed.is_empty());
        assert_eq!(relocked.affected, paths(&["main", "mid", "peer"]));
        let mut reowned = graph(1, &[("main", 1, &[1]), ("mid", 2, &[]), ("peer", 3, &[])]);
        reowned.nodes[1].owner_scope = [9; 32];
        let reowned = old.impact_to(&reowned);
        assert_eq!(reowned.scope, SourceDependencyScope::AllAfterAuthorityChange);
        assert_eq!(reowned.changed, paths(&["mid"]));
        assert_eq!(reowned.affected, paths(&["main", "mid", "peer"]));

        let shuffled = old.impact_to(&shuffled);
        assert_eq!(shuffled.scope, SourceDependencyScope::AllAfterModuleReindex);
        assert_eq!(shuffled.affected, paths(&["main", "mid", "peer"]));
    }
}
