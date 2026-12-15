//! Resolve only explicit native package exclusions, against one checked graph.
//! No filesystem lookup, no inferred package names and no transitive orphan GC.
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

use wang_core::checker::CheckedModule;
use wang_core::driver::Build;

// The source loader canonicalizes file paths. A checked Git root on Windows
// can still have the ordinary drive prefix instead of the verbatim one.
fn inside(file: &Path, root: &Path) -> bool {
    if file.starts_with(root) {
        return true;
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        let (mut source, mut package) = (file.components(), root.components());
        if let (Some(Component::Prefix(a)), Some(Component::Prefix(b))) =
            (source.next(), package.next())
        {
            if let (Prefix::VerbatimDisk(x), Prefix::Disk(y)) = (a.kind(), b.kind()) {
                return x == y && source.as_path().starts_with(package.as_path());
            }
        }
    }
    false
}

fn target<'a>(build: &'a Build, key: &str) -> Result<&'a CheckedModule, String> {
    let program = &build.program;
    let invalid = || format!(
        "AOT: `pkg:{key}` requires one directly imported external source package; \
         use the project's exact dependency key, not an alias or display name"
    );
    let root = program.modules.get(program.entry).ok_or_else(invalid)?;
    if !build.root.is_absolute() || root.package_root != build.root || !root.source.path.is_absolute() {
        return Err(invalid());
    }
    let mut entries = program.modules.iter()
        .filter(|m| m.package_root == build.root && m.source.path.is_absolute())
        .flat_map(|m| &m.package_imports)
        .filter_map(|(name, id)| (name == key).then_some(*id));
    let id = entries.next().ok_or_else(invalid)?;
    let target = program.modules.get(id).ok_or_else(invalid)?;
    if entries.any(|other| other != id)
        || target.id != id
        || target.package_root == build.root
        || !target.package_root.is_absolute()
        || !target.source.path.is_absolute()
    {
        return Err(invalid());
    }
    Ok(target)
}

pub(super) fn extend(
    build: &Build,
    packages: &BTreeSet<String>,
    excluded: &mut HashMap<usize, String>,
) -> Result<(), String> {
    let modules = &build.program.modules;
    for key in packages {
        let entry = target(build, key)?;
        let request = format!("pkg:{key}");
        let ambiguous = || format!(
            "AOT: `{request}` has ambiguous package ownership; \
             import its entry as a package and keep file imports inside their owner"
        );
        // Embedded stdlib sources can carry the root of their first importer.
        // They are virtual modules, never files owned by that package.
        let members: HashSet<_> = modules.iter()
            .filter(|m| m.package_root == entry.package_root && m.source.path.is_absolute())
            .map(|m| m.id)
            .collect();
        for module in modules {
            let own = members.contains(&module.id);
            if own && !inside(&module.source.path, &entry.package_root) {
                return Err(ambiguous());
            }
            // In a successfully checked disk project every import has a
            // distinct alias. Compare crossing edges as multisets, not sets:
            // a second file alias beside a legal package import must fail.
            let crosses = |id: &usize| own != members.contains(id);
            let mut actual: Vec<_> = module.aliases.values().copied().filter(crosses).collect();
            let mut declared: Vec<_> = module.package_imports.iter()
                .map(|(_, id)| *id).filter(crosses).collect();
            actual.sort_unstable();
            declared.sort_unstable();
            if actual != declared || (!own && declared.iter().any(|&id| id != entry.id)) {
                return Err(ambiguous());
            }
        }

        // Every selected file must have a checked path from this one entry.
        // Keep all other owners, even if one looks unused after this cut:
        // their initializers and exported/reflected roots remain observable.
        let mut seen = HashSet::new();
        let mut pending = vec![entry.id];
        while let Some(id) = pending.pop() {
            if seen.insert(id) {
                let m = modules.get(id).ok_or_else(ambiguous)?;
                pending.extend(m.aliases.values().copied().filter(|to| members.contains(to)));
            }
        }
        if seen != members {
            return Err(ambiguous());
        }
        for id in members {
            excluded.entry(id).or_insert_with(|| request.clone());
        }
    }
    Ok(())
}
