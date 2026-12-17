//! Local Win64 resource store for a provisioned private directory. Holds
//! cooperating-writer and parent-directory custody, not a sandbox for a
//! hostile same-user process. Publication is immutable per file; the caller
//! alone may activate the returned snapshot key. No power-loss guarantee.
use super::{prepare_pack, AssetId, GroupId, PackDescriptor, PackGroup, PackStats, PackStore, ShardObject, PACK_BUFFER_BYTES};
use sha2::{Digest, Sha256};
use std::{
    cell::Cell,
    fs::{self, File},
    io::{self, Read, Write},
    os::windows::{ffi::OsStrExt, fs::{MetadataExt, OpenOptionsExt}, io::AsRawHandle},
    path::{Component, Path, PathBuf, Prefix},
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};
use windows_sys::Win32::Storage::FileSystem::{
    GetDriveTypeW, GetFileInformationByHandle, GetFileType, MoveFileExW, BY_HANDLE_FILE_INFORMATION,
    FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SPARSE_FILE,
    FILE_FLAG_BACKUP_SEMANTICS,
    FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ, FILE_SHARE_WRITE, FILE_TYPE_DISK,
};

pub use read::stream::LocalResourceAssetStream;

const WRITER: &str = "writer.lock";
const SHARDS: &str = "shards";
const CATALOG: &str = "catalog";
static NONCE: AtomicU64 = AtomicU64::new(0);

fn invalid(message: &'static str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, message) }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Identity { volume: u32, file: u64 }

fn identify(file: &File, is_dir: bool) -> io::Result<Identity> {
    let handle = file.as_raw_handle();
    // Win32 writes a POD result for this live borrowed handle.
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileType(handle) } != FILE_TYPE_DISK
        || unsafe { GetFileInformationByHandle(handle, &mut info) } == 0
        || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY != 0) != is_dir
        || (!is_dir && info.nNumberOfLinks != 1)
    {
        return Err(invalid("pack path requires an ordinary uniquely linked object"));
    }
    let file = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
    if file == 0 { return Err(invalid("pack object has no file identity")); }
    Ok(Identity { volume: info.dwVolumeSerialNumber, file })
}

fn plain_path(path: &Path) -> io::Result<()> {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(invalid("pack store requires an exact canonical fixed-drive path"));
    };
    let Prefix::VerbatimDisk(letter) = prefix.kind() else {
        return Err(invalid("pack store requires an exact canonical fixed-drive path"));
    };
    let drive = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    if parts.next() != Some(Component::RootDir)
        || !parts.all(|part| matches!(part, Component::Normal(_)))
        || unsafe { GetDriveTypeW(drive.as_ptr()) } != 3
        || path.canonicalize()? != path
    {
        return Err(invalid("pack path is redirected or not a fixed local drive"));
    }
    // Canonical equality alone is not the policy: reject any reparse point
    // on the walked ancestor chain before any writer or file is opened.
    for ancestor in path.ancestors().filter(|part| matches!(part.components().nth(1), Some(Component::RootDir))) {
        if fs::symlink_metadata(ancestor)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid("pack path contains a reparse point"));
        }
    }
    Ok(())
}

struct HeldDir { path: PathBuf, file: File, id: Identity }

impl HeldDir {
    fn open(path: PathBuf) -> io::Result<Self> {
        plain_path(&path)?;
        let file = File::options().read(true).share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path)?;
        let id = identify(&file, true)?;
        Ok(Self { path, file, id })
    }

    fn try_clone(&self) -> io::Result<Self> {
        Ok(Self { path: self.path.clone(), file: self.file.try_clone()?, id: self.id })
    }

    fn check(&self) -> io::Result<()> {
        if identify(&self.file, true)? != self.id || Self::open(self.path.clone())?.id != self.id {
            return Err(invalid("pack directory identity changed"));
        }
        Ok(())
    }
}

fn file_options(share: u32) -> fs::OpenOptions {
    let mut options = File::options();
    options.share_mode(share).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
    options
}

/// Verify the exact size and content with one live, no-follow handle which
/// refuses other writers/deleters during this read. Never opens a source asset.
fn open_exact(path: &Path, volume: u32, object: ShardObject) -> io::Result<(File, Identity)> {
    if object.len > super::MAX_SHA256_MESSAGE_BYTES {
        return Err(invalid("pack object exceeds SHA-256 length"));
    }
    let file = file_options(FILE_SHARE_READ).read(true).open(path)?;
    let id = identify(&file, false)?;
    if id.volume != volume || file.metadata()?.len() != object.len {
        return Err(invalid("pack object volume or length mismatch"));
    }
    Ok((file, id))
}

#[derive(Clone, Copy)]
enum FilePolicy { Legacy, NonSparse }

impl FilePolicy {
    fn check(self, file: &File) -> io::Result<()> {
        if matches!(self, Self::NonSparse) && file.metadata()?.file_attributes() & FILE_ATTRIBUTE_SPARSE_FILE != 0 {
            return Err(invalid("striped resource route requires nonsparse ordinary files"));
        }
        Ok(())
    }

    fn open(self, path: &Path, volume: u32, object: ShardObject) -> io::Result<(File, Identity)> {
        let (file, id) = open_exact(path, volume, object)?;
        self.check(&file)?;
        Ok((file, id))
    }

    fn verify(self, path: &Path, volume: u32, object: ShardObject) -> io::Result<Identity> {
        let (mut file, id) = self.open(path, volume, object)?;
        verify_content(&mut file, object)?;
        Ok(id)
    }
}

fn verify(path: &Path, volume: u32, object: ShardObject) -> io::Result<Identity> {
    FilePolicy::Legacy.verify(path, volume, object)
}

fn verify_content(file: &mut impl Read, object: ShardObject) -> io::Result<()> {
    let mut hash = Sha256::new();
    let mut scratch = [0u8; PACK_BUFFER_BYTES];
    let mut remain = object.len;
    while remain != 0 {
        let n = remain.min(scratch.len() as u64) as usize;
        file.read_exact(&mut scratch[..n])?;
        hash.update(&scratch[..n]);
        remain -= n as u64;
    }
    let mut sentinel = [0];
    if file.read(&mut sentinel)? != 0 || <[u8; 32]>::from(hash.finalize()) != object.digest {
        return Err(invalid("pack object digest or EOF mismatch"));
    }
    Ok(())
}

struct Stage {
    path: PathBuf,
    file: Option<File>,
    id: Identity,
    bytes: u64,
    peak: Rc<Cell<u64>>,
    renamed: bool,
}

impl Stage {
    fn create(dir: &HeldDir, peak: &Rc<Cell<u64>>) -> io::Result<Self> {
        dir.check()?;
        for _ in 0..32 {
            let nonce = NONCE.fetch_add(1, Ordering::Relaxed);
            let path = dir.path.join(format!(".wang-stage-{:x}-{nonce:x}", std::process::id()));
            let file = match file_options(0).read(true).write(true).create_new(true).open(&path) {
                Ok(file) => file,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            };
            // A newly created name is not sufficient identity for later
            // unlink. On anomalous handles, close without attempting cleanup
            // by pathname and report the exact leaf for the provisioner.
            let id = identify(&file, false).map_err(|error| io::Error::new(
                error.kind(), format!("could not identify pack stage {:?}; left in place: {error}", path),
            ))?;
            let stage = Self { path, file: Some(file), id, bytes: 0, peak: Rc::clone(peak), renamed: false };
            if id.volume != dir.id.volume { return Err(invalid("stage is on another volume")); }
            return Ok(stage);
        }
        Err(io::Error::new(io::ErrorKind::AlreadyExists, "all pack stage names are occupied"))
    }
}

impl Write for Stage {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.file.as_mut().expect("live stage").write(buf)?;
        self.bytes += n as u64;
        self.peak.set(self.peak.get().max(self.bytes));
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> { self.file.as_mut().expect("live stage").flush() }
}

impl Drop for Stage {
    fn drop(&mut self) {
        drop(self.file.take());
        if !self.renamed {
            // No recursive or pattern deletion; a missing or different
            // identity is never removed. Custody excludes concurrent changes.
            if file_options(FILE_SHARE_READ).read(true).open(&self.path)
                .and_then(|file| identify(&file, false)).is_ok_and(|current| current == self.id)
            {
                let _ = fs::remove_file(&self.path);
            }
        }
    }
}

fn publish(stage: Stage, dir: &HeldDir, name: &str, object: ShardObject) -> io::Result<bool> {
    publish_with(stage, dir, name, object, FilePolicy::Legacy)
}

fn publish_with(
    mut stage: Stage, dir: &HeldDir, name: &str, object: ShardObject, policy: FilePolicy,
) -> io::Result<bool> {
    dir.check()?;
    if stage.path.parent() != Some(dir.path.as_path()) || stage.bytes != object.len {
        return Err(invalid("stage parent or length mismatch"));
    }
    stage.file.as_ref().expect("live stage").sync_all()?;
    drop(stage.file.take());
    if policy.verify(&stage.path, dir.id.volume, object)? != stage.id {
        return Err(invalid("stage identity changed"));
    }
    let target = dir.path.join(name);
    let wide = |path: &Path| path.as_os_str().encode_wide().chain(Some(0)).collect::<Vec<_>>();
    let from = wide(&stage.path);
    let to = wide(&target);
    // Distinct same-directory names. No replace, deferred or cross-volume
    // copy flag. A conflict cannot mutate an incumbent immutable object.
    let moved = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } != 0;
    let result = (!moved).then(io::Error::last_os_error);
    // Non-sparse admission, when requested, is on the same held no-follow
    // handle used to hash an incumbent, before any content read.
    match policy.open(&target, dir.id.volume, object) {
        // This exact uniquely linked file was already hashed before rename;
        // don't perform a second full payload read on a successful publish.
        Ok((_, id)) if id == stage.id => { stage.renamed = true; Ok(true) }
        Ok((mut file, _)) if !moved => { verify_content(&mut file, object)?; Ok(false) }
        Err(error) if !moved && error.kind() == io::ErrorKind::NotFound => Err(result.expect("failed rename")),
        Err(error) => Err(error),
        _ => Err(invalid("published pack object has a different identity")),
    }
}

fn shard_name(object: ShardObject) -> String { format!("{}.bin", hex::encode(object.digest)) }

/// Logical bytes written, not allocation units or a volume high-water mark.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct DiskStats {
    pub newly_published_shard_bytes: u64,
    pub newly_published_metadata_bytes: u64,
    pub peak_owned_stage_bytes: u64,
    pub verified_retained_shards: usize,
    pub verified_retained_shard_bytes: u64,
}

struct LocalFiles {
    shards: HeldDir,
    catalog: HeldDir,
    usage: DiskStats,
    peak: Rc<Cell<u64>>,
}

impl PackStore for LocalFiles {
    type Stage = Stage;

    fn begin_shard(&mut self) -> io::Result<Self::Stage> { Stage::create(&self.shards, &self.peak) }

    fn seal_shard(&mut self, stage: Self::Stage, object: ShardObject) -> io::Result<()> {
        if publish(stage, &self.shards, &shard_name(object), object)? {
            self.usage.newly_published_shard_bytes += object.len;
        }
        Ok(())
    }

    fn confirm_retained(&mut self, object: ShardObject) -> io::Result<()> {
        self.shards.check()?;
        verify(&self.shards.path.join(shard_name(object)), self.shards.id.volume, object)?;
        self.usage.verified_retained_shards += 1;
        self.usage.verified_retained_shard_bytes += object.len;
        Ok(())
    }
}

impl LocalFiles {
    fn metadata(&mut self, data: &[u8], digest: [u8; 32], suffix: &str) -> io::Result<String> {
        self.metadata_with(data, digest, suffix, FilePolicy::Legacy)
    }

    fn metadata_with(
        &mut self, data: &[u8], digest: [u8; 32], suffix: &str, policy: FilePolicy,
    ) -> io::Result<String> {
        let name = format!("{}.{}", hex::encode(digest), suffix);
        self.catalog.check()?;
        let obj = ShardObject { digest, len: data.len() as u64 };
        match policy.verify(&self.catalog.path.join(&name), self.catalog.id.volume, obj) {
            Ok(_) => return Ok(name),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {},
            Err(error) => return Err(error),
        }
        let mut stage = Stage::create(&self.catalog, &self.peak)?;
        stage.write_all(data)?;
        if publish_with(stage, &self.catalog, &name, obj, policy)? {
            self.usage.newly_published_metadata_bytes += obj.len;
        }
        Ok(name)
    }
}

/// Provision an ordinary private local directory with ordinary, already
/// present writer.lock, shards/ and catalog/. This never creates a store
/// from an ambient location, repairs it, or changes trust on failure.
pub struct LocalPackStore {
    root: HeldDir,
    writer: File,
    writer_id: Identity,
    files: LocalFiles,
}

pub struct LocalSnapshot {
    pub descriptor: PackDescriptor,
    pub pack: PackStats,
    pub disk: DiskStats,
    /// Immutable key relative to the store. Hand off only on Ok.
    pub manifest_key: String,
    pub manifest_sha256: [u8; 32],
}

impl LocalPackStore {
    pub fn open(root: &Path) -> io::Result<Self> {
        let root = HeldDir::open(root.to_owned())?;
        let writer = file_options(0).read(true).open(root.path.join(WRITER))?;
        let writer_id = identify(&writer, false)?;
        let shards = HeldDir::open(root.path.join(SHARDS))?;
        let catalog = HeldDir::open(root.path.join(CATALOG))?;
        if [writer_id.volume, shards.id.volume, catalog.id.volume].into_iter().any(|id| id != root.id.volume)
            || shards.id == catalog.id
        {
            return Err(invalid("not distinct same-volume pack paths"));
        }
        let files = LocalFiles { shards, catalog, usage: DiskStats::default(), peak: Rc::new(Cell::new(0)) };
        Ok(Self { root, writer, writer_id, files })
    }

    /// Reuses immutable objects only after hashing them from disk. Does not
    /// rematerialize inputs in retained shards or publish an active pointer.
    /// On failure prior objects stay unchanged, while sealed unreachable new
    /// objects may remain. Explicit caller handoff is separate from this API.
    pub fn prepare<S, F>(
        &mut self, namespace: &str, groups: &[PackGroup<'_>],
        prior: Option<&PackDescriptor>, open_asset: F,
    ) -> io::Result<LocalSnapshot>
    where S: Read, F: FnMut(GroupId, AssetId) -> io::Result<S>
    {
        self.root.check()?;
        if identify(&self.writer, false)? != self.writer_id {
            return Err(invalid("pack writer identity changed"));
        }
        self.files.usage = DiskStats::default();
        self.files.peak.set(0);
        let packed = prepare_pack(namespace, groups, prior, &mut self.files, open_asset)?;
        let descriptor = packed.descriptor;
        for page in descriptor.pages() { self.files.metadata(page.bytes(), page.digest(), "page")?; }
        self.files.metadata(descriptor.root().bytes(), descriptor.root().digest(), "root")?;
        // Digest-pinned caller handoff: the root links exact page digests;
        // this immutable record pins that root and the entire ordinal map.
        let mut manifest = b"WANG.resource.local\0\x01".to_vec();
        manifest.push(namespace.len() as u8);
        manifest.extend_from_slice(namespace.as_bytes());
        manifest.extend_from_slice(&descriptor.digest());
        manifest.extend_from_slice(&descriptor.root().digest());
        manifest.extend_from_slice(&(descriptor.objects().len() as u16).to_le_bytes());
        for object in descriptor.objects() {
            manifest.extend_from_slice(&object.digest);
            manifest.extend_from_slice(&object.len.to_le_bytes());
        }
        let manifest_sha256 = Sha256::digest(&manifest).into();
        let name = self.files.metadata(&manifest, manifest_sha256, "pack")?;
        let mut disk = std::mem::take(&mut self.files.usage);
        disk.peak_owned_stage_bytes = self.files.peak.get();
        Ok(LocalSnapshot {
            descriptor, pack: packed.stats, disk, manifest_key: format!("catalog/{name}"), manifest_sha256,
        })
    }
}

mod partition_index;
pub use partition_index::{
    enroll_local_resource_partition_index, open_local_resource_partition_index,
    prepare_local_resource_partition_candidate, publish_local_resource_partition_revision,
    publish_local_resource_partition_revision_from_file,
    LocalPartitionIndex, LocalPartitionSelection, LocalPartitionSelectionVersion, ResourcePartitionEnrollment,
    LocalPartitionSelectionReceipt, MAX_RESOURCE_PARTITION_PLAN_BYTES,
    MAX_RESOURCE_SELECTION_RECEIPT_BYTES,
};

mod product;
pub use product::{
    prepare_local_resource_pack, prepare_local_resource_pack_with_limits, prepare_local_resource_pack_with_max_shard_bytes,
    prepare_local_resource_partition_update, ResourcePackLimits, ResourcePackResult, ResourcePartitionUpdate,
    MAX_RESOURCE_PLAN_BYTES,
};

mod chunk_index;
pub use chunk_index::{install_local_resource_chunk_index, LocalChunkIndexBuildLimits, LocalChunkIndexInstall};

mod read;
pub use read::{
    open_local_resource_partition_revision_range, read_local_resource_partition_checkpoint_range,
    read_local_resource_partition_range,
    read_local_resource_range, read_local_resource_range_with_chunk_index,
    read_local_resource_partition_range_with_chunk_index, LocalChunkPartitionReadPin, LocalResourceReader,
    PartitionedLocalResourceReader,
    VerifiedResourceRange, MAX_LOCAL_RESOURCE_RANGE_BYTES,
};
pub use read::{LocalResourceReadKind, LocalResourceReadSession, LocalResourceSessionRange};

mod striped;
pub use striped::{
    prepare_local_striped_asset, prepare_local_striped_asset_from_plan, read_local_striped_asset_range,
    LocalStripedAssetInstall, LocalStripedAssetLimits, LocalStripedAssetReader,
};

mod receipt;
pub use receipt::LocalReuseReceipt;

#[cfg(test)]
mod tests;
