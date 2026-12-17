//! Win64-only prepared source consumer. The outer owner provisions the
//! private store and binds the actual project directory, release and explicit
//! enable. This module has no public selector, lock writer or approval issuer.
use super::{LoadedProject, OfflineLeafInput};
use crate::{
    manifest::{portable_release::{activation_lock, range_plan::require_ordinary_leaf_without_range_metadata,
        ApprovedGitRelease, ExplicitProjectEnable,
        ProjectBindingPlan, ProjectLockSnapshot}, store::HeldModuleTree,
        Manifest, Project},
    parser, project::LocalWorkspaceRoot, source::{Diagnostic, SourceFile, Span},
};
use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{ErrorKind, Read},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Component, Path, PathBuf, Prefix},
    sync::Arc,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileInformationByHandle, GetFinalPathNameByHandleW, GetVolumeInformationByHandleW,
    BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE,
};

const MANIFEST_CAP: usize = 64 * 1024;
const SOURCE_CAP: usize = 1024 * 1024;
const LOCK_CAP: usize = 1024 * 1024;
const SCOPE: &str = "E_STORE_MODULE_SCOPE";
const STALE: &str = "E_STORE_MODULE_STALE";
const CONTENT: &str = "E_STORE_MODULE_CONTENT";

type Failure = Vec<Diagnostic>;
fn deny(code: &'static str, message: &'static str) -> Failure {
    vec![Diagnostic::error_code(None, Span::default(), code, message)]
}

// This first private consumer deliberately has a small language surface.
// Scan every parsed declaration in both loaded sources before checker
// specialization can discard dormant templates or method containers.
pub(crate) fn require_plain_ast(loaded: &LoadedProject) -> Result<(), Failure> {
    require_plain_units(&loaded.modules)
}

pub(crate) fn require_plain_units(modules: &[crate::checker::ModuleUnit]) -> Result<(), Failure> {
    use crate::ast::{Block, Expr, ExprKind, Item, Stmt};
    enum Part<'a> { Block(&'a Block), Expression(&'a Expr) }
    let mut pending = Vec::new();
    let refused = || deny(SCOPE, "offline module run only admits plain synchronous free functions and scalar source");
    for module in modules {
        for item in &module.ast.items {
            match item {
                Item::Import(_) => {}
                Item::Fn(function) if !function.is_extern() && function.dll.is_none() && !function.is_async
                    && function.type_params.is_empty() && function.annotations.is_empty() =>
                {
                    pending.push(Part::Block(function.body.as_ref().ok_or_else(refused)?));
                }
                // Abstract interface declarations are not external functions;
                // interfaces and method/type containers are simply outside this first slice.
                _ => return Err(refused()),
            }
        }
    }
    while let Some(part) = pending.pop() {
        match part {
            Part::Block(block) => for statement in &block.stmts {
                match statement {
                    Stmt::Let { init, .. } | Stmt::Expr(init) => pending.push(Part::Expression(init)),
                    Stmt::Assign { target, value, .. } => {
                        pending.push(Part::Expression(target));
                        pending.push(Part::Expression(value));
                    }
                    Stmt::If { cond, then_block, else_block, .. } => {
                        pending.push(Part::Expression(cond));
                        pending.push(Part::Block(then_block));
                        if let Some(block) = else_block { pending.push(Part::Block(block)); }
                    }
                    Stmt::While { cond, body, .. } => {
                        pending.push(Part::Expression(cond));
                        pending.push(Part::Block(body));
                    }
                    Stmt::For { start, end, body, .. } => {
                        pending.push(Part::Expression(start));
                        pending.push(Part::Expression(end));
                        pending.push(Part::Block(body));
                    }
                    Stmt::Block(block) => pending.push(Part::Block(block)),
                    Stmt::Return { value, .. } => {
                        if let Some(value) = value { pending.push(Part::Expression(value)); }
                    }
                    Stmt::Break(_) | Stmt::Continue(_) => {}
                    Stmt::Spawn { .. } => return Err(refused()),
                }
            },
            Part::Expression(expression) => match &expression.kind {
                ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Ident(_) => {}
                ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => pending.push(Part::Expression(expr)),
                ExprKind::Field { base, .. } => pending.push(Part::Expression(base)),
                ExprKind::Binary { left, right, .. } => {
                    pending.push(Part::Expression(left));
                    pending.push(Part::Expression(right));
                }
                ExprKind::Call { callee, args } => {
                    pending.push(Part::Expression(callee));
                    pending.extend(args.iter().map(Part::Expression));
                }
                // This includes Await, template expressions and unadmitted forms.
                _ => return Err(refused()),
            }
        }
    }
    Ok(())
}

pub(crate) fn require_plain_program(checked: &crate::checker::CheckedProject) -> Result<(), Failure> {
    use crate::checker::Res;
    if checked.is_hosted_source_only() || checked.uses_typed_tasks() || checked.uses_resumable_tasks()
        || checked.uses_deadline_tasks() || checked.uses_channel_pair_select()
        || !checked.globals.is_empty()
        || checked.functions.values().any(|f| f.body.is_none() || f.is_extern || f.dll.is_some() || f.is_async)
        // In particular no builtin is admitted: a declared package alias
        // with the same text as a builtin namespace is not a host grant.
        || checked.resolutions.iter().any(|res| !matches!(res,
            Res::None | Res::Compute { .. } | Res::FnRef { .. } |
            Res::Fn { is_extern: false, dll: None, .. }))
    {
        return Err(deny(SCOPE, "offline module run cannot use foreign functions, builtin capabilities or special executors"));
    }
    Ok(())
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Id { volume: u32, file: u64 }

fn id(handle: &File, directory: bool) -> Result<Id, Failure> {
    let mut stat = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: live borrowed native handle and writable correctly typed POD.
    if unsafe { GetFileInformationByHandle(handle.as_raw_handle(), &mut stat) } == 0
        || (stat.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
        || stat.dwFileAttributes & (FILE_ATTRIBUTE_OFFLINE | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || (!directory && (stat.nNumberOfLinks != 1 || stat.dwFileAttributes & FILE_ATTRIBUTE_SPARSE_FILE != 0))
    {
        return Err(deny(SCOPE, "expected an ordinary admitted project object"));
    }
    let file = (u64::from(stat.nFileIndexHigh) << 32) | u64::from(stat.nFileIndexLow);
    if file == 0 { return Err(deny(SCOPE, "project object has no local file identity")); }
    Ok(Id { volume: stat.dwVolumeSerialNumber, file })
}

fn hold_root(owner: &LocalWorkspaceRoot) -> Result<(File, Id), Failure> {
    if LocalWorkspaceRoot::open(owner.path()).ok().as_ref().map(LocalWorkspaceRoot::path) != Some(owner.path()) {
        return Err(deny(SCOPE, "expected the exact approved project directory"));
    }
    let root = File::options().read(true).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(owner.path()).map_err(|_| deny(SCOPE, "cannot hold the approved project directory"))?;
    let identity = id(&root, true)?;
    Ok((root, identity))
}


struct LockedDirectory { path: PathBuf, file: File, id: Id }

// Read custody only for an already selected root. This neither establishes
// account policy nor claims the project's ACL is safe for a durable writer.
struct LockedLineage(Vec<LockedDirectory>);

impl LockedDirectory {
    fn open(path: PathBuf) -> Result<Self, Failure> {
        let bad = || deny(SCOPE, "cannot hold exact local project ancestry for locked check");
        let file = File::options().read(true).share_mode(FILE_SHARE_READ)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path).map_err(|_| bad())?;
        let identity = id(&file, true)?;
        let directory = Self { path, file, id: identity };
        directory.check()?;
        Ok(directory)
    }

    fn check(&self) -> Result<(), Failure> {
        let mut path = [0u16; 513];
        // SAFETY: live borrowed directory handle and bounded UTF-16 buffer;
        // zero selects the complete normalized DOS-volume path.
        let n = unsafe { GetFinalPathNameByHandleW(self.file.as_raw_handle(), path.as_mut_ptr(),
            path.len() as u32, 0) } as usize;
        if n == 0 || n >= path.len() || id(&self.file, true)? != self.id
            || !self.path.as_os_str().encode_wide().eq(path[..n].iter().copied())
        { return Err(deny(STALE, "locked project directory identity changed")); }
        Ok(())
    }
}

impl LockedLineage {
    fn open(owner: &LocalWorkspaceRoot) -> Result<Self, Failure> {
        let bad = || deny(SCOPE, "locked check requires an admitted exact local NTFS project");
        let path = owner.path();
        let mut parts = path.components();
        let Some(Component::Prefix(prefix)) = parts.next() else { return Err(bad()); };
        let Prefix::VerbatimDisk(drive) = prefix.kind() else { return Err(bad()); };
        if path.as_os_str().encode_wide().count() > 480 || parts.next() != Some(Component::RootDir)
            || !parts.all(|part| matches!(part, Component::Normal(_)))
        { return Err(bad()); }
        let root = [u16::from(drive), u16::from(b':'), u16::from(b'\\'), 0];
        // SAFETY: this is one exact NUL-terminated local drive root spelling.
        if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 { return Err(bad()); }
        let mut parents = path.ancestors().filter(|p| p.is_absolute()).take(33).collect::<Vec<_>>();
        if !(2..=32).contains(&parents.len()) { return Err(bad()); }
        parents.reverse();
        let mut lineage = Self(Vec::with_capacity(parents.len()));
        for path in parents { lineage.push(path)?; }
        let volume = lineage.0.first().ok_or_else(bad)?;
        let mut kind = [0u16; 16];
        // SAFETY: live fixed drive handle and correctly sized writable
        // filesystem name buffer; all optional extra outputs omitted.
        let ok = unsafe { GetVolumeInformationByHandleW(volume.file.as_raw_handle(),
            std::ptr::null_mut(), 0, std::ptr::null_mut(), std::ptr::null_mut(),
            std::ptr::null_mut(), kind.as_mut_ptr(), kind.len() as u32) };
        if ok == 0 || kind[..5] != [78, 84, 70, 83, 0] { return Err(bad()); }
        Ok(lineage)
    }

    fn push(&mut self, path: &Path) -> Result<(), Failure> {
        let directory = LockedDirectory::open(path.to_owned())?;
        if self.0.last().is_some_and(|parent| path.parent() != Some(parent.path.as_path())
            || directory.id.volume != parent.id.volume)
        { return Err(deny(SCOPE, "locked project directory is not an exact held child")); }
        self.0.push(directory);
        Ok(())
    }

    fn hold_entry_parents(&mut self, entry: &Path) -> Result<(), Failure> {
        let bad = || deny(SCOPE, "locked source entry is outside its held project lineage");
        if entry.as_os_str().encode_wide().count() > 512 { return Err(bad()); }
        let mut directory = self.0.last().ok_or_else(bad)?.path.clone();
        let relative = entry.strip_prefix(&directory).map_err(|_| bad())?;
        let mut parts = relative.components().peekable();
        while let Some(part) = parts.next() {
            let Component::Normal(name) = part else { return Err(bad()); };
            if parts.peek().is_none() { break; }
            if self.0.len() == 48 { return Err(bad()); }
            directory.push(name);
            self.push(&directory)?;
        }
        Ok(())
    }

    fn check(&self) -> Result<(), Failure> {
        for directory in &self.0 { directory.check()?; }
        Ok(())
    }
}

struct Input { handle: File, id: Id, bytes: Vec<u8> }

fn hold_input(
    owner: &LocalWorkspaceRoot, root: Id, path: &Path, cap: usize, optional: bool,
) -> Result<Option<Input>, Failure> {
    let bad = || deny(SCOPE, "cannot hold an exact bounded project input");
    if owner.admit_file(path).ok().as_deref() != Some(path) { return Err(bad()); }
    let mut file = match File::options().read(true).share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)
    {
        Ok(file) => file,
        Err(error) if optional && error.kind() == ErrorKind::NotFound
            && fs::symlink_metadata(path).is_err_and(|again| again.kind() == ErrorKind::NotFound) =>
            return Ok(None),
        Err(_) => return Err(bad()),
    };
    let identity = id(&file, false)?;
    if identity.volume != root.volume || path.canonicalize().ok().as_deref() != Some(path)
        || file.metadata().map_err(|_| bad())?.len() > cap as u64
    { return Err(bad()); }
    let mut bytes = Vec::new();
    (&mut file).take(cap as u64 + 1).read_to_end(&mut bytes).map_err(|_| bad())?;
    if bytes.len() > cap || file.metadata().map_err(|_| bad())?.len() != bytes.len() as u64
        || id(&file, false)? != identity
    { return Err(bad()); }
    Ok(Some(Input { handle: file, id: identity, bytes }))
}

fn require_relative_source(text: &str) -> Result<(), Failure> {
    if !text.ends_with(".wang") || text.len() > 240 || text.split('/').count() > 16
        || !text.split('/').all(|part| !part.is_empty() && part.len() <= 96
            && !part.starts_with('.') && !part.ends_with('.')
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)))
    {
        return Err(deny(SCOPE, "expected one exact portable relative Wang entry"));
    }
    Ok(())
}

fn require_project_entry_owner(owner: &LocalWorkspaceRoot, entry: &Path) -> Result<(), Failure> {
    if owner.admit_file(entry).ok().as_deref() != Some(entry) {
        return Err(deny(SCOPE, "expected the exact project entry"));
    }
    for directory in entry.ancestors().skip(1).take_while(|path| *path != owner.path()) {
        for name in ["wang.toml", "wang.project.toml"] {
            let marker = directory.join(name);
            if !fs::symlink_metadata(&marker).is_err_and(|error| error.kind() == ErrorKind::NotFound) {
                return Err(deny(SCOPE, "project entry crosses an undeclared nested boundary"));
            }
        }
    }
    Ok(())
}

fn parse_manifest(path: &Path, bytes: &[u8], code: &'static str) -> Result<Manifest, Failure> {
    let text = std::str::from_utf8(bytes).map_err(|_| deny(code, "selected manifest is not UTF-8"))?;
    Manifest::parse(path, text).map_err(|_| deny(code, "selected manifest is invalid"))
}

// This empty selector is only a placeholder in the private fixture/project
// adapter. It is not a public or persisted store selector; old resolution
// cannot use it as a filesystem or Git dependency.
fn exact_private_declared_leaf(manifest: &Input, alias: &str) -> bool {
    std::str::from_utf8(&manifest.bytes).ok()
        .and_then(|text| toml::from_str::<toml::Value>(text).ok())
        .and_then(|raw| raw.get("dependencies").and_then(toml::Value::as_table).map(|entries|
            entries.len() == 1 && entries.get(alias).and_then(toml::Value::as_table)
                .is_some_and(|entry| entry.is_empty())))
        .unwrap_or(false)
}

/// One actual project chosen during explicit invocation. A logical binding
/// plan is consumed, not a grant to any other root with equal bytes. Disk
/// publication, public lock/wire formats and account trust remain separate.
pub(crate) struct PreparedOfflineLeaf<'owner, 'store> {
    owner: LocalWorkspaceRoot,
    root: File,
    root_id: Id,
    project: Project,
    profile: Option<String>,
    plan: ProjectBindingPlan,
    approval: &'owner ApprovedGitRelease,
    tree: &'owner HeldModuleTree<'store>,
    local_manifest: Input,
    local_lock: Option<Input>,
    local_entry: Input,
    leaf_manifest: Vec<u8>,
    leaf: OfflineLeafInput,
}

impl<'owner, 'store> PreparedOfflineLeaf<'owner, 'store> {
    pub(crate) fn prepare(
        approved_project: LocalWorkspaceRoot, profile: Option<&str>, plan: ProjectBindingPlan,
        approval: &'owner ApprovedGitRelease, tree: &'owner HeldModuleTree<'store>,
    ) -> Result<Self, Failure> {
        Self::prepare_inner(approved_project, profile, plan, approval, tree, None, LockAdmission::Observe)
    }

    fn prepare_inner(
        approved_project: LocalWorkspaceRoot, profile: Option<&str>, plan: ProjectBindingPlan,
        approval: &'owner ApprovedGitRelease, tree: &'owner HeldModuleTree<'store>,
        mut locked_lineage: Option<&mut LockedLineage>, lock_admission: LockAdmission,
    ) -> Result<Self, Failure> {
        if plan.pin() != approval.pin() || approval.pin().content_digest() != tree.content_id().as_bytes() {
            return Err(deny(SCOPE, "exact binding, approved release and tree disagree"));
        }
        tree.require_disjoint_project(&approved_project)
            .map_err(|_| deny(SCOPE, "module tree is not disjoint from this project"))?;
        let (root, root_id) = hold_root(&approved_project)?;
        if locked_lineage.as_ref().is_some_and(|lineage|
            lineage.0.last().is_none_or(|dir| dir.id != root_id || dir.path.as_path() != approved_project.path()))
        { return Err(deny(STALE, "locked project root does not match held ancestry")); }
        let location = approved_project.path();
        let named = |leaf: &str, cap: usize, optional| hold_input(
            &approved_project, root_id, &location.join(leaf), cap, optional);
        let local_manifest = named("wang.toml", MANIFEST_CAP, false)?
            .ok_or_else(|| deny(SCOPE, "missing project manifest"))?;
        let local_lock = if lock_admission == LockAdmission::RequireV5 {
            let lock = named("wang.lock", activation_lock::MAX_LOCK_BYTES, false)?
                .ok_or_else(|| deny(SCOPE, "an exact v5 module lock is required"))?;
            activation_lock::verify_existing(&lock.bytes, &local_manifest.bytes, &plan, approval, tree)
                .map_err(|_| deny("E_STORE_MODULE_LOCK", "held project lock does not match an exact independently approved module selection"))?;
            Some(lock)
        } else {
            let lock = if lock_admission == LockAdmission::RequireAbsent {
                require_no_project_lock(&approved_project)?;
                None
            } else {
                named("wang.lock", LOCK_CAP, true)?
            };
            plan.verify_current(&local_manifest.bytes, lock.as_ref().map(|input| input.bytes.as_slice()))
                .map_err(|_| deny(STALE, "project declaration or prior lock bytes changed"))?;
            lock
        };
        let manifest = parse_manifest(Path::new("wang.toml"), &local_manifest.bytes, SCOPE)?;
        require_relative_source(&manifest.package.entry)?;
        let project = Project {
            root: location.to_owned(), entry: manifest.entry_path(location),
            manifest, single_file: false,
        };
        let alias = plan.alias();
        let allowed = project.manifest.modules.effective_allow(profile);
        if !exact_private_declared_leaf(&local_manifest, alias)
            || project.manifest.build.is_some() || project.validate_profile(profile).is_err()
            || allowed.len() != 1 || !allowed.contains(alias)
        {
            return Err(deny(SCOPE, "expected one explicitly enabled direct dependency and no other capabilities"));
        }

        if let Some(lineage) = locked_lineage.as_mut() {
            lineage.hold_entry_parents(&project.entry)?;
        }
        require_project_entry_owner(&approved_project, &project.entry)?;
        let local_entry = named(&project.manifest.package.entry, SOURCE_CAP, false)?
            .ok_or_else(|| deny(SCOPE, "missing project entry"))?;
        let leaf_manifest = tree.read_member("wang.toml", MANIFEST_CAP as u64)
            .map_err(|_| deny(CONTENT, "cannot verify the indexed module manifest"))?;
        // Range metadata declares planning-only edges. The ordinary
        // one-leaf route cannot independently bind or replay them.
        require_ordinary_leaf_without_range_metadata(&leaf_manifest)
            .map_err(|message| deny(CONTENT, message))?;
        // Include the approval transcript, not the shared content digest
        // alone, in the module owner identity used by the checker.
        let logical = PathBuf::from("<wang-module-store>").join(hex::encode(approval.pin().release_sha256()));
        let manifest = parse_manifest(&logical.join("wang.toml"), &leaf_manifest, CONTENT)?;
        let route = approval.pin().route();
        if manifest.package.name != route.module() || manifest.package.version != route.version()
            || !manifest.dependencies.is_empty() || manifest.build.is_some()
            || !manifest.modules.is_default() || manifest.package.stable_id.is_some()
        {
            return Err(deny(CONTENT, "the indexed manifest is not the exact approved source-only leaf"));
        }
        require_relative_source(&manifest.package.entry)?;
        let raw = tree.read_member(&manifest.package.entry, SOURCE_CAP as u64)
            .map_err(|_| deny(CONTENT, "cannot verify the indexed module entry"))?;
        let text = String::from_utf8(raw).map_err(|_| deny(CONTENT, "indexed module entry is not UTF-8"))?;
        let leaf = OfflineLeafInput {
            alias: alias.to_owned(), path: manifest.entry_path(&logical), logical, manifest, text,
        };
        Ok(Self {
            owner: approved_project, root, root_id, project, profile: profile.map(str::to_owned),
            plan, approval, tree, local_manifest, local_lock, local_entry, leaf_manifest, leaf,
        })
    }

    pub(crate) fn project(&self) -> &Project { &self.project }
    pub(crate) fn profile(&self) -> Option<&str> { self.profile.as_deref() }

    pub(crate) fn load(&self) -> Result<LoadedProject, Failure> {
        let text = std::str::from_utf8(&self.local_entry.bytes)
            .map_err(|_| deny(SCOPE, "project entry is not UTF-8"))?;
        let source = SourceFile::new(self.project.entry.clone(), text);
        let (ast, diagnostics) = parser::parse_file(Arc::clone(&source));
        if crate::source::has_errors(&diagnostics) { return Err(diagnostics); }
        super::load_mode_with_workspace(
            self.project(), self.profile(), Some((source, ast)), None,
            super::LoadMode::LocalOnly, None, Some(&self.owner), None, Some(&self.leaf),
        )
    }

    // Before returning checked source or handing it directly to the VM,
    // reprove the actual held objects and observed absence, not a supplied
    // digest label. This is not a writable editor lock or a durable CAS.
    pub(crate) fn require_current(
        &self, checked: &crate::checker::CheckedProject, allowed: Option<&BTreeSet<String>>,
    ) -> Result<(), Failure> {
        let stale = || deny(STALE, "approved project or checked module inputs changed");
        let (_, root_now) = hold_root(&self.owner).map_err(|_| stale())?;
        if root_now != self.root_id || id(&self.root, true).ok() != Some(self.root_id)
            || self.plan.pin() != self.approval.pin()
            || self.approval.pin().content_digest() != self.tree.content_id().as_bytes()
            || self.tree.require_disjoint_project(&self.owner).is_err()
            || !allowed.is_some_and(|set| set.len() == 1 && set.contains(&self.leaf.alias))
        { return Err(stale()); }
        let current = |path: &Path, cap, was: Option<&Input>| {
            let now = hold_input(&self.owner, self.root_id, path, cap, was.is_none()).map_err(|_| stale())?;
            match (now.as_ref(), was) {
                (None, None) => Ok(()),
                (Some(now), Some(was)) if now.id == was.id && now.bytes == was.bytes
                    && id(&was.handle, false).ok() == Some(was.id) => Ok(()),
                _ => Err(stale()),
            }
        };
        current(&self.owner.path().join("wang.toml"), MANIFEST_CAP, Some(&self.local_manifest))?;
        current(&self.project.entry, SOURCE_CAP, Some(&self.local_entry))?;
        self.plan.verify_current(&self.local_manifest.bytes, self.local_lock.as_ref().map(|f| f.bytes.as_slice()))
            .map_err(|_| stale())?;
        let child_manifest = self.tree.read_member("wang.toml", MANIFEST_CAP as u64).map_err(|_| stale())?;
        let child_source = self.tree.read_member(&self.leaf.manifest.package.entry, SOURCE_CAP as u64)
            .map_err(|_| stale())?;
        if child_manifest != self.leaf_manifest || child_source.as_slice() != self.leaf.text.as_bytes() {
            return Err(stale());
        }
        let root = checked.modules.get(checked.entry).ok_or_else(stale)?;
        if checked.modules.len() != 2 || !root.is_dep || root.source.path != self.project.entry
            || root.package_root != self.project.root || root.source.text.as_bytes() != self.local_entry.bytes.as_slice()
            || root.package_imports.len() != 1 || root.package_imports[0].0 != self.leaf.alias
        { return Err(stale()); }
        let child = checked.modules.get(root.package_imports[0].1).ok_or_else(stale)?;
        if !child.is_dep || child.source.path != self.leaf.path || child.package_root != self.leaf.logical
            || child.source.text != self.leaf.text || !child.package_imports.is_empty()
        { return Err(stale()); }
        // Check witnessed absences last, after the bounded store rereads.
        // Creation after this observation is outside the quiescent scope.
        require_project_entry_owner(&self.owner, &self.project.entry).map_err(|_| stale())?;
        current(&self.owner.path().join("wang.lock"), LOCK_CAP, self.local_lock.as_ref())?;
        Ok(())
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum LockAdmission { Observe, RequireAbsent, RequireV5 }

fn require_no_project_lock(owner: &LocalWorkspaceRoot) -> Result<(), Failure> {
    let lock = owner.path().join("wang.lock");
    if owner.admit_file(&lock).ok().as_deref() == Some(lock.as_path())
        && fs::symlink_metadata(&lock).is_err_and(|error| error.kind() == ErrorKind::NotFound)
    {
        Ok(())
    } else {
        Err(deny("E_STORE_MODULE_LOCK", "enable preview requires an absent wang.lock"))
    }
}

/// A read-only preview holds exact ancestry, manifest, source, and the
/// selected immutable module tree through the caller's output callback.
pub(crate) struct PreparedOfflineEnablePreview<'owner, 'store> {
    lineage: LockedLineage,
    input: PreparedOfflineLeaf<'owner, 'store>,
    _tree_members: [File; 2],
}

impl<'owner, 'store> PreparedOfflineEnablePreview<'owner, 'store> {
    pub(crate) fn prepare(
        owner: LocalWorkspaceRoot, profile: Option<&str>, request: ExplicitProjectEnable<'_>,
        approval: &'owner ApprovedGitRelease, tree: &'owner HeldModuleTree<'store>,
    ) -> Result<Self, Failure> {
        let mut lineage = LockedLineage::open(&owner)?;
        let root = lineage.0.last().ok_or_else(|| deny(SCOPE, "missing held project root"))?;
        require_no_project_lock(&owner)?;
        let manifest = hold_input(&owner, root.id, &owner.path().join("wang.toml"), MANIFEST_CAP, false)?
            .ok_or_else(|| deny(SCOPE, "missing project manifest"))?;
        let snapshot = ProjectLockSnapshot::capture(&manifest.bytes, None)
            .map_err(|_| deny(STALE, "expected exact project manifest bytes"))?;
        let plan = ProjectBindingPlan::prepare(snapshot, request, approval)
            .map_err(|_| deny("E_STORE_MODULE_APPROVAL", "exact independently approved project selection refused"))?;
        let input = PreparedOfflineLeaf::prepare_inner(owner, profile, plan, approval, tree,
            Some(&mut lineage), LockAdmission::RequireAbsent)?;
        if input.local_manifest.id != manifest.id { return Err(deny(STALE, "project manifest identity changed")); }
        let (tree_manifest, manifest_bytes) = tree.read_member_held("wang.toml", MANIFEST_CAP as u64)
            .map_err(|_| deny(CONTENT, "cannot retain the indexed module manifest"))?;
        let (tree_source, source_bytes) = tree.read_member_held(&input.leaf.manifest.package.entry, SOURCE_CAP as u64)
            .map_err(|_| deny(CONTENT, "cannot retain the indexed module entry"))?;
        if manifest_bytes != input.leaf_manifest || source_bytes.as_slice() != input.leaf.text.as_bytes() {
            return Err(deny(STALE, "retained module inputs differ from admitted source"));
        }
        lineage.check()?;
        Ok(Self { lineage, input, _tree_members: [tree_manifest, tree_source] })
    }

    pub(crate) fn project_directory(&self) -> &File { &self.input.root }

    pub(crate) fn checked_lock_preview(
        &self, reobserve: impl FnOnce() -> Result<(), Failure>,
    ) -> Result<String, Failure> {
        self.lineage.check()?;
        crate::driver::check_prepared_offline_leaf_after(&self.input, || {
            reobserve()?;
            self.lineage.check()
        })?;
        let encoded = activation_lock::encode_proposed(&self.input.plan, self.input.approval, self.input.tree)
            .map_err(|_| deny("E_STORE_MODULE_LOCK", "cannot render the exact portable lock proposal"))?;
        self.lineage.check()?;
        require_no_project_lock(&self.input.owner)?;
        Ok(encoded)
    }
}

// Locked input cannot be given to the private run handoff: no API returns
// the inner leaf proof, a checked program or an execution capability.
pub(crate) struct PreparedLockedOfflineLeaf<'owner, 'store> {
    lineage: LockedLineage,
    input: PreparedOfflineLeaf<'owner, 'store>,
}

impl<'owner, 'store> PreparedLockedOfflineLeaf<'owner, 'store> {
    pub(crate) fn prepare(
        owner: LocalWorkspaceRoot, profile: Option<&str>, plan: ProjectBindingPlan,
        approval: &'owner ApprovedGitRelease, tree: &'owner HeldModuleTree<'store>,
    ) -> Result<Self, Failure> {
        let mut lineage = LockedLineage::open(&owner)?;
        let input = PreparedOfflineLeaf::prepare_inner(owner, profile, plan, approval, tree,
            Some(&mut lineage), LockAdmission::RequireV5)?;
        lineage.check()?;
        Ok(Self { lineage, input })
    }

    pub(crate) fn check(self, reobserve: impl FnOnce() -> Result<(), Failure>) -> Result<(), Failure> {
        self.lineage.check()?;
        crate::driver::check_prepared_offline_leaf_after(&self.input, || {
            reobserve()?;
            self.lineage.check()
        })
    }
}
