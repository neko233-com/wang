//! Portable projection of one ordinary, in-root checked source graph.
//! This is a graph comparison format, not build or source authentication.
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::driver::{self, Build};
use crate::loader::{self, ConsumedConfig};
use crate::project::LocalWorkspaceRoot;

use super::{issues, label, relative, Issue};

#[derive(Serialize)]
pub struct PortableGraph {
    entry: Identity,
    packages: Vec<Package>,
    modules: Vec<Module>,
    package_edges: Vec<PackageEdge>,
}

/// The variant is part of identity; a local file cannot address the
/// compiler's embedded namespace even if it uses the same filename.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Identity {
    Local { root: String, file: String },
    Embedded { file: String },
}

#[derive(Serialize)]
struct Package {
    root: String,
    name: Option<String>,
    version: Option<String>,
    lock_sha256: Option<String>,
}

#[derive(Serialize)]
struct Module {
    identity: Identity,
    imports: Vec<Alias>,
}

#[derive(Serialize)]
struct Alias {
    alias: String,
    kind: &'static str,
    target: Identity,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct PackageEdge {
    from: Identity,
    declared: String,
    to: Identity,
}

fn metadata() -> Issue {
    Issue::plain(
        "E_PACKAGE_GRAPH_PORTABLE",
        "checked graph has no unambiguous in-root portable identity",
    )
}

fn project_graph(build: &Build, configs: &[ConsumedConfig]) -> Result<PortableGraph, Issue> {
    let mut packages = BTreeMap::new();
    for config in configs {
        let root = relative(&build.root, &config.root).ok_or_else(metadata)?;
        let row = Package {
            root: root.clone(),
            name: label(&config.manifest.package.name),
            version: label(&config.manifest.package.version),
            lock_sha256: config.lock_digest.as_ref().map(hex::encode),
        };
        if packages.insert(root, row).is_some() {
            return Err(metadata());
        }
    }
    if !packages.contains_key(".") {
        return Err(metadata());
    }

    let mut seen = BTreeSet::new();
    let mut by_id = BTreeMap::new();
    for module in &build.program.modules {
        let source = &module.source.path;
        let identity = if let Some(file) = relative(&module.package_root, source) {
            let root = relative(&build.root, &module.package_root).ok_or_else(metadata)?;
            if file == "." || !packages.contains_key(&root) {
                return Err(metadata());
            }
            Identity::Local { root, file }
        } else {
            let file = relative(Path::new("<wang-stdlib>"), source).ok_or_else(metadata)?;
            let builtin = file.strip_suffix(".wang").and_then(crate::builtin_packages::lookup)
                .ok_or_else(metadata)?;
            if module.source.text.as_str() != builtin.source {
                return Err(metadata());
            }
            Identity::Embedded { file }
        };
        if !seen.insert(identity.clone()) || by_id.insert(module.id, identity).is_some() {
            return Err(metadata());
        }
    }
    let entry = by_id.get(&build.program.entry).cloned().ok_or_else(metadata)?;

    let mut modules = Vec::with_capacity(by_id.len());
    let mut package_edges = Vec::new();
    for module in &build.program.modules {
        if module.ambiguous_link_target
            || module.aliases.len() != module.source_file_aliases.len() + module.package_imports.len()
        {
            return Err(metadata());
        }
        let identity = by_id.get(&module.id).ok_or_else(metadata)?;
        let mut imports = Vec::with_capacity(module.aliases.len());
        for (alias, id) in &module.aliases {
            let target = by_id.get(id).ok_or_else(metadata)?;
            let kind = if module.source_file_aliases.contains(alias) {
                match (identity, target) {
                    (Identity::Local { root: a, .. }, Identity::Local { root: b, .. }) if a == b => {}
                    _ => return Err(metadata()),
                }
                "relative"
            } else {
                "package"
            };
            imports.push(Alias { alias: alias.clone(), kind, target: target.clone() });
        }
        imports.sort_unstable_by(|a, b| a.alias.cmp(&b.alias));
        for (declared, id) in &module.package_imports {
            let to = by_id.get(id).cloned().ok_or_else(metadata)?;
            package_edges.push(PackageEdge { from: identity.clone(), declared: declared.clone(), to });
        }
        modules.push(Module { identity: identity.clone(), imports });
    }
    modules.sort_unstable_by(|a, b| a.identity.cmp(&b.identity));
    package_edges.sort_unstable();
    Ok(PortableGraph {
        entry, packages: packages.into_values().collect(), modules, package_edges,
    })
}

/// Use the existing explicit workspace admission and the actual checked
/// local snapshot. No source/config is reopened for the projection.
pub fn query_portable(path: &Path, profile: Option<&str>) -> Result<PortableGraph, Vec<Issue>> {
    let discover = |_| vec![Issue::plain(
        "E_PACKAGE_GRAPH_WORKSPACE",
        "portable graph requires one explicit ordinary local package directory",
    )];
    let workspace = LocalWorkspaceRoot::open(path).map_err(discover)?;
    let project = workspace.discover_explicit_package().map_err(discover)?;
    project.validate_profile(profile).map_err(|_| {
        vec![Issue::plain("E_PACKAGE_GRAPH_PROFILE", "unknown local module profile")]
    })?;
    let mut loaded = loader::load_workspace_snapshot(
        &project, profile, &mut loader::ParseCache::default(),
        &mut loader::FailedWatchLoad::default(), &workspace,
    ).map_err(|errors| issues(workspace.path(), errors, false))?;
    let configs = loaded.consumed_configs.take().ok_or_else(|| vec![metadata()])?;
    let build = driver::check_loaded(&project, profile, loaded)
        .map_err(|errors| issues(workspace.path(), errors, true))?;
    project_graph(&build, &configs).map_err(|issue| vec![issue])
}
