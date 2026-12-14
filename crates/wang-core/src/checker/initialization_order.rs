//! One dependency-first cold initialization plan for validation and execution.

use std::collections::{BinaryHeap, HashMap, HashSet};
use std::path::Path;

use crate::ast::{ImportPath, Item};

use super::{GlobalDef, ModuleUnit};

pub(super) fn global_keys(
    modules: &[ModuleUnit],
    entry: usize,
    globals: &HashMap<String, GlobalDef>,
) -> Vec<String> {
    if globals.is_empty() {
        return Vec::new();
    }
    let imports: Vec<Vec<usize>> = modules
        .iter()
        .map(|module| {
            let mut seen = HashSet::new();
            module
                .ast
                .items
                .iter()
                .filter_map(|item| {
                    let Item::Import(import) = item else {
                        return None;
                    };
                    let alias = match (&import.alias, &import.path) {
                        (Some(alias), _) | (None, ImportPath::Package(alias)) => alias.as_str(),
                        (None, ImportPath::File(path)) => Path::new(path).file_stem()?.to_str()?,
                    };
                    // Alias is only the lookup key. The edge's identity is
                    // the resolved module, and its priority comes from the
                    // import declaration, not alias spelling or loader ID.
                    module.aliases.get(alias).copied()
                })
                .filter(|&target| seen.insert(target))
                .collect()
        })
        .collect();

    // Loaders normally pass only entry-reachable modules. Give independent
    // checked modules a stable fallback without affecting connected imports.
    let mut roots: Vec<_> = modules.iter().filter(|m| m.id != entry).collect();
    roots.sort_unstable_by_key(|m| {
        (
            m.source
                .path
                .strip_prefix(&m.package_root)
                .unwrap_or(&m.source.path),
            m.path.as_str(),
        )
    });
    let roots = std::iter::once(entry).chain(roots.iter().map(|m| m.id));

    let mut by_module = vec![Vec::new(); modules.len()];
    for global in globals.values() {
        by_module[global.module].push(global);
    }
    for declarations in &mut by_module {
        declarations.sort_unstable_by_key(|global| (global.span.start, global.key.as_str()));
    }
    let mut keys = Vec::with_capacity(globals.len());
    for module in schedule(&imports, roots) {
        keys.extend(by_module[module].iter().map(|global| global.key.clone()));
    }
    keys
}

/// Group mutual imports, then execute components only after their dependencies.
/// DFS and component discovery use explicit bounded worklists, not recursion.
fn schedule(imports: &[Vec<usize>], roots: impl IntoIterator<Item = usize>) -> Vec<usize> {
    let count = imports.len();
    let mut dependants = vec![Vec::new(); count];
    for (module, dependencies) in imports.iter().enumerate() {
        for &dependency in dependencies {
            dependants[dependency].push(module);
        }
    }

    let mut entered = vec![false; count];
    let mut discovery = Vec::with_capacity(count);
    let mut finished = Vec::with_capacity(count);
    let mut stack = Vec::new();
    for root in roots {
        if root >= count || entered[root] {
            continue;
        }
        entered[root] = true;
        discovery.push(root);
        stack.push((root, imports[root].iter()));
        while let Some((module, edges)) = stack.last_mut() {
            if let Some(&next) = edges.next() {
                if !entered[next] {
                    entered[next] = true;
                    discovery.push(next);
                    stack.push((next, imports[next].iter()));
                }
            } else {
                finished.push(*module);
                stack.pop();
            }
        }
    }
    debug_assert_eq!(discovery.len(), count);

    // Kosaraju pass on the transposed graph, in reverse finish order.
    let mut components = vec![None; count];
    let mut num_components = 0;
    let mut work = Vec::new();
    for root in finished.into_iter().rev() {
        if components[root].is_some() {
            continue;
        }
        let component = Some(num_components);
        num_components += 1;
        components[root] = component;
        work.push(root);
        while let Some(module) = work.pop() {
            for &next in &dependants[module] {
                if components[next].is_none() {
                    components[next] = component;
                    work.push(next);
                }
            }
        }
    }
    let components: Vec<_> = components.into_iter().map(Option::unwrap).collect();

    let mut groups = vec![Vec::new(); num_components];
    let mut priority = vec![0; num_components];
    for (rank, module) in discovery.into_iter().enumerate().rev() {
        let group = components[module];
        if groups[group].is_empty() {
            priority[group] = rank;
        }
        groups[group].push(module);
    }

    let mut unfinished = vec![0; num_components];
    let mut waiting = vec![Vec::new(); num_components];
    for (dependency, importers) in dependants.iter().enumerate() {
        let dependency_group = components[dependency];
        for &importer in importers {
            let importer_group = components[importer];
            if importer_group != dependency_group {
                unfinished[importer_group] += 1;
                waiting[dependency_group].push(importer_group);
            }
        }
    }
    let mut ready: BinaryHeap<_> = unfinished
        .iter()
        .enumerate()
        .filter_map(|(group, &count)| (count == 0).then_some((priority[group], group)))
        .collect();
    let mut order = Vec::with_capacity(count);
    while let Some((_, group)) = ready.pop() {
        order.extend(&groups[group]);
        for &importer in &waiting[group] {
            unfinished[importer] -= 1;
            if unfinished[importer] == 0 {
                ready.push((priority[importer], importer));
            }
        }
    }
    debug_assert_eq!(order.len(), count);
    order
}

#[cfg(test)]
mod tests {
    use super::schedule;

    #[test]
    fn diamond_and_cycles_use_edges_and_source_order_not_module_indices() {
        let imports = vec![vec![3], vec![0, 4], vec![4], vec![], vec![2, 3]];
        // Module 1 enters 0 then 4. Both require 3. The mutual imports
        // between 4 and 2 do not exempt either from their external dependency.
        assert_eq!(schedule(&imports, [1]), [3, 2, 4, 0, 1]);

        let imports = vec![vec![3], vec![4, 0], vec![4], vec![], vec![2, 3]];
        assert_eq!(schedule(&imports, [1]), [3, 0, 2, 4, 1]);
    }

    #[test]
    fn deep_chain_and_deep_cycle_are_iterative() {
        const NODES: usize = 50_000;
        let mut imports: Vec<_> = (1..NODES).map(|next| vec![next]).collect();
        imports.push(vec![]);
        let expected: Vec<_> = (0..NODES).rev().collect();
        assert_eq!(schedule(&imports, [0]), expected);
        imports[NODES - 1].push(0);
        assert_eq!(schedule(&imports, [0]), expected);
    }
}
