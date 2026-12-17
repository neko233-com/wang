//! Win64 custody in an explicitly provisioned private NTFS namespace.
//! Existing configured directories are authorized only by the held native
//! account/ACL issuer, never by configuration or project identity alone.
//! No ordinary command activates this interface yet.
use super::{copy_exact, invalid, ContentId, ModuleTreeManifest, BUFFER, MAX_HEADER};
use crate::project::LocalWorkspaceRoot;
use std::{
    collections::{BTreeMap, BTreeSet}, env, ffi::OsString, fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{ffi::{OsStrExt, OsStringExt}, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle},
    path::{Component, Path, PathBuf, Prefix},
    sync::atomic::{AtomicU64, Ordering},
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileInformationByHandle, GetFileType, GetFinalPathNameByHandleW,
    GetVolumeInformationByHandleW, VOLUME_NAME_GUID,
    MoveFileExW, SetFileInformationByHandle, FileDispositionInfo, BY_HANDLE_FILE_INFORMATION,
    DELETE, FILE_DISPOSITION_INFO, FILE_READ_ATTRIBUTES, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE, FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_DISK,
};

mod approval;
pub(super) mod explicit_selector;
pub(super) mod bundle_export;
use approval::ApprovedPrivateStoreRoot;

const INDEX: &str = "manifest.bin";
const TREE: &str = "tree";
const LEASES: &str = "leases-v1";
const ERROR_SHARING_VIOLATION: i32 = 32;
// OPEN_NO_RECALL is requested before inspecting returned file attributes.
// This does not give other path operations a universal no-hydration guarantee.
const EXISTING_OPEN_FLAGS: u32 = FILE_FLAG_OPEN_REPARSE_POINT | 0x0010_0000;
const PRIVATE_RACE: &str = "module store directory or staged identity changed";
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Capture the setting once. This configuration alone grants no filesystem
/// authority. Provisioning and public activation are separate responsibilities.
pub(crate) struct StoreRootConfig(PathBuf);

impl StoreRootConfig {
    pub(crate) fn capture() -> io::Result<Self> {
        let path = match env::var_os("WANG_STORE_DIR") {
            Some(setting) => PathBuf::from(setting),
            None => {
                let home = env::var_os("USERPROFILE")
                    .ok_or_else(|| invalid("Windows user profile is not configured for the module store"))?;
                let home = PathBuf::from(home);
                local_syntax(&home)?;
                home.join(".wang").join("module-store-v1")
            }
        };
        Self::from_absolute_path(path)
    }

    /// Capture an explicit host/account override without reading any
    /// environment or project setting. This is location intent, not a
    /// directory handle, permission, provenance or authority to provision.
    pub(crate) fn from_absolute_path(path: PathBuf) -> io::Result<Self> {
        local_syntax(&path)?;
        Ok(Self(path))
    }

    /// An unopened candidate for explicit trusted local provisioning only.
    pub(crate) fn requested_directory(&self) -> &Path { &self.0 }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Id { volume: u32, inode: u64 }

fn local_syntax(path: &Path) -> io::Result<()> {
    let mut components = path.components();
    let Some(Component::Prefix(prefix)) = components.next() else {
        return Err(invalid("module store requires an absolute local drive path"));
    };
    let (Prefix::Disk(drive) | Prefix::VerbatimDisk(drive)) = prefix.kind() else {
        return Err(invalid("module store requires an absolute local drive path"));
    };
    if components.next() != Some(Component::RootDir) || components.next().is_none()
        || !path.is_absolute() || path.components().skip(2).any(|part| !matches!(part, Component::Normal(_)))
        || path.as_os_str().encode_wide().count() > 200
    {
        return Err(invalid("module store path is not an ordinary bounded directory"));
    }
    let root = [u16::from(drive), u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: root is a complete NUL-terminated drive root.
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
        return Err(invalid("module store requires a fixed local volume"));
    }
    Ok(())
}

fn identify(file: &File, directory: bool) -> io::Result<Id> {
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: the borrowed handle remains live, and output is the required POD type.
    const RECALL_ATTRIBUTES: u32 = 0x0004_0000 | 0x0040_0000;
    if unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK
        || unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
        || info.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE | RECALL_ATTRIBUTES) != 0
        || (!directory && (info.nNumberOfLinks != 1 || info.dwFileAttributes & FILE_ATTRIBUTE_SPARSE_FILE != 0))
    {
        return Err(invalid("module store requires ordinary uniquely linked local files and directories"));
    }
    let inode = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    if inode == 0 { return Err(invalid("missing module store file identity")); }
    Ok(Id { volume: info.dwVolumeSerialNumber, inode })
}

fn directory(path: &Path) -> io::Result<File> {
    File::options().read(true).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | EXISTING_OPEN_FLAGS).open(path)
}

fn fixed_ntfs(file: &File) -> io::Result<()> {
    let mut fs = [0u16; 32];
    let mut flags = 0;
    // SAFETY: borrowed handle and disjoint live buffers, optional outputs omitted.
    let ok = unsafe { GetVolumeInformationByHandleW(file.as_raw_handle(), std::ptr::null_mut(), 0,
        std::ptr::null_mut(), std::ptr::null_mut(), &mut flags, fs.as_mut_ptr(), fs.len() as u32) };
    if ok == 0 || fs[..5] != [78, 84, 70, 83, 0] || flags & 8 == 0 {
        return Err(invalid("module store requires local NTFS with persistent ACLs"));
    }
    Ok(())
}

fn ordinary_file(path: &Path) -> io::Result<File> {
    File::options().read(true).share_mode(FILE_SHARE_READ)
        .custom_flags(EXISTING_OPEN_FLAGS).open(path)
}

struct HeldDir { path: PathBuf, file: File, id: Id }

impl HeldDir {
    fn open(path: PathBuf) -> io::Result<Self> {
        let file = directory(&path)?;
        let id = identify(&file, true)?;
        if path.canonicalize()? != path { return Err(invalid(PRIVATE_RACE)); }
        Ok(Self { path, file, id })
    }

    fn check(&self) -> io::Result<()> {
        let now = Self::open(self.path.clone())?;
        if now.id != self.id || identify(&self.file, true)? != self.id { return Err(invalid(PRIVATE_RACE)); }
        Ok(())
    }
}

fn checked_file(path: &Path, volume: u32) -> io::Result<(File, Id)> {
    let file = ordinary_file(path)?;
    let id = identify(&file, false)?;
    if id.volume != volume || path.canonicalize()? != path { return Err(invalid(PRIVATE_RACE)); }
    Ok((file, id))
}

fn disjoint(left: &Path, right: &Path) -> bool { !left.starts_with(right) && !right.starts_with(left) }

fn physical_path(file: &File) -> io::Result<PathBuf> {
    let mut name = [0u16; 1024];
    // SAFETY: borrowed live handle and bounded writable UTF-16 buffer.
    // VOLUME_NAME_GUID with FILE_NAME_NORMALIZED (zero) bypasses DOS/SUBST
    // drive spellings and returns the underlying volume's complete path.
    let count = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(), name.as_mut_ptr(),
        name.len() as u32, VOLUME_NAME_GUID) } as usize;
    if count == 0 || count >= name.len() { return Err(invalid(PRIVATE_RACE)); }
    let path = PathBuf::from(OsString::from_wide(&name[..count]));
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return Err(invalid(PRIVATE_RACE)); };
    let Prefix::Verbatim(volume) = prefix.kind() else { return Err(invalid(PRIVATE_RACE)); };
    let volume = volume.to_str().ok_or_else(|| invalid(PRIVATE_RACE))?;
    if !volume.starts_with("Volume{") || !volume.ends_with('}')
        || parts.next() != Some(Component::RootDir)
        || !parts.all(|part| matches!(part, Component::Normal(_)))
    { return Err(invalid(PRIVATE_RACE)); }
    Ok(path)
}

fn physical_prefix(root: &Path, child: &Path) -> bool {
    fn folded(byte: u16) -> u16 { if (65..=90).contains(&byte) { byte + 32 } else { byte } }
    let mut child = child.components();
    root.components().all(|part| child.next().is_some_and(|other|
        part.as_os_str().encode_wide().map(folded).eq(other.as_os_str().encode_wide().map(folded))))
}

fn require_physically_disjoint<'a>(
    chain: impl IntoIterator<Item = &'a HeldDir>, approved: &LocalWorkspaceRoot,
) -> io::Result<Vec<HeldDir>> {
    let chain: Vec<_> = chain.into_iter().collect();
    let store = chain.last().ok_or_else(|| invalid(PRIVATE_RACE))?;
    let exact = LocalWorkspaceRoot::open(approved.path()).map_err(|_| invalid(PRIVATE_RACE))?;
    if exact.path() != approved.path() || !disjoint(exact.path(), &store.path) {
        return Err(invalid("project and shared module store must be disjoint"));
    }
    let mut paths: Vec<_> = exact.path().ancestors().filter(|path| path.is_absolute()).take(34).collect();
    if paths.is_empty() || paths.len() > 33 { return Err(invalid(PRIVATE_RACE)); }
    paths.reverse();
    let project = paths.into_iter().map(|path| HeldDir::open(path.to_owned()))
        .collect::<io::Result<Vec<_>>>()?;
    let project_root = project.last().ok_or_else(|| invalid(PRIVATE_RACE))?;
    let project_physical = physical_path(&project_root.file)?;
    let store_physical = physical_path(&store.file)?;
    let same_volume = project_physical.components().next() == store_physical.components().next();
    if physical_prefix(&project_physical, &store_physical) || physical_prefix(&store_physical, &project_physical)
        || (same_volume && (project.iter().any(|part| part.id == store.id)
            || chain.iter().any(|part| part.id == project_root.id)))
    {
        return Err(invalid("project and shared module store must be disjoint"));
    }
    // Different volumes are allowed; native volume names namespace IDs.
    // Neither a directory path nor this overlap check is an ACL or project
    // identity grant: the caller retains its independently admitted scope.
    for part in &project { part.check()?; }
    for part in &chain {
        part.check()?;
        if part.id.volume != store.id.volume { return Err(invalid(PRIVATE_RACE)); }
    }
    Ok(project)
}

/// Exactly the caller's independently provisioned private local namespace.
/// No ambient configuration is read again after this capability is captured.
pub(crate) struct StoreNamespace {
    approved: ApprovedPrivateStoreRoot,
    // Foreground project is held independently and never authorizes store
    // ownership. A later consuming project is independently held again.
    project: Vec<HeldDir>,
}

impl StoreNamespace {
    /// Existing-only production ingress. Config is location and worktree is
    /// an exclusion; neither can stand in for verified Win64 store custody.
    pub(crate) fn open_prepared_private(
        config: &StoreRootConfig, worktree: &LocalWorkspaceRoot,
    ) -> io::Result<Self> {
        let (approved, project) = ApprovedPrivateStoreRoot::open(config, worktree)?;
        let result = Self { approved, project };
        result.check()?;
        Ok(result)
    }

    fn dir(&self) -> &HeldDir { self.approved.root() }

    fn check(&self) -> io::Result<()> {
        self.approved.check()?;
        for held in &self.project { held.check()?; }
        Ok(())
    }

    /// Compare an independently held ordinary directory (not a locator or
    /// approval). Used only by the actual policy and bundle custodians.
    pub(in crate::manifest) fn require_disjoint_directory(&self, held: &File) -> io::Result<()> {
        self.check()?;
        self.approved.require_disjoint_directory(held)
    }

    pub(crate) fn open(&self, id: ContentId) -> io::Result<HeldModuleTree<'_>> {
        self.check()?;
        inspect(self, self.dir().path.join(id.to_string()), id)
    }

    /// Reserve the one physical producer for this digest before the caller
    /// opens its payload. This is a bounded nonblocking operation; on Busy
    /// the caller may defer and retry the same id, never a different route.
    pub(crate) fn try_begin_publish(&self, id: ContentId) -> io::Result<BeginTreePublish<'_>> {
        match self.open(id) {
            Ok(existing) => return Ok(BeginTreePublish::Existing(existing)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        self.check()?;
        let name = self.approved.leases().path.join(id.to_string());
        let Some(file) = acquire_named_lease(&name)? else { return Ok(BeginTreePublish::Busy) };
        let physical = identify(&file, false)?;
        let lease = TreePublishLease { namespace: self, id, name, physical, file };
        lease.check()?;
        match self.open(id) {
            Ok(existing) => Ok(BeginTreePublish::Existing(existing)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BeginTreePublish::Acquired(lease)),
            Err(error) => Err(error),
        }
    }
}

fn acquire_named_lease(path: &Path) -> io::Result<Option<File>> {
    // Empty file names are not ownership and are intentionally never stolen,
    // swept or unlinked. Only the live Windows acquire with denied WRITE and
    // DELETE sharing is the lease. Process exit releases that access.
    let options = || {
        let mut options = OpenOptions::new();
        options.read(true).write(true).share_mode(FILE_SHARE_READ)
            .custom_flags(EXISTING_OPEN_FLAGS);
        options
    };
    for _ in 0..2 {
        match options().open(path) {
            Ok(file) => return Ok(Some(file)),
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        match options().create_new(true).open(path) {
            Ok(file) => return Ok(Some(file)),
            Err(e) if e.raw_os_error() == Some(ERROR_SHARING_VIOLATION) => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(invalid("module tree lease name changed during bounded acquisition"))
}

pub(crate) enum BeginTreePublish<'a> {
    Existing(HeldModuleTree<'a>),
    Busy,
    Acquired(TreePublishLease<'a>),
}

/// Exact-id producer capability; holding it does not authorize origin,
/// install, or activation. A caller cannot mint it from a ContentId alone.
pub(crate) struct TreePublishLease<'a> {
    namespace: &'a StoreNamespace,
    id: ContentId,
    name: PathBuf,
    physical: Id,
    file: File,
}

impl<'a> TreePublishLease<'a> {
    fn check(&self) -> io::Result<()> {
        self.namespace.check()?;
        if self.name.parent() != Some(self.namespace.approved.leases().path.as_path())
            || self.physical.volume != self.namespace.approved.leases().id.volume
            || identify(&self.file, false)? != self.physical || self.file.metadata()?.len() != 0
            || self.name.canonicalize()? != self.name
        { return Err(invalid(PRIVATE_RACE)); }
        Ok(())
    }

    /// The caller supplies a lazy, finitely bounded verified input; it is
    /// never opened for a known exact reuse, contention, or a mismatched id.
    pub(crate) fn publish<R: Read>(
        self, manifest: &ModuleTreeManifest, open_input: impl FnOnce() -> io::Result<R>,
    ) -> io::Result<HeldModuleTree<'a>> {
        if manifest.content_id() != self.id { return Err(invalid("module lease has a different exact content ID")); }
        self.check()?;
        let namespace = self.namespace;
        match namespace.open(self.id) {
            Ok(existing) => return Ok(existing),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let mut input = open_input()?;
        let id = self.id;
        let mut stage = Stage::create(namespace)?;
        let tree = stage.path.join(TREE);
        stage.mkdir(tree.clone())?;
        let mut scratch = [0; BUFFER];
        for entry in &manifest.files {
            let full = tree.join(&entry.path);
            let mut required: Vec<_> = full.ancestors().skip(1).take_while(|p| *p != tree.as_path())
                .map(Path::to_owned).collect();
            required.reverse();
            for path in required {
                if !stage.directories.contains_key(&path) { stage.mkdir(path)?; }
            }
            let mut file = stage.file(full)?;
            copy_exact(&mut input, &mut file, entry.len, &entry.sha256, &mut scratch)?;
            file.sync_all()?;
        }
        if input.read(&mut [0])? != 0 { return Err(invalid("trailing module source bytes")); }
        drop(input);
        let mut sidecar = stage.file(stage.path.join(INDEX))?;
        sidecar.write_all(manifest.canonical_bytes())?;
        sidecar.sync_all()?;
        drop(sidecar);
        let staged = inspect(namespace, stage.path.clone(), id)?;
        if staged.root.id != stage.id || staged.manifest.canonical_bytes() != manifest.canonical_bytes() {
            return Err(invalid(PRIVATE_RACE));
        }
        drop(staged); // Windows no-share-delete generation handles cannot be held through a rename.
        self.check()?;
        if HeldDir::open(stage.path.clone())?.id != stage.id {
            return Err(invalid(PRIVATE_RACE));
        }
        let target = namespace.dir().path.join(id.to_string());
        let moved = move_no_replace(&stage.path, &target);
        if moved.is_ok() { stage.published = true; }
        // Independently reopen both success and a possible concurrent winner.
        // A corrupt target never becomes a cache hit or gets replaced.
        let installed = match namespace.open(id) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                moved?;
                return Err(error);
            }
            result => result?,
        };
        self.check()?;
        if (stage.published && installed.root.id != stage.id)
            || installed.manifest.canonical_bytes() != manifest.canonical_bytes()
        { return Err(invalid(PRIVATE_RACE)); }
        Ok(installed)
    }
}

fn expected_children(manifest: &ModuleTreeManifest, tree: &Path) -> BTreeMap<PathBuf, BTreeSet<OsString>> {
    let mut result = BTreeMap::new();
    for entry in &manifest.files {
        let mut parent = tree.to_owned();
        for part in entry.path.split('/') {
            result.entry(parent.clone()).or_insert_with(BTreeSet::new).insert(OsString::from(part));
            parent.push(part);
        }
    }
    result
}

fn exact_children(path: &Path, mut expected: BTreeSet<OsString>) -> io::Result<()> {
    for child in fs::read_dir(path)? {
        if !expected.remove(&child?.file_name()) { return Err(invalid("unexpected stored module tree child")); }
    }
    if !expected.is_empty() { return Err(invalid("incomplete stored module tree")); }
    Ok(())
}

fn inspect(namespace: &StoreNamespace, path: PathBuf, id: ContentId) -> io::Result<HeldModuleTree<'_>> {
    let root = HeldDir::open(path)?;
    // After the generation exists, classify every absent/redirected child as
    // corruption, never as an opportunity to write or acquire a replacement.
    inspect_present(namespace, root, id).map_err(|_| invalid("installed module tree failed exact content or custody checks"))
}

fn inspect_present<'a>(
    namespace: &'a StoreNamespace, root: HeldDir, id: ContentId,
) -> io::Result<HeldModuleTree<'a>> {
    let volume = namespace.dir().id.volume;
    if root.id.volume != volume { return Err(invalid(PRIVATE_RACE)); }
    exact_children(&root.path, BTreeSet::from([OsString::from(INDEX), OsString::from(TREE)]))?;
    let (index, index_id, manifest) = read_index(&root, volume, id)?;
    let tree = root.path.join(TREE);
    let mut directories = Vec::new();
    for (path, expected) in expected_children(&manifest, &tree) {
        let held = HeldDir::open(path)?;
        if held.id.volume != volume { return Err(invalid(PRIVATE_RACE)); }
        exact_children(&held.path, expected)?;
        directories.push(held);
    }
    let mut files = Vec::with_capacity(manifest.files.len());
    let mut scratch = [0; BUFFER];
    for entry in &manifest.files {
        let (mut file, id) = checked_file(&tree.join(&entry.path), volume)?;
        if file.metadata()?.len() != entry.len { return Err(invalid("stored module member length differs")); }
        copy_exact(&mut file, &mut io::sink(), entry.len, &entry.sha256, &mut scratch)?;
        files.push(id);
    }
    namespace.check()?;
    root.check()?;
    Ok(HeldModuleTree { namespace, root, directories, manifest, index, index_id, files })
}

fn read_index(root: &HeldDir, volume: u32, id: ContentId) -> io::Result<(File, Id, ModuleTreeManifest)> {
    let (mut file, physical) = checked_file(&root.path.join(INDEX), volume)?;
    let mut bytes = Vec::new();
    (&mut file).take(MAX_HEADER as u64 + 1).read_to_end(&mut bytes)?;
    let manifest = ModuleTreeManifest::parse_header(&bytes)?;
    if manifest.content_id() != id { return Err(invalid("installed module tree ID differs")); }
    Ok((file, physical, manifest))
}

const RANGE_INDEX_CAP: u64 = 16 * 1024;
const RANGE_PACKAGE_CAP: u64 = 16 * 1024;
const RANGE_PACKAGE: &str = "wang.toml";

/// One authenticated-index/manifest readset for planning only. This does
/// not certify source payload, exact stored children, or a whole ModuleTree.
pub(crate) struct HeldRangeInputs<'store> {
    namespace: &'store StoreNamespace,
    content: ContentId,
    generation: HeldDir,
    tree: HeldDir,
    index: RangeFile,
    manifest: RangeFile,
    manifest_bytes: Vec<u8>,
}

struct RangeFile { file: File, id: Id, len: u64 }

impl RangeFile {
    fn open(parent: &HeldDir, leaf: &'static str, cap: u64) -> io::Result<Self> {
        let (file, id) = checked_file(&parent.path.join(leaf), parent.id.volume)?;
        let len = file.metadata()?.len();
        if len == 0 || len > cap { return Err(invalid("offline range metadata is empty or exceeds its bound")); }
        let held = Self { file, id, len };
        held.check(parent, leaf)?;
        Ok(held)
    }

    fn check(&self, parent: &HeldDir, leaf: &'static str) -> io::Result<()> {
        if identify(&self.file, false)? != self.id || self.id.volume != parent.id.volume
            || self.file.metadata()?.len() != self.len
            || physical_path(&self.file)? != physical_path(&parent.file)?.join(leaf)
        {
            return Err(invalid(PRIVATE_RACE));
        }
        Ok(())
    }

    fn bytes(&mut self) -> io::Result<Vec<u8>> {
        // Safe exact same handle, READ-only sharing; a loose file path or
        // an untrusted header length never gets a separate uncapped reader.
        let mut bytes = Vec::with_capacity(self.len as usize);
        (&mut self.file).take(self.len + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != self.len { return Err(invalid(PRIVATE_RACE)); }
        Ok(bytes)
    }
}

// Reuse the existing canonical index entry only for the one literal name;
// this function does not enumerate or acquire any other member path.
fn with_range_manifest<T>(
    indexed: &ModuleTreeManifest, admit: impl FnOnce(&super::ModuleTreeEntry) -> io::Result<T>,
) -> io::Result<T> {
    let slot = indexed.files.binary_search_by(|entry| entry.path.as_str().cmp(RANGE_PACKAGE))
        .map_err(|_| invalid("offline range index lacks its bounded module manifest"))?;
    let entry = &indexed.files[slot];
    if entry.len == 0 || entry.len > RANGE_PACKAGE_CAP {
        return Err(invalid("offline range indexed module manifest exceeds its bound"));
    }
    admit(entry)
}

fn check_range_parent(parent: &HeldDir, child: &HeldDir, leaf: &str) -> io::Result<()> {
    child.check()?;
    if child.id.volume != parent.id.volume || child.id == parent.id
        || child.path != parent.path.join(leaf)
        || physical_path(&child.file)? != physical_path(&parent.file)?.join(leaf)
    {
        return Err(invalid(PRIVATE_RACE));
    }
    Ok(())
}

impl StoreNamespace {
    pub(crate) fn hold_range_inputs(&self, content: ContentId) -> io::Result<HeldRangeInputs<'_>> {
        self.check()?;
        let name = content.to_string();
        let generation = HeldDir::open(self.dir().path.join(&name))?;
        check_range_parent(self.dir(), &generation, &name)?;
        let tree = HeldDir::open(generation.path.join(TREE))?;
        check_range_parent(&generation, &tree, TREE)?;

        let mut index = RangeFile::open(&generation, INDEX, RANGE_INDEX_CAP)?;
        let parsed = ModuleTreeManifest::parse_header(&index.bytes()?)?;
        if parsed.content_id() != content { return Err(invalid("offline range index identity differs")); }
        let (manifest, manifest_bytes) = with_range_manifest(&parsed, |entry| {
            let mut manifest = RangeFile::open(&tree, RANGE_PACKAGE, RANGE_PACKAGE_CAP)?;
            if manifest.len != entry.len { return Err(invalid("offline range manifest length differs")); }
            let mut bytes = Vec::with_capacity(entry.len as usize);
            copy_exact(&mut manifest.file, &mut bytes, entry.len, &entry.sha256, &mut [0; BUFFER])?;
            Ok((manifest, bytes))
        })?;
        let held = HeldRangeInputs { namespace: self, content, generation, tree, index, manifest, manifest_bytes };
        held.check()?;
        Ok(held)
    }
}

impl HeldRangeInputs<'_> {
    pub(crate) fn content_id(&self) -> ContentId { self.content }

    pub(crate) fn manifest_bytes(&self) -> &[u8] { &self.manifest_bytes }

    pub(in crate::manifest) fn require_disjoint_directory(&self, held: &File) -> io::Result<()> {
        self.check()?;
        self.namespace.require_disjoint_directory(held)
    }

    pub(crate) fn check(&self) -> io::Result<()> {
        self.namespace.check()?;
        check_range_parent(self.namespace.dir(), &self.generation, &self.content.to_string())?;
        check_range_parent(&self.generation, &self.tree, TREE)?;
        self.index.check(&self.generation, INDEX)?;
        self.manifest.check(&self.tree, RANGE_PACKAGE)
    }
}

#[cfg(test)]
pub(crate) fn assert_range_index_selects_only_manifest(indexed: &ModuleTreeManifest, raw: &[u8]) {
    let mut calls = 0;
    let length = with_range_manifest(indexed, |entry| {
        calls += 1;
        assert_eq!(entry.path, RANGE_PACKAGE);
        assert_eq!(entry.len, raw.len() as u64);
        Ok(entry.len)
    }).unwrap();
    assert_eq!((length, calls), (raw.len() as u64, 1));
    let oversized = ModuleTreeManifest::from_ordered(indexed.files.iter().cloned().map(|mut entry| {
        if entry.path == RANGE_PACKAGE { entry.len = RANGE_PACKAGE_CAP + 1; }
        entry
    }).collect()).unwrap();
    assert!(with_range_manifest::<()>(&oversized, |_| panic!("must not request oversized metadata")).is_err());
}

/// Checked materialized content; holds the exact namespace and generation
/// directories, but does not grant a project permission to use any module.
pub(crate) struct HeldModuleTree<'a> {
    namespace: &'a StoreNamespace,
    root: HeldDir,
    directories: Vec<HeldDir>,
    manifest: ModuleTreeManifest,
    index: File,
    index_id: Id,
    files: Vec<Id>,
}

impl HeldModuleTree<'_> {
    pub(crate) fn content_id(&self) -> ContentId { self.manifest.content_id() }

    /// Revalidate the exact independently admitted project before using this
    /// shared tree. Compare physical ancestry, not drive spelling or casing.
    pub(in crate::manifest) fn require_disjoint_directory(&self, held: &File) -> io::Result<()> {
        self.namespace.require_disjoint_directory(held)
    }

    pub(crate) fn require_disjoint_project(&self, approved: &LocalWorkspaceRoot) -> io::Result<()> {
        self.namespace.check()?;
        self.root.check()?;
        let _project = self.namespace.approved.hold_project(approved)?;
        self.namespace.check()?;
        self.root.check()
    }

    /// Read one exact manifest member, verifying the same physical ID and SHA.
    /// No absolute source path or write access escapes the held authority.
    pub(crate) fn read_member(&self, relative: &str, max: u64) -> io::Result<Vec<u8>> {
        self.read_member_held(relative, max).map(|(_, bytes)| bytes)
    }

    /// Retain the exact checked file without write/delete sharing when
    /// another bounded operation needs the same store readset to stay live.
    pub(crate) fn read_member_held(&self, relative: &str, max: u64) -> io::Result<(File, Vec<u8>)> {
        let slot = self.manifest.files.binary_search_by(|member| member.path.as_str().cmp(relative))
            .map_err(|_| invalid("path not present in the exact module tree"))?;
        let member = &self.manifest.files[slot];
        if member.len > max { return Err(invalid("member read exceeds caller bound")); }
        self.namespace.check()?;
        self.root.check()?;
        // The parsed exact index handle denies any other write or delete
        // throughout this receipt, so no per-member index reparse is needed.
        if identify(&self.index, false)? != self.index_id { return Err(invalid(PRIVATE_RACE)); }
        let path = self.root.path.join(TREE).join(relative);
        for parent in self.directories.iter().filter(|hold| path.starts_with(&hold.path)) {
            parent.check()?;
        }
        let (mut file, id) = checked_file(&path, self.root.id.volume)?;
        if self.files[slot] != id || file.metadata()?.len() != member.len { return Err(invalid(PRIVATE_RACE)); }
        let mut bytes = Vec::with_capacity(member.len as usize);
        copy_exact(&mut file, &mut bytes, member.len, &member.sha256, &mut [0; BUFFER])?;
        Ok((file, bytes))
    }
}

fn move_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    if from == to || from.parent().is_none() || from.parent() != to.parent() {
        return Err(invalid("module publication requires same-directory staging"));
    }
    let wide = |path: &Path| path.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    let (from, to) = (wide(from), wide(to));
    // SAFETY: live NUL-terminated buffers; no replace/copy/reboot flags.
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 { return Err(io::Error::last_os_error()); }
    Ok(())
}

struct Stage<'a> {
    namespace: &'a StoreNamespace,
    path: PathBuf,
    id: Id,
    directories: BTreeMap<PathBuf, Id>,
    files: BTreeMap<PathBuf, Id>,
    published: bool,
}

impl<'a> Stage<'a> {
    fn create(namespace: &'a StoreNamespace) -> io::Result<Self> {
        for _ in 0..16 {
            let path = namespace.dir().path.join(format!(".tree-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
            match fs::create_dir(&path) {
                Ok(()) => {
                    let id = HeldDir::open(path.clone())?.id;
                    if id.volume != namespace.dir().id.volume { return Err(invalid(PRIVATE_RACE)); }
                    return Ok(Self { namespace, path, id, directories: BTreeMap::new(), files: BTreeMap::new(), published: false });
                }
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(invalid("could not reserve an owned module tree stage"))
    }

    fn parent(&self, path: &Path) -> io::Result<HeldDir> {
        if !path.starts_with(&self.path) || path == self.path.as_path() { return Err(invalid(PRIVATE_RACE)); }
        let path = path.parent().ok_or_else(|| invalid(PRIVATE_RACE))?;
        let id = if path == self.path.as_path() { self.id } else {
            *self.directories.get(path).ok_or_else(|| invalid(PRIVATE_RACE))?
        };
        let held = HeldDir::open(path.to_owned())?;
        if held.id != id { return Err(invalid(PRIVATE_RACE)); }
        Ok(held)
    }

    fn mkdir(&mut self, path: PathBuf) -> io::Result<()> {
        let _parent = self.parent(&path)?;
        fs::create_dir(&path)?;
        let id = HeldDir::open(path.clone())?.id;
        if id.volume != self.id.volume { return Err(invalid(PRIVATE_RACE)); }
        self.directories.insert(path, id);
        Ok(())
    }

    fn file(&mut self, path: PathBuf) -> io::Result<File> {
        let _parent = self.parent(&path)?;
        let file = OpenOptions::new().write(true).share_mode(0).create_new(true)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&path)?;
        let id = identify(&file, false)?;
        if id.volume != self.id.volume { return Err(invalid(PRIVATE_RACE)); }
        self.files.insert(path, id);
        Ok(file)
    }

    fn clean(&self) -> io::Result<()> {
        self.namespace.check()?;
        if HeldDir::open(self.path.clone())?.id != self.id { return Err(invalid(PRIVATE_RACE)); }
        for (path, id) in &self.files {
            let _parent = self.parent(path)?;
            mark_remove(path, *id, false)?;
        }
        let mut dirs: Vec<_> = self.directories.iter().collect();
        dirs.sort_by_key(|(path, _)| std::cmp::Reverse(path.components().count()));
        for (path, id) in dirs {
            let _parent = self.parent(path)?;
            mark_remove(path, *id, true)?;
        }
        mark_remove(&self.path, self.id, true)
    }
}

fn mark_remove(path: &Path, expected: Id, directory: bool) -> io::Result<()> {
    let flags = EXISTING_OPEN_FLAGS | if directory { FILE_FLAG_BACKUP_SEMANTICS } else { 0 };
    let file = OpenOptions::new().access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE).custom_flags(flags).open(path)?;
    if identify(&file, directory)? != expected { return Err(invalid(PRIVATE_RACE)); }
    let info = FILE_DISPOSITION_INFO { DeleteFile: 1 };
    // SAFETY: exact owned object on the live DELETE handle; unrecognized
    // members are never removed and nonempty directories are refused.
    if unsafe { SetFileInformationByHandle(file.as_raw_handle(), FileDispositionInfo,
        (&info as *const FILE_DISPOSITION_INFO).cast(), std::mem::size_of_val(&info) as u32) } == 0
    { return Err(io::Error::last_os_error()); }
    Ok(())
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        if !self.published && self.clean().is_err() {
            eprintln!("[wang] retained private module store scratch after exact cleanup refused");
        }
    }
}
