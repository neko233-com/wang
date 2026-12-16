//! Checked local import graph. No manifests or lock files are re-read for reporting.
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use serde::Serialize;

use crate::driver;
use crate::loader::{self, ConsumedConfig};
use crate::manifest::Project;
use crate::source::{Diagnostic, Severity};

mod portable;
pub use portable::{query_portable, PortableGraph};

#[derive(Serialize)]
pub struct Graph {
    entry: String,
    packages: Vec<Package>,
    modules: Vec<Module>,
    package_edges: Vec<Edge>,
}

#[derive(Serialize)]
struct Package {
    id: String,
    /// Null for a declared local dependency outside the application root.
    root: Option<String>,
    name: Option<String>,
    version: Option<String>,
    /// Hash of the parsed lock bytes from this load, not a verification of Git.
    lock_sha256: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    declarations: Option<Vec<Declaration>>,
}

#[derive(Serialize)]
struct Declaration {
    name: Option<String>,
    source: &'static str,
    selected: bool,
}

type Selected<'a> = BTreeSet<(&'a Path, &'a str)>;

#[derive(Serialize)]
struct Module {
    id: String,
    package: Option<String>,
    kind: &'static str,
    file: String,
    imports: Vec<Alias>,
}

#[derive(Serialize)]
struct Alias {
    alias: String,
    target: String,
}

#[derive(Serialize)]
struct Edge {
    from: String,
    declared: String,
    to: String,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Issue {
    code: String,
    severity: &'static str,
    message: &'static str,
    location: Option<Location>,
}

#[derive(PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct Location {
    file: String,
    start: u32,
    end: u32,
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
}

impl Issue {
    pub fn discovery() -> Self {
        Self::plain("E_PACKAGE_GRAPH_DISCOVERY", "cannot discover a local Wang project")
    }

    fn plain(code: &'static str, message: &'static str) -> Self {
        Self { code: code.into(), severity: "error", message, location: None }
    }

    fn metadata() -> Self {
        Self::plain("E_PACKAGE_GRAPH_METADATA", "checked local graph has no portable source identity")
    }
}

fn relative(root: &Path, path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for part in path.strip_prefix(root).ok()?.components() {
        let Component::Normal(name) = part else { return None };
        let name = name.to_str()?;
        if name.contains([':', '\\']) || name.chars().any(char::is_control) {
            return None;
        }
        parts.push(name);
    }
    Some(if parts.is_empty() { ".".into() } else { parts.join("/") })
}

fn label(value: &str) -> Option<String> {
    (!value.is_empty() && value.len() <= 128
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || b".-_+".contains(&b)))
        .then(|| value.to_owned())
}

fn issues(root: &Path, input: Vec<Diagnostic>, checked: bool) -> Vec<Issue> {
    let mut rows: Vec<_> = input.into_iter().map(|diagnostic| {
        // Ordinary messages and notes may include absolute paths, TOML text
        // and remote strings. Keep only structured facts and fixed prose.
        let fallback = if checked { "E_PACKAGE_GRAPH_CHECK" } else { "E_PACKAGE_GRAPH_LOAD" };
        let code = diagnostic.code.as_deref().filter(|code| {
            code.len() <= 64 && code.starts_with("E_")
                && code.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        }).unwrap_or(fallback);
        let message = match code {
            "E_PACKAGE_LOCK" => "cannot read or validate the application lock",
            "E_CHECK_SESSION_NONLOCAL" => "only embedded and declared local path dependencies are admitted",
            _ if checked => "source did not pass project checking",
            _ => "could not load a local source or dependency",
        };
        let location = diagnostic.file.as_ref().zip(diagnostic.span).and_then(|(source, span)| {
            let file = relative(root, &source.path)?;
            if span.start > span.end || !source.text.is_char_boundary(span.start as usize)
                || !source.text.is_char_boundary(span.end as usize)
            {
                return None;
            }
            let (line, column) = source.line_col(span.start);
            let (end_line, end_column) = source.line_col(span.end);
            Some(Location { file, start: span.start, end: span.end, line, column, end_line, end_column })
        });
        Issue {
            code: code.into(),
            severity: match diagnostic.severity { Severity::Error => "error", Severity::Warning => "warning" },
            message,
            location,
        }
    }).collect();
    if rows.is_empty() {
        rows.push(Issue::plain("E_PACKAGE_GRAPH_CHECK", "local graph could not be checked"));
    }
    rows.sort();
    rows
}

fn package<'a>(
    app: &Path,
    root: &Path,
    indexes: &mut BTreeMap<&'a Path, usize>,
    configs: &BTreeMap<&'a Path, &'a ConsumedConfig>,
    rows: &mut Vec<Package>,
    selected: Option<&Selected<'_>>,
) -> Result<String, Issue> {
    let config = *configs.get(root).ok_or_else(Issue::metadata)?;
    // Keep the key from the consumed snapshot, not a second path read.
    let key = config.root.as_path();
    if let Some(index) = indexes.get(key) {
        return Ok(format!("p{index}"));
    }
    let index = rows.len();
    indexes.insert(key, index);
    let id = format!("p{index}");
    rows.push(Package {
        id: id.clone(),
        root: relative(app, root),
        name: label(&config.manifest.package.name),
        version: label(&config.manifest.package.version),
        lock_sha256: config.lock_digest.as_ref().map(hex::encode),
        declarations: selected.map(|selected| {
            config.manifest.dependencies.iter().map(|(name, dep)| Declaration {
                name: label(name),
                source: if dep.path.is_some() { "path" }
                    else if dep.git.is_some() { "git" }
                    else { "unspecified" },
                selected: selected.contains(&(key, name.as_str())),
            }).collect()
        }),
    });
    Ok(id)
}

fn selected_declarations(build: &driver::Build) -> Selected<'_> {
    let modules = &build.program.modules;
    let mut selected = Selected::new();
    for module in modules {
        // An embedded module shares the requesting package's context but
        // cannot provide evidence of a declaration selected by that package.
        if relative(&module.package_root, &module.source.path).is_none() { continue; }
        for (name, target) in &module.package_imports {
            if modules.get(*target).is_some_and(|target| {
                relative(&target.package_root, &target.source.path).is_some()
            }) {
                selected.insert((module.package_root.as_path(), name.as_str()));
            }
        }
    }
    selected
}

fn graph(build: &driver::Build, configs: &[ConsumedConfig], declarations: bool) -> Result<Graph, Issue> {
    let selected = declarations.then(|| selected_declarations(build));
    let app = &build.root;
    let configs: BTreeMap<_, _> = configs.iter().map(|input| (input.root.as_path(), input)).collect();
    let mut indexes = BTreeMap::new();
    let mut packages = Vec::new();
    let _ = package(app, app, &mut indexes, &configs, &mut packages, selected.as_ref())?;
    let mut modules = Vec::new();
    let mut package_edges = Vec::new();
    // Checked modules are stored in monotonically assigned id order.
    for module in &build.program.modules {
        let id = format!("m{}", module.id);
        let (package, kind, file) = if let Some(file) = relative(&module.package_root, &module.source.path) {
            (Some(package(app, &module.package_root, &mut indexes, &configs, &mut packages, selected.as_ref())?),
             "local", file)
        } else {
            let file = relative(Path::new("<wang-stdlib>"), &module.source.path)
                .ok_or_else(Issue::metadata)?;
            if file.strip_suffix(".wang").and_then(crate::builtin_packages::lookup).is_none() {
                return Err(Issue::metadata());
            }
            (None, "embedded", file)
        };
        let mut names: Vec<_> = module.aliases.iter().collect();
        names.sort_by(|(a, _), (b, _)| a.cmp(b));
        let imports = names.into_iter().map(|(alias, target)| Alias {
            alias: alias.clone(), target: format!("m{target}"),
        }).collect();
        for (declared, target) in &module.package_imports {
            package_edges.push(Edge { from: id.clone(), declared: declared.clone(), to: format!("m{target}") });
        }
        modules.push(Module { id, package, kind, file, imports });
    }
    Ok(Graph { entry: format!("m{}", build.program.entry), packages, modules, package_edges })
}

/// Load the existing local snapshot once, then check precisely that graph.
pub fn query(project: &Project, profile: Option<&str>) -> Result<Graph, Vec<Issue>> {
    query_inner(project, profile, false)
}

/// Include declarations from manifests consumed by the same checked load.
/// Never load another package just to report a declaration.
pub fn query_with_declarations(project: &Project, profile: Option<&str>) -> Result<Graph, Vec<Issue>> {
    query_inner(project, profile, true)
}

fn query_inner(project: &Project, profile: Option<&str>, declarations: bool) -> Result<Graph, Vec<Issue>> {
    project.validate_profile(profile).map_err(|_| {
        vec![Issue::plain("E_PACKAGE_GRAPH_PROFILE", "unknown local module profile")]
    })?;
    let mut loaded = loader::load_watch_snapshot(
        project, profile, &mut loader::ParseCache::default(), &mut loader::FailedWatchLoad::default(), true,
    ).map_err(|errors| issues(&project.root, errors, false))?;
    let configs = loaded.consumed_configs.take().ok_or_else(|| vec![Issue::metadata()])?;
    let root = loaded.root.clone();
    let build = driver::check_loaded(project, profile, loaded).map_err(|errors| issues(&root, errors, true))?;
    graph(&build, &configs, declarations).map_err(|issue| vec![issue])
}
