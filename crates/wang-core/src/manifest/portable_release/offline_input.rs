//! Explicit native custody for local offline inputs. A WANGTR01 importer
//! reads only the index before policy and store lease; a resolver capsule
//! reads only bounded request bytes. No activation or trust is minted here.

use super::{
    account_policy::{AccountPolicyLease, VerifiedAccountPolicyRead},
    offline_store::{prepare_offline_import, ImportOutcome, OfflineStoreRefusal, PreparedOfflineImport},
    range_plan::{plan_approved_installed, ApprovedInstalledRange, InstalledPreviewError,
        preview::{CandidateIntent, PreviewIntent, MAX_RESOLVE_CAPSULE_BYTES}},
    exact_git_object, GitModuleRoute, GitReleaseClaims, PortableHttpsOrigin,
};
use crate::{
    manifest::store::{ContentId, ModuleTreeManifest, StoreNamespace, StoreRootConfig, MAX_BUNDLE_BYTES},
    project::LocalWorkspaceRoot,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs::File,
    io::{self, Read, Seek},
    os::windows::{ffi::{OsStrExt, OsStringExt}, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Component, Path, PathBuf, Prefix},
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileInformationByHandle, GetFileType, GetFinalPathNameByHandleW,
    GetVolumeInformationByHandleW, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_TYPE_DISK, VOLUME_NAME_GUID,
};

const MAX_PATH_UNITS: usize = 240;
const MAX_DIRS: usize = 32;
// Refuse Windows storage placeholders requiring recall-on-open or data access.
const RECALL_ATTRIBUTES: u32 = 0x0004_0000 | 0x0040_0000;
const OPEN_NO_RECALL: u32 = 0x0010_0000;

fn refused() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "expected an exact held ordinary local module bundle")
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Id { volume: u32, file: u64 }

struct Held { file: File, path: PathBuf, id: Id, directory: bool, max_path_units: usize }

fn checked_identity(file: &File, path: &Path, directory: bool, max_path_units: usize) -> io::Result<Id> {
    let mut stat = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: borrowed live handle and correctly sized writable output.
    if unsafe { GetFileType(file.as_raw_handle()) } != FILE_TYPE_DISK
        || unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut stat) } == 0
        || stat.dwFileAttributes & (FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE | RECALL_ATTRIBUTES) != 0
        || (stat.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != directory
        || (!directory && (stat.nNumberOfLinks != 1 || stat.dwFileAttributes & FILE_ATTRIBUTE_SPARSE_FILE != 0))
    {
        return Err(refused());
    }
    let id = (u64::from(stat.nFileIndexHigh) << 32) | u64::from(stat.nFileIndexLow);
    if id == 0 { return Err(refused()); }
    let units = path.as_os_str().encode_wide().take(max_path_units + 1).count();
    if units > max_path_units { return Err(refused()); }
    let mut name = vec![0u16; units + 1];
    // SAFETY: borrowed live handle and bounded writable UTF-16 buffer.
    // Zero requests the complete normalized DOS-volume name.
    let n = unsafe { GetFinalPathNameByHandleW(file.as_raw_handle(),
        name.as_mut_ptr(), name.len() as u32, 0) } as usize;
    if n == 0 || n >= name.len() || !path.as_os_str().encode_wide().eq(name[..n].iter().copied()) {
        return Err(refused());
    }
    Ok(Id { volume: stat.dwVolumeSerialNumber, file: id })
}

impl Held {
    fn open(path: PathBuf, directory: bool) -> io::Result<Self> {
        Self::open_at(path, directory, MAX_PATH_UNITS)
    }

    fn open_at(path: PathBuf, directory: bool, max_path_units: usize) -> io::Result<Self> {
        if path.as_os_str().encode_wide().take(max_path_units + 1).count() > max_path_units {
            return Err(refused());
        }
        let flags = FILE_FLAG_OPEN_REPARSE_POINT | OPEN_NO_RECALL
            | if directory { FILE_FLAG_BACKUP_SEMANTICS } else { 0 };
        let file = File::options().read(true).share_mode(FILE_SHARE_READ)
            .custom_flags(flags).open(&path)?;
        let id = checked_identity(&file, &path, directory, max_path_units)?;
        Ok(Self { file, path, id, directory, max_path_units })
    }

    fn check(&self) -> io::Result<()> {
        if checked_identity(&self.file, &self.path, self.directory, self.max_path_units)? != self.id {
            return Err(refused());
        }
        Ok(())
    }
}

fn fixed_ntfs(root: &Held) -> io::Result<()> {
    let mut fs = [0u16; 16];
    // SAFETY: borrowed live handle; optional outputs omitted and filesystem
    // name written into the provided bounded writable buffer.
    let ok = unsafe { GetVolumeInformationByHandleW(root.file.as_raw_handle(),
        std::ptr::null_mut(), 0, std::ptr::null_mut(), std::ptr::null_mut(),
        std::ptr::null_mut(), fs.as_mut_ptr(), fs.len() as u32) };
    if ok == 0 || fs[..5] != [78, 84, 70, 83, 0] { return Err(refused()); }
    let mut name = [0u16; 64];
    // SAFETY: live root handle and fixed writable buffer. A SUBST drive
    // returns a physical suffix, not the GUID root, and is refused.
    let n = unsafe { GetFinalPathNameByHandleW(root.file.as_raw_handle(),
        name.as_mut_ptr(), name.len() as u32, VOLUME_NAME_GUID) } as usize;
    if n == 0 || n >= name.len() { return Err(refused()); }
    let physical = PathBuf::from(OsString::from_wide(&name[..n]));
    let mut parts = physical.components();
    let Some(Component::Prefix(prefix)) = parts.next() else { return Err(refused()); };
    if !matches!(prefix.kind(), Prefix::Verbatim(volume)
        if volume.to_str().is_some_and(|v| v.starts_with("Volume{") && v.ends_with('}')))
        || parts.next() != Some(Component::RootDir) || parts.next().is_some()
    { return Err(refused()); }
    Ok(())
}

fn leaf_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().to_ascii_lowercase();
    !name.is_empty() && name.len() <= 96 && !name.starts_with('.') && !name.ends_with('.')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        && !matches!(stem.as_str(), "con" | "prn" | "aux" | "nul")
        && !stem.strip_prefix("com").or_else(|| stem.strip_prefix("lpt"))
            .is_some_and(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_digit())
}


fn explicit_path(request: &Path) -> io::Result<PathBuf> {
    let raw = request.to_str().ok_or_else(refused)?;
    if raw.encode_utf16().take(MAX_PATH_UNITS + 1).count() > MAX_PATH_UNITS { return Err(refused()); }
    let raw = raw.strip_prefix(r"\\?\").unwrap_or(raw);
    let bytes = raw.as_bytes();
    if bytes.len() < 5 || !bytes[0].is_ascii_alphabetic() || bytes[1..3] != [b':', b'\\'] {
        return Err(refused());
    }
    // Validate the original components before Path can normalize "." or
    // repeated separators, or Win32 can interpret a device/stream spelling.
    let names = &raw[3..];
    let mut count = 0;
    for part in names.split('\\') {
        count += 1;
        let stem = part.split('.').next().unwrap_or_default().trim_end().to_ascii_lowercase();
        if part.is_empty() || part.encode_utf16().count() > 96 || part.ends_with(['.', ' '])
            || part.chars().any(|c| c.is_control() || matches!(c, '"' | '*' | '/' | ':' | '<' | '>' | '?' | '|'))
            || matches!(stem.as_str(), "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
            || stem.strip_prefix("com").or_else(|| stem.strip_prefix("lpt")).is_some_and(|tail| {
                matches!(tail, "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
            })
        {
            return Err(refused());
        }
    }
    if !(2..=MAX_DIRS).contains(&count) || !names.rsplit('\\').next().is_some_and(leaf_name) {
        return Err(refused());
    }
    let path = PathBuf::from(format!(r"\\?\{}:\{}", char::from(bytes[0].to_ascii_uppercase()), names));
    if path.as_os_str().encode_wide().count() > MAX_PATH_UNITS { return Err(refused()); }
    Ok(path)
}

struct HeldBundleFile {
    directories: Vec<Held>,
    held: Held,
    length: u64,
}

impl HeldBundleFile {
    // Establish physical custody before reading even the index. The
    // normalized handle names must equal the explicit drive spelling.
    fn open(request: &Path) -> io::Result<Self> {
        Self::open_bounded(request, 10, MAX_BUNDLE_BYTES)
    }

    // Same existing native handle/ancestry/NO_RECALL checks for a
    // role-specific fixed bound. The importer retains its old wire limits.
    fn open_bounded(request: &Path, min_bytes: u64, max_bytes: u64) -> io::Result<Self> {
        let path = explicit_path(request)?;
        let boundary = path.parent().ok_or_else(refused)?;
        let Some(Component::Prefix(prefix)) = boundary.components().next() else { return Err(refused()); };
        let Prefix::VerbatimDisk(drive) = prefix.kind() else { return Err(refused()); };
        let root = [u16::from(drive), u16::from(b':'), u16::from(b'\\'), 0];
        // SAFETY: local drive root is a complete NUL-terminated UTF-16 buffer.
        if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 { return Err(refused()); }
        let mut chain = boundary.ancestors().filter(|p| p.is_absolute()).take(MAX_DIRS + 1)
            .collect::<Vec<_>>();
        if chain.len() < 2 || chain.len() > MAX_DIRS { return Err(refused()); }
        chain.reverse();
        let mut directories = Vec::<Held>::with_capacity(chain.len());
        for dir in chain {
            // Check and hold each exact plain prefix before opening the next.
            let held = Held::open(dir.to_owned(), true)?;
            if let Some(root) = directories.first() {
                if held.id.volume != root.id.volume { return Err(refused()); }
            } else {
                fixed_ntfs(&held)?;
            }
            directories.push(held);
        }
        let held = Held::open(path, false)?;
        if held.id.volume != directories.first().ok_or_else(refused)?.id.volume { return Err(refused()); }
        let length = held.file.metadata()?.len();
        if !(min_bytes..=max_bytes).contains(&length) { return Err(refused()); }
        let bundle = Self { directories, held, length };
        bundle.check()?;
        Ok(bundle)
    }

    fn parent(&self) -> io::Result<&Held> { self.directories.last().ok_or_else(refused) }

    fn check(&self) -> io::Result<()> {
        for dir in &self.directories { dir.check()?; }
        self.held.check()?;
        if self.held.file.metadata()?.len() != self.length { return Err(refused()); }
        Ok(())
    }

    fn read_index(mut self) -> io::Result<HeldBundleInput> {
        self.check()?;
        // Unbuffered reads consume exactly the typed header, never payload.
        let manifest = ModuleTreeManifest::read_header(&mut self.held.file)?;
        let offset = manifest.canonical_bytes().len() as u64;
        if self.held.file.stream_position()? != offset || offset.checked_add(manifest.payload_len()) != Some(self.length) {
            return Err(refused());
        }
        self.check()?;
        Ok(HeldBundleInput { source: self, manifest })
    }
}

pub(crate) struct HeldBundleInput {
    source: HeldBundleFile,
    manifest: ModuleTreeManifest,
}

impl HeldBundleInput {
    pub(crate) fn prepare_import<'lease>(
        self, first: &VerifiedAccountPolicyRead<'lease>, route: GitModuleRoute, raw_tag: &str, commit: &str,
    ) -> Result<PreparedBundleImport<'lease>, OfflineStoreRefusal> {
        let full_ref = route.stable_ref();
        let claims = GitReleaseClaims::new(route, &full_ref, raw_tag, commit,
            *self.manifest.content_id().as_bytes()).map_err(OfflineStoreRefusal::Approval)?;
        let import = prepare_offline_import(first, claims, self.manifest.canonical_bytes())?;
        Ok(PreparedBundleImport { import, bundle: self })
    }

    pub(super) fn require_disjoint_store(&self, store: &StoreNamespace, expected: &ModuleTreeManifest) -> io::Result<()> {
        self.source.check()?;
        if self.manifest.canonical_bytes() != expected.canonical_bytes() { return Err(refused()); }
        let parent = self.source.parent()?;
        store.require_disjoint_directory(&parent.file)?;
        self.source.check()
    }

    pub(super) fn into_payload(mut self) -> io::Result<HeldPayload> {
        self.source.check()?;
        if self.source.held.file.stream_position()? != self.manifest.canonical_bytes().len() as u64 {
            return Err(refused());
        }
        let remaining = self.manifest.payload_len();
        Ok(HeldPayload { input: self, remaining })
    }
}

pub(crate) struct PreparedBundleImport<'lease> {
    import: PreparedOfflineImport<'lease>,
    bundle: HeldBundleInput,
}

impl PreparedBundleImport<'_> {
    pub(crate) fn verify_and_import(
        self, current: &VerifiedAccountPolicyRead<'_>, store: &StoreNamespace,
    ) -> Result<ImportOutcome, OfflineStoreRefusal> {
        let Self { import, bundle } = self;
        // Existing/busy does not call this closure. The existing publisher
        // still owns the exact per-member copy, digest, raw EOF and publication.
        import.verify_and_import(current, store, bundle)
    }
}

pub(super) struct HeldPayload { input: HeldBundleInput, remaining: u64 }

impl Read for HeldPayload {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() { return Ok(0); }
        if self.remaining == 0 {
            self.input.source.check()?;
            // Read the actual EOF; a length-limited reader would hide a tail.
            return self.input.source.held.file.read(&mut buffer[..1]);
        }
        let cap = self.remaining.min(buffer.len() as u64) as usize;
        let count = self.input.source.held.file.read(&mut buffer[..cap])?;
        self.remaining -= count as u64;
        Ok(count)
    }
}

/// A refusal of receiver-side content verification, not a trust decision.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModuleVerifyError { ExpectedId, Bundle, ContentId, Payload, Role }

/// Verify the canonical index and every actual member against an independent
/// expected content ID. Does not parse Wang source, publish, or grant trust.
pub fn verify_local_module_bundle(
    bundle_path: &Path, expected: &str,
) -> Result<String, ModuleVerifyError> {
    use ModuleVerifyError as Error;
    let expected = ContentId::parse(expected).map_err(|_| Error::ExpectedId)?;
    let HeldBundleInput { mut source, manifest } = HeldBundleFile::open(bundle_path)
        .and_then(HeldBundleFile::read_index).map_err(|_| Error::Bundle)?;
    if manifest.content_id() != expected { return Err(Error::ContentId); }
    manifest.verify_ordinary_payload(&mut source.held.file)?;
    let mut extra = [0; 1];
    if source.held.file.stream_position().map_err(|_| Error::Payload)? != source.length
        || source.held.file.read(&mut extra).map_err(|_| Error::Payload)? != 0
    { return Err(Error::Payload); }
    source.check().map_err(|_| Error::Bundle)?;
    Ok(expected.to_string())
}

/// Result of inert source-content import. Neither success is activation.
#[derive(Debug, Eq, PartialEq)]
pub enum ModuleImportOutcome {
    Reused { content_id: String },
    VerifiedUnderLease { content_id: String },
    Busy,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModuleImportError { Claims, Bundle, Approval, Store }

/// Import one explicit local file under a preexisting exact account approval
/// and provisioned private store. Caller spellings and index bytes are claims.
/// No project, network, auto-approval, fallback, lock or activation is used.
pub fn import_local_module(
    bundle: &Path, origin: &str, subdir: &str, module: &str, version: &str, raw_tag: &str, commit: &str,
) -> Result<ModuleImportOutcome, ModuleImportError> {
    use ModuleImportError as Error;
    let origin = PortableHttpsOrigin::parse(origin).map_err(|_| Error::Claims)?;
    let route = GitModuleRoute::new(origin, subdir, module, version).map_err(|_| Error::Claims)?;
    if raw_tag.len() != commit.len() || !exact_git_object(raw_tag) || !exact_git_object(commit) {
        return Err(Error::Claims);
    }
    let policy = AccountPolicyLease::open_current_route(&route).map_err(|_| Error::Approval)?;
    let first = policy.observe().map_err(|_| Error::Approval)?;
    let held = HeldBundleFile::open(bundle).map_err(|_| Error::Bundle)?;
    let folder = held.parent().map_err(|_| Error::Bundle)?;
    first.require_separate_bundle_parent(&folder.file).map_err(|_| Error::Approval)?;
    // The preexisting store issuer uses this exact physical directory only
    // as an exclusion. No project discovery or synthetic project is involved.
    let boundary = LocalWorkspaceRoot::open(&folder.path).map_err(|_| Error::Bundle)?;
    if boundary.path() != folder.path.as_path() { return Err(Error::Bundle); }
    folder.check().map_err(|_| Error::Bundle)?;
    let config = StoreRootConfig::capture().map_err(|_| Error::Store)?;
    let store = StoreNamespace::open_prepared_private(&config, &boundary).map_err(|_| Error::Store)?;
    first.require_separate_store(&store).map_err(|_| Error::Approval)?;
    store.require_disjoint_directory(&folder.file).map_err(|_| Error::Store)?;

    let input = held.read_index().map_err(|_| Error::Bundle)?;
    let prepared = input.prepare_import(&first, route, raw_tag, commit).map_err(import_error)?;
    let current = policy.observe().map_err(|_| Error::Approval)?;
    current.require_separate_bundle_parent(
        &prepared.bundle.source.parent().map_err(|_| Error::Bundle)?.file,
    ).map_err(|_| Error::Approval)?;
    match prepared.verify_and_import(&current, &store).map_err(import_error)? {
        ImportOutcome::Reused(value) => Ok(ModuleImportOutcome::Reused { content_id: value.content.to_string() }),
        ImportOutcome::VerifiedUnderLease(value) =>
            Ok(ModuleImportOutcome::VerifiedUnderLease { content_id: value.content.to_string() }),
        ImportOutcome::Busy => Ok(ModuleImportOutcome::Busy),
    }
}

fn import_error(error: OfflineStoreRefusal) -> ModuleImportError {
    match error {
        OfflineStoreRefusal::Approval(_) => ModuleImportError::Approval,
        OfflineStoreRefusal::Content => ModuleImportError::Bundle,
        _ => ModuleImportError::Store,
    }
}

/// Native local preview failures. Only a complete admitted result can reach
/// the sink; an I/O failure at the sink may truncate the delivery.
#[derive(Debug)]
pub(crate) enum LocalRangePreviewError {
    Input,
    Claims(String),
    Approval,
    Store,
    Resolve(String),
    Output,
}

/// The filesystem marker is cooperative source-watch evidence only. It
/// grants no package/store authority or permission to edit the checkout.
const WATCH_BATCH_MARKER_BYTES: u64 = 28;

#[derive(Clone)]
pub(crate) struct WatchBatchRoot {
    path: PathBuf,
    id: Id,
}

impl WatchBatchRoot {
    pub(crate) fn path(&self) -> &Path { &self.path }

    pub(crate) fn read_marker(&self) -> io::Result<HeldWatchBatchMarker> {
        let raw = self.path.join("wang.watch-batch");
        let marker = HeldWatchBatchMarker::at(&raw)?;
        if marker.input.parent()?.id != self.id { return Err(refused()); }
        Ok(marker)
    }
}

/// Holds the exact marker and directory lineage without share-write/delete.
pub(crate) struct HeldWatchBatchMarker {
    input: HeldBundleFile,
    raw: Vec<u8>,
}

impl HeldWatchBatchMarker {
    pub(crate) fn open(root: &Path) -> io::Result<Self> {
        Self::at(&fixed_local_config_request(root, "\\wang.watch-batch")?)
    }

    fn at(path: &Path) -> io::Result<Self> {
        let mut input = HeldBundleFile::open_bounded(path, 1, WATCH_BATCH_MARKER_BYTES)?;
        let raw = read_navigation_file(&mut input.held, WATCH_BATCH_MARKER_BYTES)?;
        input.check()?;
        Ok(Self { input, raw })
    }

    pub(crate) fn bytes(&self) -> &[u8] { &self.raw }

    pub(crate) fn root(&self) -> io::Result<WatchBatchRoot> {
        let parent = self.input.parent()?;
        Ok(WatchBatchRoot { path: parent.path.clone(), id: parent.id })
    }

    pub(crate) fn configuration(&self) -> io::Result<HeldWatchBatchConfig> {
        const CAP: u64 = 64 * 1024;
        let root = self.input.parent()?;
        let mut file = Held::open(root.path.join("wang.toml"), false)?;
        let lock = root.path.join("wang.lock");
        if file.id.volume != root.id.volume || open_navigation_lock(&lock)?.is_some() {
            return Err(refused());
        }
        let bytes = read_navigation_file(&mut file, CAP)?;
        self.input.check()?;
        Ok(HeldWatchBatchConfig { file, lock, bytes })
    }

    pub(crate) fn pin_for_queue(&self) -> io::Result<QueuedWatchBatchMarker> {
        use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_DELETE;
        self.input.check()?;
        // Keep this exact original inode alive once the short exclusive-to-
        // mutation observation is released, but allow a same-directory rename.
        let held = &self.input.held;
        let retained = File::options().read(true).share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | OPEN_NO_RECALL).open(&held.path)?;
        if checked_identity(&retained, &held.path, false, held.max_path_units)? != held.id {
            return Err(refused());
        }
        Ok(QueuedWatchBatchMarker {
            root: self.root()?, id: held.id, raw: self.raw.clone(), _retained: retained,
        })
    }
}

pub(crate) struct HeldWatchBatchConfig {
    file: Held,
    lock: PathBuf,
    bytes: Vec<u8>,
}

impl HeldWatchBatchConfig {
    pub(crate) fn path(&self) -> &Path { &self.file.path }
    pub(crate) fn bytes(&self) -> &[u8] { &self.bytes }

    pub(crate) fn recheck(&self) -> io::Result<()> {
        self.file.check()?;
        if open_navigation_lock(&self.lock)?.is_some() { return Err(refused()); }
        Ok(())
    }
}

pub(crate) struct QueuedWatchBatchMarker {
    root: WatchBatchRoot,
    id: Id,
    raw: Vec<u8>,
    _retained: File,
}

impl QueuedWatchBatchMarker {
    pub(crate) fn hold_for_activate(&self) -> io::Result<HeldWatchBatchMarker> {
        let marker = self.root.read_marker()?;
        if marker.input.held.id != self.id || marker.raw != self.raw { return Err(refused()); }
        Ok(marker)
    }
}

const NAVIGATION_CONFIG_BYTES: u64 = 64 * 1024;

fn fixed_local_config_request(request: &Path, suffix: &str) -> io::Result<PathBuf> {
    let cwd;
    let path = if request.as_os_str() == "." {
        cwd = std::env::current_dir()?;
        cwd.as_path()
    } else {
        request
    };
    // Do not Path::join a verbatim input: Windows joins can normalize
    // components before explicit_path gets to reject the raw spelling.
    let raw = path.to_str().ok_or_else(refused)?;
    if raw.is_empty() || raw.ends_with(['\\', '/'])
        || raw.encode_utf16().take(MAX_PATH_UNITS + 1).count() > MAX_PATH_UNITS - suffix.len()
    {
        return Err(refused());
    }
    // HeldBundleFile::open_bounded runs explicit_path on these exact bytes,
    // rejects unsupported DOS roots, and checks GetDriveType before any open.
    Ok(PathBuf::from(format!("{raw}{suffix}")))
}

fn read_navigation_file(held: &mut Held, cap: u64) -> io::Result<Vec<u8>> {
    held.check()?;
    let length = held.file.metadata()?.len();
    if length > cap { return Err(refused()); }
    let mut raw = Vec::with_capacity(length as usize);
    (&mut held.file).take(length + 1).read_to_end(&mut raw)?;
    if raw.len() as u64 != length || held.file.metadata()?.len() != length {
        return Err(refused());
    }
    held.check()?;
    Ok(raw)
}

fn open_navigation_lock(path: &Path) -> io::Result<Option<Held>> {
    use windows_sys::Win32::Foundation::ERROR_FILE_NOT_FOUND;
    match Held::open(path.to_owned(), false) {
        Ok(lock) => Ok(Some(lock)),
        Err(error) if error.raw_os_error() == Some(ERROR_FILE_NOT_FOUND as i32) => Ok(None),
        Err(error) => Err(error),
    }
}

/// New navigation only. Raw fixed local-drive admission, held ordinary
/// ancestry and fixed config bytes precede any callback. Keep those handles
/// through acceptance. A missing lock is only an observed absence here.
fn with_navigation_held_package<T>(
    request: &Path, inspect: impl FnOnce(&Held, &[u8], Option<&[u8]>) -> T,
) -> io::Result<T> {
    let path = fixed_local_config_request(request, "\\wang.toml")?;
    let mut manifest = HeldBundleFile::open_bounded(&path, 1, NAVIGATION_CONFIG_BYTES)?;
    let raw = read_navigation_file(&mut manifest.held, NAVIGATION_CONFIG_BYTES)?;
    let root = manifest.parent()?.path.clone();
    if root.as_os_str().encode_wide().count() > MAX_PATH_UNITS - "\\wang.lock".len() {
        return Err(refused());
    }
    // The parent comes from the admitted, still-held manifest chain; only this
    // fixed ordinary leaf is considered, never a path taken from the packet.
    let lock_path = root.join("wang.lock");
    let mut lock = open_navigation_lock(&lock_path)?;
    if lock.as_ref().is_some_and(|file| file.id.volume != manifest.held.id.volume) {
        return Err(refused());
    }
    let lock_bytes = lock.as_mut().map(|file| read_navigation_file(file, NAVIGATION_CONFIG_BYTES)).transpose()?;
    let result = inspect(manifest.parent()?, &raw, lock_bytes.as_deref());
    manifest.check()?;
    match (&lock, &lock_bytes) {
        (Some(file), Some(bytes)) => {
            file.check()?;
            if file.file.metadata()?.len() != bytes.len() as u64 { return Err(refused()); }
        }
        (None, None) if open_navigation_lock(&lock_path)?.is_none() => {}
        _ => return Err(refused()),
    }
    Ok(result)
}

/// A capability to read only already-authorized affected-check inputs below
/// the live workspace marker's directory. No cache or ordinary path fallback.
pub(crate) struct AffectedWorkspaceRoot<'a> {
    root: &'a Held,
    marker: &'a [u8],
}

impl AffectedWorkspaceRoot<'_> {
    pub(crate) fn path(&self) -> &Path { &self.root.path }
    pub(crate) fn marker(&self) -> &[u8] { self.marker }

    pub(crate) fn read_source(
        &self, members: &crate::project::local_plan::ExplicitMembers,
        owner: &Path, path: &Path, cap: usize,
    ) -> io::Result<String> {
        if self.path() != members.root.path() || cap > 1024 * 1024 {
            return Err(refused());
        }
        members.validate_source(owner, path, path).map_err(io::Error::other)?;
        self.with_source_file(owner, path, |source| {
            let raw = read_navigation_file(source, cap as u64)?;
            // The descriptor's owner is frozen; the leaf identity is fresh.
            members.validate_source(owner, path, path).map_err(io::Error::other)?;
            String::from_utf8(raw).map_err(|_| refused())
        })
    }

    /// Confirm the already selected declaration owner and exact file name,
    /// without a path canonicalize or reading any source payload.
    pub(crate) fn prove_source_file(&self, owner: &Path, path: &Path) -> io::Result<()> {
        self.with_source_file(owner, path, |_| Ok(()))
    }

    /// The explicit plan supplies only its already admitted member's direct
    /// manifest path. Freeze bytes for the plan; reopen fresh on resampling.
    pub(crate) fn read_member_config(&self, path: &Path) -> io::Result<String> {
        const DIRECT_CONFIG: &str = "wang.toml";
        let owner = path.parent().ok_or_else(refused)?;
        if path.file_name().and_then(|leaf| leaf.to_str()) != Some(DIRECT_CONFIG) {
            return Err(refused());
        }
        // The admitted 64-component/2048-byte member path excludes its
        // direct descriptor name; source limits remain exactly as before.
        self.with_selected_file(owner, path, 65, MAX_PATH_UNITS + 1 + 2048 + 1 + DIRECT_CONFIG.len(),
            |input| {
                let raw = read_navigation_file(input, NAVIGATION_CONFIG_BYTES)?;
                String::from_utf8(raw).map_err(|_| refused())
            })
    }

    fn with_source_file<T>(
        &self, owner: &Path, path: &Path, inspect: impl FnOnce(&mut Held) -> io::Result<T>,
    ) -> io::Result<T> {
        if path.extension().and_then(|ext| ext.to_str()) != Some("wang") {
            return Err(refused());
        }
        self.with_selected_file(owner, path, 64, MAX_PATH_UNITS + 1 + 2048, inspect)
    }

    fn with_selected_file<T>(
        &self, owner: &Path, path: &Path, max_depth: usize, max_path_units: usize,
        inspect: impl FnOnce(&mut Held) -> io::Result<T>,
    ) -> io::Result<T> {
        let relative = path.strip_prefix(self.path()).map_err(|_| refused())?;
        let parts = relative.components().take(max_depth + 1).collect::<Vec<_>>();
        if parts.is_empty() || parts.len() > max_depth { return Err(refused()); }

        self.root.check()?;
        let mut at = self.path().to_owned();
        let mut directories = Vec::with_capacity(parts.len() - 1);
        let mut parts = parts.into_iter();
        let leaf = parts.next_back().ok_or_else(refused)?;
        for part in parts {
            let Component::Normal(name) = part else { return Err(refused()); };
            at.push(name);
            let dir = Held::open_at(at.clone(), true, max_path_units)?;
            if dir.id.volume != self.root.id.volume { return Err(refused()); }
            directories.push(dir);
        }
        if owner != self.path() && !directories.iter().any(|dir| dir.path == owner) {
            return Err(refused());
        }
        let Component::Normal(name) = leaf else { return Err(refused()); };
        at.push(name);
        if at != path { return Err(refused()); }
        let mut source = Held::open_at(at, false, max_path_units)?;
        if source.id.volume != self.root.id.volume { return Err(refused()); }
        let result = inspect(&mut source)?;
        source.check()?;
        for directory in &directories { directory.check()?; }
        self.root.check()?;
        Ok(result)
    }
}

/// Held fixed-local-drive workspace marker for the opt-in affected check.
pub(crate) fn with_affected_workspace_root<T>(
    request: &Path, inspect: impl FnOnce(AffectedWorkspaceRoot<'_>) -> T,
) -> io::Result<T> {
    let path = fixed_local_config_request(request, "\\wang.project.toml")?;
    let mut marker = HeldBundleFile::open_bounded(&path, 1, NAVIGATION_CONFIG_BYTES)?;
    let raw = read_navigation_file(&mut marker.held, NAVIGATION_CONFIG_BYTES)?;
    let result = inspect(AffectedWorkspaceRoot { root: marker.parent()?, marker: &raw });
    marker.check()?;
    Ok(result)
}

pub(crate) fn with_navigation_package<T>(
    request: &Path, inspect: impl FnOnce(&Path, &[u8], Option<&[u8]>) -> T,
) -> io::Result<T> {
    with_navigation_held_package(request, |root, config, lock| inspect(&root.path, config, lock))
}

pub(crate) fn with_navigation_leaf<T>(
    request: &Path, relative: &str, inspect: impl FnOnce(&Path, &[u8], Option<&[u8]>, &[u8]) -> T,
) -> io::Result<T> {
    const LEAF_BYTES: u64 = 1024 * 1024;
    if relative.len() > MAX_PATH_UNITS || !relative.ends_with(".wang")
        || !relative.split('/').all(leaf_name)
    {
        return Err(refused());
    }
    with_navigation_held_package(request, |root, config, lock| {
        let mut path = root.path.clone();
        // The caller explicitly supplied this portable label. Every component
        // passed the ordinary grammar before any package file was opened.
        for name in relative.split('/') { path.push(name); }
        let mut leaf = HeldBundleFile::open_bounded(&path, 1, LEAF_BYTES)?;
        root.check()?;
        // Require exact held ancestry, not only a string prefix or basename.
        if !leaf.directories.iter().any(|dir| dir.path == root.path && dir.id == root.id) {
            return Err(refused());
        }
        let raw = read_navigation_file(&mut leaf.held, LEAF_BYTES)?;
        let result = inspect(&root.path, config, lock, &raw);
        leaf.check()?;
        root.check()?;
        Ok(result)
    })?
}

/// Advisory navigation input only. Reuse the existing exact ordinary local
/// file custody, without interpreting a bundle or consulting approval/store.
pub(crate) fn with_navigation_packet<T>(
    request: &Path, inspect: impl FnOnce(&[u8]) -> T,
) -> io::Result<T> {
    let mut source = HeldBundleFile::open_bounded(request, 1, 256 * 1024)?;
    let mut bytes = Vec::with_capacity(source.length as usize);
    (&mut source.held.file).take(source.length + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != source.length { return Err(refused()); }
    source.check()?;
    let inspected = inspect(&bytes);
    source.check()?;
    Ok(inspected)
}

struct HeldPreviewCapsule {
    source: HeldBundleFile,
    bytes: Vec<u8>,
}

impl HeldPreviewCapsule {
    fn open(request: &Path) -> io::Result<Self> {
        let mut source = HeldBundleFile::open_bounded(request, 1, MAX_RESOLVE_CAPSULE_BYTES as u64)?;
        let mut bytes = Vec::with_capacity(source.length as usize);
        (&mut source.held.file).take(source.length + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != source.length { return Err(refused()); }
        source.check()?;
        Ok(Self { source, bytes })
    }

    fn parent(&self) -> io::Result<&Held> { self.source.parent() }

    fn check(&self) -> io::Result<()> { self.source.check() }
}

/// Resolve only an explicit readonly installed snapshot. No default search,
/// speculative store reads before account admission, real authoring/import,
/// network, lock or activation. The capsule's parent is a physical exclusion,
/// not an application manifest or grant. Call only with a bounded output sink.
pub(crate) fn plan_local_range_preview(
    request: &Path, emit: impl FnOnce(&[u8]) -> io::Result<()>,
) -> Result<(), LocalRangePreviewError> {
    use LocalRangePreviewError as Error;
    let capsule = HeldPreviewCapsule::open(request).map_err(|_| Error::Input)?;
    let intent = PreviewIntent::parse(&capsule.bytes).map_err(Error::Claims)?;
    let (scope, intents) = intent.into_parts();
    let folder = capsule.parent().map_err(|_| Error::Input)?;
    let boundary = LocalWorkspaceRoot::open(&folder.path).map_err(|_| Error::Input)?;
    if boundary.path() != folder.path.as_path() { return Err(Error::Input); }
    folder.check().map_err(|_| Error::Input)?;

    // One separately verified existing lease per exact canonical route/version.
    // The request, ContentId/configuration cannot manufacture account authority.
    let leases = intents.iter().map(|candidate| AccountPolicyLease::open_current_route(&candidate.route))
        .collect::<Result<Vec<_>, _>>().map_err(|_| Error::Approval)?;
    let first = leases.iter().map(AccountPolicyLease::observe)
        .collect::<Result<Vec<_>, _>>().map_err(|_| Error::Approval)?;
    for observed in &first {
        observed.require_separate_bundle_parent(&folder.file).map_err(|_| Error::Approval)?;
    }
    let mut pending = Vec::with_capacity(intents.len());
    let mut content_ids = Vec::with_capacity(intents.len());
    for (CandidateIntent { content_id, claims, .. }, observed) in intents.into_iter().zip(&first) {
        pending.push(observed.check_claims(claims).map_err(|_| Error::Approval)?);
        content_ids.push(content_id);
    }

    // All independent claim checks succeed before any candidate metadata is
    // inspected. Store opening has no acquisition/publish/fallback mode here.
    let config = StoreRootConfig::capture().map_err(|_| Error::Store)?;
    let store = StoreNamespace::open_prepared_private(&config, &boundary).map_err(|_| Error::Store)?;
    store.require_disjoint_directory(&folder.file).map_err(|_| Error::Store)?;
    for observed in &first {
        observed.require_separate_store(&store).map_err(|_| Error::Approval)?;
    }
    let distinct = content_ids.iter().copied().collect::<BTreeSet<_>>();
    let mut metadata = BTreeMap::new();
    for content in distinct {
        // Same physically held tree can supply more than one independent
        // release, but account proof is not deduplicated by content hash.
        metadata.insert(content, store.hold_range_inputs(content).map_err(|_| Error::Store)?);
    }
    let fresh = leases.iter().map(AccountPolicyLease::observe)
        .collect::<Result<Vec<_>, _>>().map_err(|_| Error::Approval)?;
    for observed in &fresh {
        observed.require_separate_bundle_parent(&folder.file).map_err(|_| Error::Approval)?;
    }
    let sources = pending.iter().zip(&fresh).zip(content_ids)
        .map(|((pending, fresh), content)| {
            let metadata = metadata.get(&content).ok_or(Error::Store)?;
            Ok(ApprovedInstalledRange { pending, fresh, metadata })
        }).collect::<Result<Vec<_>, Error>>()?;

    // Source tree, policy, and capsule handles through recheck and output.
    plan_approved_installed(&capsule.bytes, &scope, &sources, |response| {
        capsule.check().map_err(|_| Error::Input)?;
        emit(response).map_err(|_| Error::Output)
    }).map_err(|error| match error {
        InstalledPreviewError::Approval => Error::Approval,
        InstalledPreviewError::Store => Error::Store,
        InstalledPreviewError::Resolve(detail) => Error::Resolve(detail),
    })?
}

#[cfg(test)]
mod native_range_preview_input_tests {
    use super::*;
    use std::{fs, sync::atomic::{AtomicUsize, Ordering}};

    struct OwnedCapsule(PathBuf);

    impl Drop for OwnedCapsule {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("Range.toml"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn held_capsule_refusals_do_not_reach_account_store_or_output() {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let temporary = std::env::temp_dir();
        let scratch = (0..16).find_map(|_| {
            let slot = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = temporary.join(format!("wang-range-input-{}-{slot}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => Some(OwnedCapsule(path)),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
                Err(error) => panic!("cannot reserve owned fixture: {error}"),
            }
        }).expect("owned fixture");
        let path = scratch.0.join("Range.toml");
        let malformed = b"version=2\n";
        fs::write(&path, malformed).unwrap();
        {
            let held = HeldPreviewCapsule::open(&path).unwrap();
            assert_eq!(held.bytes, malformed);
            let writer = fs::OpenOptions::new().write(true).open(&path).unwrap_err();
            assert_eq!(writer.raw_os_error(), Some(32), "expected held native write-share refusal");
            held.check().unwrap();
        }
        assert!(matches!(plan_local_range_preview(&path, |_| panic!("malformed result escaped")),
            Err(LocalRangePreviewError::Claims(_))));
        fs::write(&path, vec![b'x'; MAX_RESOLVE_CAPSULE_BYTES + 1]).unwrap();
        assert!(matches!(plan_local_range_preview(&path, |_| panic!("oversized result escaped")),
            Err(LocalRangePreviewError::Input)));
    }
}
