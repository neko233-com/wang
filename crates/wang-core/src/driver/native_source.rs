//! A filesystem-checked origin for one whole-program native object.
use std::path::Path;

use sha2::{Digest, Sha256};

use super::{check_loaded, check_loaded_with_stock_ordinary_branch, Build};
use crate::checker::{CheckedProject, ExecutorProfile};
use crate::loader;
use crate::manifest::{ModulePolicy, Project};
use crate::source::Diagnostic;

/// Owns an immutable checked program. Archives, scripts and caller-built
/// checked trees cannot supply a persistent native cache identity.
pub struct CheckedNativeSource {
    build: Build,
    fingerprint: [u8; 32],
    fragment_context: [u8; 32],
}

impl CheckedNativeSource {
    pub fn build(&self) -> &Build {
        &self.build
    }

    pub fn fingerprint(&self) -> &[u8; 32] {
        &self.fingerprint
    }

    /// Exact selected root/profile/configuration/policy context, not an
    /// executable identity. The AOT leaf lane must bind its own fresh
    /// checked module, signature and lowered operation proof.
    #[doc(hidden)]
    pub fn fragment_context(&self) -> &[u8; 32] { &self.fragment_context }

    /// Native pruning is independent of the checker. The AOT key also binds
    /// the current pruning set, including these caller-supplied exclusions.
    pub fn prune_modules(&mut self, modules: &std::collections::HashSet<String>) {
        self.build.prune_modules(modules);
    }
}

pub fn build_native_source(
    path: &Path,
    profile: Option<&str>,
) -> Result<CheckedNativeSource, Vec<Diagnostic>> {
    let project = Project::discover(path).map_err(|err| vec![Diagnostic::error_plain(err)])?;
    if let Some(name) = profile.filter(|name| !project.manifest.modules.profiles.contains_key(*name)) {
        return Err(vec![Diagnostic::error_plain(format!("unknown module profile `{name}`"))]);
    }
    let loaded = loader::load_config_snapshot(&project, profile, None)?;
    seal_native_source(&project, profile, loaded)
}

fn seal_native_source(
    project: &Project, profile: Option<&str>, mut loaded: loader::LoadedProject,
) -> Result<CheckedNativeSource, Vec<Diagnostic>> {
    let configs = loaded.consumed_configs.take().expect("native source records consumed config");
    let build = check_loaded(project, profile, loaded)?;
    let mut input = Framed(Sha256::new());
    input.bytes(b"wang-checked-native-source-v2");
    input.bytes(build.root.as_os_str().as_encoded_bytes());
    input.text(&build.name);
    input.text(&build.package_version);
    input.number(build.single_file as usize);
    if let Some(profile) = profile {
        input.number(1);
        input.text(profile);
    } else {
        input.number(0);
    }
    if let Some(allow) = &build.allowed_modules {
        input.number(1);
        input.number(allow.len());
        for name in allow { input.text(name); }
    } else {
        input.number(0);
    }
    input.number(configs.len());
    for mut config in configs {
        input.bytes(config.root.as_os_str().as_encoded_bytes());
        // Canonicalize only names interpreted as sets by authorization and
        // pruning. All other consumed fields and exact lock bytes stay bound.
        canonicalize_module_policy(&mut config.manifest.modules);
        let data = serde_json::to_vec(&config.manifest)
            .map_err(|err| vec![Diagnostic::error_plain(err.to_string())])?;
        input.bytes(&data);
        input.bytes(config.lock_digest.as_ref().map_or(&[][..], |value| value.as_slice()));
    }
    let fragment_context = input.0.clone().finalize().into();
    checked_identity(&build.program, &mut input);
    Ok(CheckedNativeSource { build, fingerprint: input.0.finalize().into(), fragment_context })
}

/// Only the local, dependency-free partition producer can create this source
/// authority. The fixed manifest and two checked sources stay open without
/// write/delete sharing until publication completes.
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub struct NativePartitionSource {
    checked: CheckedNativeSource,
    _inputs: [std::fs::File; 3],
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
impl NativePartitionSource {
    pub fn checked(&self) -> &CheckedNativeSource { &self.checked }

    pub fn verify_current(&self) -> Result<(), String> {
        // The opened read handles deny edits/replacements. The absent lock
        // is not a content or admission authority; check absence again before
        // commit. The publication caller must hold the admitted root directory.
        partition_no_lock(&self.checked.build().root)
    }
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
fn partition_no_lock(root: &Path) -> Result<(), String> {
    match std::fs::symlink_metadata(root.join("wang.lock")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err("module partition requires an absent wang.lock".into()),
    }
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub fn build_native_partition_source(
    root: &crate::project::LocalWorkspaceRoot,
) -> Result<NativePartitionSource, Vec<Diagnostic>> {
    use std::io::Read;
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    };
    const MAX_SOURCE: usize = 64 * 1024;
    let error = |message: String| vec![Diagnostic::error_code(
        None, crate::Span::default(), "E_NATIVE_PARTITION_SOURCE", message,
    )];
    let read_held = |path: &Path| -> Result<(std::fs::File, String), Vec<Diagnostic>> {
        let exact = root.admit_file(path).map_err(&error)?;
        if exact != path || path.parent() != Some(root.path()) {
            return Err(error("module partition inputs must be direct package files".into()));
        }
        let denied = || error("cannot hold exact bounded module partition input".into());
        let mut file = std::fs::File::options().read(true).share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path).map_err(|_| denied())?;
        let meta = file.metadata().map_err(|_| denied())?;
        if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
            || meta.len() > MAX_SOURCE as u64 || path.canonicalize().map_err(|_| denied())? != path
        { return Err(denied()); }
        let mut bytes = Vec::new();
        (&mut file).take(MAX_SOURCE as u64 + 1).read_to_end(&mut bytes).map_err(|_| denied())?;
        if bytes.len() > MAX_SOURCE || bytes.len() as u64 != meta.len() { return Err(denied()); }
        let text = String::from_utf8(bytes).map_err(|_| denied())?;
        Ok((file, text))
    };
    let manifest_path = root.path().join("wang.toml");
    let (manifest_file, manifest_text) = read_held(&manifest_path)?;
    let manifest = crate::manifest::Manifest::parse(&manifest_path, &manifest_text).map_err(&error)?;
    if !manifest.dependencies.is_empty() || manifest.build.is_some() {
        return Err(error("module partition admits no package dependencies or lifecycle hooks".into()));
    }
    let entry = Path::new(&manifest.package.entry);
    if entry.parent() != Some(Path::new("")) || entry.file_name().is_none()
        || entry.extension().is_none_or(|ext| ext != "wang")
    { return Err(error("module partition requires one explicit direct-child .wang entry".into())); }
    partition_no_lock(root.path()).map_err(&error)?;
    let project = Project { root: root.path().to_owned(), entry: root.path().join(entry),
        manifest, single_file: false };
    let (entry_file, entry_text) = read_held(&project.entry)?;
    let loaded = loader::load_native_partition_snapshot(&project, root)?;
    let checked = seal_native_source(&project, None, loaded)?;
    let program = &checked.build().program;
    let [first, second] = program.modules.as_slice() else {
        return Err(error("module partition requires exactly one direct file import".into()));
    };
    let (entry, provider) = if program.entry == first.id { (first, second) } else { (second, first) };
    let (provider_file, provider_text) = read_held(&provider.source.path)?;
    if entry.source.path != project.entry || checked.build().root != project.root
        || entry.source.text != entry_text || provider.source.text != provider_text
    { return Err(error("module partition source changed before input custody".into())); }
    let source = NativePartitionSource { checked, _inputs: [manifest_file, entry_file, provider_file] };
    source.verify_current().map_err(error)?;
    Ok(source)
}

/// Uncached filesystem check for the local freestanding MSVC link route.
/// No caller-provided Build, checked Arc, cached object, VM source grant or
/// reopened archive can construct this token. AOT independently admits only
/// its exact self-link route; the Build view does not convey the token.
#[doc(hidden)]
pub struct FreestandingWin64Source {
    build: Build,
}

impl FreestandingWin64Source {
    pub fn build(&self) -> &Build { &self.build }
}

/// Run the same ordinary discovery, selected-profile and loader steps before
/// sealing their exact build. No incremental parse or object cache is used.
#[doc(hidden)]
pub fn build_freestanding_win64_source(
    path: &Path, profile: Option<&str>,
) -> Result<FreestandingWin64Source, Vec<Diagnostic>> {
    let (project, loaded, executor) = prepare_freestanding_source(path, profile)?;
    let build = check_loaded_with_stock_ordinary_branch(&project, profile, loaded, executor)?;
    Ok(FreestandingWin64Source { build })
}

fn prepare_freestanding_source(
    path: &Path, profile: Option<&str>,
) -> Result<(Project, loader::LoadedProject, ExecutorProfile), Vec<Diagnostic>> {
    if !cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))
        || std::env::var_os("WANG_AOT_CC").is_some()
    {
        return Err(vec![Diagnostic::error_code(None, crate::Span::default(),
            "E_TYPED_TASK_EXECUTOR", "typed native source requires local Win64 MSVC self-link")]);
    }
    let project = Project::discover(path).map_err(|err| vec![Diagnostic::error_plain(err)])?;
    project.validate_profile(profile).map_err(|err| vec![Diagnostic::error_plain(err)])?;
    // Do not admit typed source until the exact combined freestanding code
    // generator, worker/observer and pre-output checks have been validated.
    const TYPED_FREESTANDING_EXECUTOR_READY: bool = true;
    let executor = if TYPED_FREESTANDING_EXECUTOR_READY
        && project.entry.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("wang"))
    {
        ExecutorProfile::FreestandingWin64Typed
    } else {
        ExecutorProfile::Ordinary
    };
    let loaded = loader::load(&project, profile)?;
    Ok((project, loaded, executor))
}

/// Only the exact ordinary cold Win64 backend may consume this checked role.
#[doc(hidden)]
pub struct DerivedWin64BackendSource { build: Build }

impl DerivedWin64BackendSource {
    pub fn build(&self) -> &Build { &self.build }
}

#[doc(hidden)]
pub enum Win64BackendSource {
    Stock(FreestandingWin64Source),
    Derived(DerivedWin64BackendSource),
}

impl Win64BackendSource {
    pub fn build(&self) -> &Build {
        match self { Self::Stock(source) => source.build(), Self::Derived(source) => source.build() }
    }
}

#[doc(hidden)]
pub fn build_win64_backend_source(path: &Path, profile: Option<&str>)
    -> Result<Win64BackendSource, Vec<Diagnostic>> {
    let (project, loaded, executor) = prepare_freestanding_source(path, profile)?;
    if crate::checker::has_builtin_derive_request(&loaded.modules) {
        let build = super::check_loaded_with_builtin_derives(&project, profile, loaded)?;
        if !build.program.uses_source_derives() || build.program.uses_typed_tasks() {
            return Err(vec![Diagnostic::error_code(None, crate::Span::default(),
                "E_DERIVE_NATIVE", "source derives require ordinary freestanding Win64 AOT")]);
        }
        Ok(Win64BackendSource::Derived(DerivedWin64BackendSource { build }))
    } else {
        let build = check_loaded_with_stock_ordinary_branch(&project, profile, loaded, executor)?;
        Ok(Win64BackendSource::Stock(FreestandingWin64Source { build }))
    }
}

/// Explicit one-file authorization for the uncached cold native route only.
#[doc(hidden)]
pub fn build_win64_backend_with_derive_selector(
    path: &Path, profile: Option<&str>, selector_path: &Path, selector_sha256: &str,
) -> Result<Win64BackendSource, Vec<Diagnostic>> {
    let refused = |message| vec![Diagnostic::error_code(None, crate::Span::default(),
        "E_DERIVE_SELECTOR", message)];
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    {
        if std::env::var_os("WANG_AOT_CC").is_some() {
            return Err(refused("the pinned selector requires the fixed local Win64 MSVC self-linker"));
        }
        let project = Project::discover(path).map_err(|err| vec![Diagnostic::error_plain(err)])?;
        project.validate_profile(profile).map_err(|err| vec![Diagnostic::error_plain(err)])?;
        if project.manifest.build.is_some() {
            return Err(refused("a pinned selector cannot run with package build hooks"));
        }
        use crate::checker::derive_selector::{check_pinned, MAX_SOURCE};
        let source = crate::manifest::store::read_explicit_derive_selector(
            selector_path, selector_sha256, MAX_SOURCE,
        ).map_err(|_| refused("cannot read the exact held local selector or SHA-256 does not match"))?;
        let selector = check_pinned(&source).ok_or_else(|| refused(
            "expected one Wang fn Select(field: bool) -> bool returning only the parameter or a bool literal with optional !",
        ))?;
        let loaded = loader::load(&project, profile)?;
        let build = super::check_loaded_with_derives(&project, profile, loaded, Some(&selector))?;
        if !build.program.uses_source_derives() || build.program.uses_typed_tasks() {
            return Err(refused("the pinned selector requires an ordinary Win64 native derive source"));
        }
        Ok(Win64BackendSource::Derived(DerivedWin64BackendSource { build }))
    }
    #[cfg(not(all(windows, target_arch = "x86_64", target_env = "msvc")))]
    {
        let _ = (path, profile, selector_path, selector_sha256);
        Err(refused("the pinned selector requires the local Win64 MSVC native backend"))
    }
}

fn canonicalize_module_policy(policy: &mut ModulePolicy) {
    fn set_order(names: &mut Vec<String>) {
        names.sort_unstable();
        names.dedup();
    }

    set_order(&mut policy.allow);
    set_order(&mut policy.deny);
    for profile in policy.profiles.values_mut() {
        set_order(&mut profile.allow);
        set_order(&mut profile.deny);
    }
}

struct Framed(Sha256);

impl Framed {
    fn bytes(&mut self, bytes: &[u8]) {
        self.number(bytes.len());
        self.0.update(bytes);
    }

    fn text(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }

    fn number(&mut self, number: usize) {
        self.0.update((number as u64).to_le_bytes());
    }
}

fn checked_identity(program: &CheckedProject, input: &mut Framed) {
    input.number(program.entry);
    input.number(program.modules.len());
    for module in &program.modules {
        input.number(module.id);
        input.bytes(module.source.path.as_os_str().as_encoded_bytes());
        input.bytes(module.package_root.as_os_str().as_encoded_bytes());
        input.number(module.is_dep as usize);
        input.text(&module.source.text);
        let mut sorted: Vec<_> = module.aliases.iter().collect();
        sorted.sort_unstable_by(|a, b| a.0.cmp(b.0));
        input.number(sorted.len());
        for (alias, target) in sorted {
            input.text(alias);
            input.number(*target);
        }
        input.number(module.package_imports.len());
        for (name, target) in &module.package_imports {
            input.text(name);
            input.number(*target);
        }
    }
    // Expression IDs and qualified source keys are meaningful only inside
    // the entire ordered graph above. The AOT key binds the exact CLI image.
    input.number(program.types.len());
    for ty in &program.types { input.text(&ty.key()); }
    input.number(program.resolutions.len());
    for res in &program.resolutions {
        // Res is a derived, ordered projection (no maps or lazy IR).
        // This is private, compiler-image-bound data, never a public ABI ID.
        input.text(&format!("{res:?}"));
    }
    let mut functions: Vec<_> = program.functions.iter().collect();
    functions.sort_unstable_by(|a, b| a.0.cmp(b.0));
    input.number(functions.len());
    for (key, fun) in functions {
        input.text(key);
        input.number(fun.params.len());
        for (name, ty) in &fun.params {
            input.text(name);
            input.text(&ty.key());
        }
        input.number(fun.take_params.len());
        for &param in fun.take_params.iter() { input.number(param); }
        input.text(&fun.ret.key());
        input.number(program.may_unwind_fallible_task(key) as usize);
    }
    let mut structs: Vec<_> = program.structs.iter().collect();
    structs.sort_unstable_by(|a, b| a.0.cmp(b.0));
    input.number(structs.len());
    for (key, def) in structs {
        input.text(key);
        input.number(def.is_value as usize);
        input.number(def.fields.len());
        for (name, ty, _) in &def.fields {
            input.text(name);
            input.text(&ty.key());
        }
        input.number(def.implements.len());
        for key in &def.implements { input.text(key); }
    }
    let globals: Vec<_> = program.globals_in_initialization_order().collect();
    input.number(globals.len());
    for global in globals {
        input.text(&global.key);
        input.text(&global.ty.key());
    }
}
