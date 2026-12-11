use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::ast::{ImportPath, Item};
use crate::checker::{self, CheckedProject, ModuleUnit};
use crate::loader;
use crate::manifest::Project;
use crate::parser;
use crate::source::{Diagnostic, SourceFile};

pub struct Build {
    pub program: Arc<CheckedProject>,
    /// Modules permitted by the project policy under the selected profile.
    /// `None` means unrestricted (open default policy).
    pub allowed_modules: Option<BTreeSet<String>>,
    /// Modules stripped from the AOT product: the manifest `deny` set under
    /// the selected profile, unioned with any caller-supplied prune list.
    /// The AOT backend skips their function bodies, module init and static
    /// data; a reference to one is a compile-time error, never a link error.
    pub pruned_modules: BTreeSet<String>,
    /// Source files and manifests that participate in this build.
    pub files: Vec<PathBuf>,
    pub root: PathBuf,
    pub name: String,
    pub single_file: bool,
}

impl Build {
    /// Record additional modules to prune from the AOT product. Unioned
    /// with the manifest deny set already captured at build time.
    pub fn prune_modules(&mut self, modules: &HashSet<String>) {
        self.pruned_modules.extend(modules.iter().cloned());
    }
}

pub fn build(path: &Path) -> Result<Build, Vec<Diagnostic>> {
    let project = Project::discover(path).map_err(|e| vec![Diagnostic::error_plain(e)])?;
    build_project(&project, None)
}

pub fn build_project(project: &Project, profile: Option<&str>) -> Result<Build, Vec<Diagnostic>> {
    let loaded = loader::load(project, profile)?;
    let files = loaded.files.clone();
    let root = loaded.root.clone();
    let name = loaded.manifest.package.name.clone();
    let allowed = project.manifest.modules.effective_allow(profile);
    let allowed_arg = (!project.manifest.modules.is_default()).then_some(&allowed);
    let pruned = project.manifest.modules.effective_deny(profile);
    let program = checker::check(loaded.modules, loaded.entry, allowed_arg)?;
    Ok(Build {
        program: Arc::new(program),
        allowed_modules: allowed_arg.cloned(),
        pruned_modules: pruned,
        files,
        root,
        name,
        single_file: project.single_file,
    })
}

/// Build a program entirely from in-memory sources. This is the entry point
/// used by the WebAssembly runtime, where there is no filesystem. A source map
/// name is a forward-slash relative path such as `main.wang` or `lib/math.wang`.
pub fn build_sources(
    entry_name: &str,
    sources: &[(String, String)],
) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    build_sources_with_links(entry_name, sources, &HashMap::new())
}

/// Like [`build_sources`], but package imports are resolved through an explicit
/// link table. `.wanglib` archives use this to stay self-contained even when the
/// original project used git/path package dependencies.
pub fn build_sources_with_links(
    entry_name: &str,
    sources: &[(String, String)],
    links: &HashMap<(String, String), String>,
) -> Result<Arc<CheckedProject>, Vec<Diagnostic>> {
    let mut available = HashMap::new();
    for (name, source) in sources {
        available.insert(normalize_name(name), source.clone());
    }
    for package in crate::builtin_packages::all() {
        available.insert(package.name.to_string(), package.source.to_string());
    }
    let entry_name = normalize_name(entry_name);
    if !available.contains_key(&entry_name) {
        return Err(vec![Diagnostic::error_plain(format!(
            "bundle is missing entry `{}`",
            entry_name
        ))]);
    }

    let mut modules: Vec<ModuleUnit> = Vec::new();
    let mut ids: HashMap<String, usize> = HashMap::new();
    let mut diagnostics = Vec::new();
    let mut imports_by_module: Vec<Vec<(ImportPath, Option<String>, crate::source::Span)>> =
        Vec::new();

    fn load(
        name: &str,
        available: &HashMap<String, String>,
        links: &HashMap<(String, String), String>,
        modules: &mut Vec<ModuleUnit>,
        ids: &mut HashMap<String, usize>,
        imports_by_module: &mut Vec<Vec<(ImportPath, Option<String>, crate::source::Span)>>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<usize> {
        if let Some(&id) = ids.get(name) {
            return Some(id);
        }
        let Some(text) = available.get(name) else {
            diagnostics.push(Diagnostic::error_plain(format!(
                "cannot load `{}`: not present in the bundle",
                name
            )));
            return None;
        };
        let source = SourceFile::new(PathBuf::from(name), text.clone());
        let module_name = name.to_string();
        let source_for_errors = source.clone();
        let (ast, mut parse_diagnostics) = parser::parse_file(source.clone());
        let has_errors = crate::source::has_errors(&parse_diagnostics);
        diagnostics.append(&mut parse_diagnostics);
        let id = modules.len();
        let imports = ast
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Import(import) => {
                    Some((import.path.clone(), import.alias.clone(), import.span))
                }
                _ => None,
            })
            .collect();
        modules.push(ModuleUnit {
            id,
            path: name.to_string(),
            source,
            ast,
            aliases: HashMap::new(),
            package_root: PathBuf::from("."),
            is_dep: false,
        });
        ids.insert(name.to_string(), id);
        imports_by_module.push(imports);
        if has_errors {
            return Some(id);
        }
        let imports = imports_by_module[id].clone();
        let mut aliases = HashMap::new();
        for (path, alias, span) in imports {
            match path {
                ImportPath::File(path) => {
                    let target = normalize_relative(name, &path);
                    let Some(target_id) = load(
                        &target,
                        available,
                        links,
                        modules,
                        ids,
                        imports_by_module,
                        diagnostics,
                    ) else {
                        continue;
                    };
                    let alias = alias.unwrap_or_else(|| {
                        Path::new(&path)
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("module")
                            .to_string()
                    });
                    aliases.insert(alias, target_id);
                }
                ImportPath::Package(name) => {
                    let target = if let Some(target) = links.get(&(module_name.clone(), name.clone()))
                    {
                        target.clone()
                    } else if crate::builtin_packages::lookup(&name).is_some() {
                        name.clone()
                    } else {
                        diagnostics.push(Diagnostic::error(
                            Some(source_for_errors.clone()),
                            span,
                            format!(
                                "package import `{}` is not linked in this bundle; rebuild the library with `wang build-lib`",
                                name
                            ),
                        ));
                        continue;
                    };
                    let Some(target_id) = load(
                        &target,
                        available,
                        links,
                        modules,
                        ids,
                        imports_by_module,
                        diagnostics,
                    ) else {
                        continue;
                    };
                    aliases.insert(alias.unwrap_or(name), target_id);
                }
            }
        }
        modules[id].aliases = aliases;
        Some(id)
    }

    let entry = load(
        &entry_name,
        &available,
        links,
        &mut modules,
        &mut ids,
        &mut imports_by_module,
        &mut diagnostics,
    );
    let Some(entry) = entry else {
        return Err(diagnostics);
    };
    if crate::source::has_errors(&diagnostics) {
        return Err(diagnostics);
    }
    checker::check(modules, entry, None).map(Arc::new)
}

fn normalize_name(name: &str) -> String {
    name.replace('\\', "/").trim_start_matches("./").to_string()
}

fn normalize_relative(base: &str, path: &str) -> String {
    let mut parts: Vec<&str> = base
        .split('/')
        .filter(|p| !p.is_empty())
        .collect();
    parts.pop();
    let path = path.replace('\\', "/");
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}
