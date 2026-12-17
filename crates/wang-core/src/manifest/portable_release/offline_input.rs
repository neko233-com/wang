//! One prepared local WANGTR01 bundle. The opener touches only the index;
//! the same held handle supplies payload bytes after policy and store lease.
//! No archive consumer, filesystem search, activation or trust is minted here.

use super::{
    account_policy::VerifiedAccountPolicyRead,
    offline_store::{prepare_offline_import, ImportOutcome, OfflineStoreRefusal, PreparedOfflineImport},
    GitModuleRoute, GitReleaseClaims,
};
use crate::{
    manifest::store::{ModuleTreeManifest, StoreNamespace, MAX_BUNDLE_BYTES},
    project::LocalWorkspaceRoot,
};
use std::{
    fs::File,
    io::{self, Read, Seek},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::AsRawHandle},
    path::{Component, Path, PathBuf, Prefix},
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileInformationByHandle, GetFileType, GetFinalPathNameByHandleW,
    GetVolumeInformationByHandleW, BY_HANDLE_FILE_INFORMATION, FILE_ATTRIBUTE_DIRECTORY,
    FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_TYPE_DISK,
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

struct Held { file: File, path: PathBuf, id: Id, directory: bool }

fn checked_identity(file: &File, path: &Path, directory: bool) -> io::Result<Id> {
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
    let mut name = [0u16; MAX_PATH_UNITS + 1];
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
        let flags = FILE_FLAG_OPEN_REPARSE_POINT | OPEN_NO_RECALL
            | if directory { FILE_FLAG_BACKUP_SEMANTICS } else { 0 };
        let file = File::options().read(true).share_mode(FILE_SHARE_READ)
            .custom_flags(flags).open(&path)?;
        let id = checked_identity(&file, &path, directory)?;
        Ok(Self { file, path, id, directory })
    }

    fn check(&self) -> io::Result<()> {
        if checked_identity(&self.file, &self.path, self.directory)? != self.id {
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

pub(crate) struct HeldBundleInput {
    directories: Vec<Held>,
    held: Held,
    manifest: ModuleTreeManifest,
    length: u64,
}

impl HeldBundleInput {
    /// The caller explicitly supplies its admitted non-store input directory
    /// and single leaf name. This constructor does not pick or approve either
    /// the account authority or the separate provisioned destination store.
    pub(crate) fn open(parent: &LocalWorkspaceRoot, leaf: &str) -> io::Result<Self> {
        let boundary = parent.path();
        let mut parts = boundary.components();
        let Some(Component::Prefix(prefix)) = parts.next() else { return Err(refused()); };
        let Prefix::VerbatimDisk(drive) = prefix.kind() else { return Err(refused()); };
        if parts.next() != Some(Component::RootDir) || !parts.all(|part| matches!(part, Component::Normal(_)))
            || !leaf_name(leaf)
        {
            return Err(refused());
        }
        let path = boundary.join(leaf);
        if path.as_os_str().encode_wide().count() > MAX_PATH_UNITS { return Err(refused()); }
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
        let mut held = Held::open(path, false)?;
        if held.id.volume != directories.first().ok_or_else(refused)?.id.volume { return Err(refused()); }
        let length = held.file.metadata()?.len();
        if length < 10 || length > MAX_BUNDLE_BYTES { return Err(refused()); }
        // Unbuffered File reads exactly the typed header, never payload read-ahead.
        let manifest = ModuleTreeManifest::read_header(&mut held.file)?;
        let offset = manifest.canonical_bytes().len() as u64;
        if held.file.stream_position()? != offset || offset.checked_add(manifest.payload_len()) != Some(length) {
            return Err(refused());
        }
        let admitted = Self { directories, held, manifest, length };
        admitted.check()?;
        Ok(admitted)
    }

    fn check(&self) -> io::Result<()> {
        for dir in &self.directories { dir.check()?; }
        self.held.check()?;
        if self.held.file.metadata()?.len() != self.length { return Err(refused()); }
        Ok(())
    }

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
        self.check()?;
        if self.manifest.canonical_bytes() != expected.canonical_bytes() { return Err(refused()); }
        let parent = self.directories.last().ok_or_else(refused)?;
        store.require_disjoint_directory(&parent.file)?;
        self.check()
    }

    pub(super) fn into_payload(mut self) -> io::Result<HeldPayload> {
        self.check()?;
        if self.held.file.stream_position()? != self.manifest.canonical_bytes().len() as u64 {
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
            self.input.check()?;
            // Read the actual EOF; a length-limited reader would hide a tail.
            return self.input.held.file.read(&mut buffer[..1]);
        }
        let cap = self.remaining.min(buffer.len() as u64) as usize;
        let count = self.input.held.file.read(&mut buffer[..cap])?;
        self.remaining -= count as u64;
        Ok(count)
    }
}
