//! Explicit resource consumption for a cooperating private local store.
//! No writer lock, mutable pointer, installer, engine hooks or ambient lookup.
use super::{
    invalid, open_exact, partition_index::open_held_local_partition_index,
    product::canonical_root_argument, receipt::read_pinned_from, shard_name,
    verify_content, HeldDir, ShardObject, CATALOG, SHARDS,
};
use crate::project_shards::{
    catalog::{AssetId, CatalogRoot, MAX_CATALOG_PAGE_BYTES, MAX_CATALOG_ROOT_BYTES},
    pack::{CatalogArtifact, PackDescriptor, ResourcePartition, ResourcePartitionIndex},
    ShardSource,
};
use std::{io::{self, Read, Seek, SeekFrom}, marker::PhantomData, path::{Path, PathBuf}};

pub(super) mod chunks;
pub use chunks::{read_local_resource_range_with_chunk_index,
    read_local_resource_partition_range_with_chunk_index, LocalChunkPartitionReadPin};
mod session;
pub(super) mod stream;
pub use session::{LocalResourceReadKind, LocalResourceReadSession, LocalResourceSessionRange};

/// Largest single returned range. Verification I/O is separately budgeted.
pub const MAX_LOCAL_RESOURCE_RANGE_BYTES: usize = 1024 * 1024;

pub struct VerifiedResourceRange {
    pub bytes: Vec<u8>,
    /// Complete bytes hashed in the selected payload shard, not output bytes.
    pub verified_shard_bytes: u64,
}

/// String-facing command boundary: fixed lower-case identifiers and
/// canonical decimal u64 offsets/lengths/budgets, no platform truncation.
pub fn read_local_resource_range(
    store: &Path, namespace: &str, receipt_sha256: &str, asset: &str,
    offset: &str, length: &str, max_verify_bytes: &str,
) -> io::Result<VerifiedResourceRange> {
    let receipt = super::product::exact_hex(receipt_sha256)?;
    let (id, offset, length, budget) = parse_range_arguments(asset, offset, length, max_verify_bytes)?;
    LocalResourceReader::open(store, namespace, receipt)?.read_asset_range(id, offset, length, budget)
}

fn parse_range_arguments(
    asset: &str, offset: &str, length: &str, max_verify_bytes: &str,
) -> io::Result<(AssetId, u64, usize, u64)> {
    let id = super::product::exact_hex(asset)?;
    let offset = super::product::exact_len(offset)?;
    let length = super::product::exact_len(length)?;
    let budget = super::product::exact_len(max_verify_bytes)?;
    if length > MAX_LOCAL_RESOURCE_RANGE_BYTES as u64 || offset.checked_add(length).is_none() {
        return Err(invalid("invalid bounded resource output range"));
    }
    Ok((id, offset, length as usize, budget))
}

/// String-facing range read from a caller-pinned on-disk partition index.
/// Validate arguments before store access and keep the same store/catalog
/// custody while opening the exact selected child, never a sibling.
pub fn read_local_resource_partition_range(
    store: &Path, namespace: &str, index_sha256: &str, asset: &str,
    offset: &str, length: &str, max_verify_bytes: &str,
) -> io::Result<VerifiedResourceRange> {
    let pin = super::product::exact_hex(index_sha256)?;
    let (id, offset, length, budget) = parse_range_arguments(asset, offset, length, max_verify_bytes)?;
    let (root, catalog, admitted) = open_held_local_partition_index(store, namespace, pin)?;
    read_held_partition_range(root, catalog, admitted.index(), id, offset, length, budget)
}

/// Read from an exact immutable checkpoint previously persisted by a caller.
/// A new selection and fresh file handles are opened from the independent
/// receipt pin; there is no global current version, fallback, or store write.
pub fn read_local_resource_partition_checkpoint_range(
    store: &Path, namespace: &str, selection_sha256: &str, asset: &str,
    offset: &str, length: &str, max_verify_bytes: &str,
) -> io::Result<VerifiedResourceRange> {
    let pin = super::product::exact_hex(selection_sha256)?;
    let (asset, offset, length, budget) = parse_range_arguments(asset, offset, length, max_verify_bytes)?;
    let selection = super::LocalPartitionSelection::reopen_persisted_checkpoint(store, namespace, pin)?;
    selection.read_asset_range(asset, offset, length, budget)
}

/// Open the requested range only after a witnessed transition in one local
/// session. This does not persist a selection or modify the store. The returned
/// stream retains the verified shard even after the local selection is dropped.
pub fn open_local_resource_partition_revision_range(
    store: &Path, namespace: &str, parent: &str, next: &str, partition: &str,
    asset: &str, offset: &str, length: &str, max_verify_bytes: &str,
) -> io::Result<super::LocalResourceAssetStream> {
    let parent = super::product::exact_hex(parent)?;
    let next = super::product::exact_hex(next)?;
    let partition = super::product::exact_hex(partition)?;
    let (asset, offset, length, budget) = parse_range_arguments(asset, offset, length, max_verify_bytes)?;
    if length == 0 || parent == next {
        return Err(invalid("resource partition revision read requires a nonempty range and distinct pins"));
    }
    let mut selection = super::LocalPartitionSelection::open(store, namespace, parent)?;
    let expected = selection.version();
    let (_, stream) = selection.select_verified_revision_range(
        expected, partition, next, asset, offset, length as u64, budget,
    )?;
    Ok(stream)
}

pub(super) fn read_held_partition_range(
    root: HeldDir, catalog: HeldDir, index: &ResourcePartitionIndex,
    asset: AssetId, offset: u64, length: usize, max_verify_bytes: u64,
) -> io::Result<VerifiedResourceRange> {
    if length > MAX_LOCAL_RESOURCE_RANGE_BYTES || offset.checked_add(length as u64).is_none() {
        return Err(invalid("invalid bounded resource output range"));
    }
    open_held_partition_child(root, catalog, index, asset)?
        .read_asset_range(asset, offset, length, max_verify_bytes)
}

pub(super) fn open_held_partition_child(
    root: HeldDir, catalog: HeldDir, index: &ResourcePartitionIndex, asset: AssetId,
) -> io::Result<LocalResourceReader> {
    index.with_selected(asset, |row| {
        LocalResourceReader::open_under(root, catalog, index.namespace(), row.receipt_sha256, Some((index, row)))
    })
}

/// Explicit V2 receipt and exact persisted V1 catalog root.
pub struct LocalResourceReader {
    root: HeldDir,
    catalog: HeldDir,
    shards: HeldDir,
    descriptor: PackDescriptor,
    directory: CatalogRoot,
    objects: Vec<ShardObject>,
}

impl LocalResourceReader {
    pub fn open(
        store: &Path, namespace: &str, independent_receipt_sha256: [u8; 32],
    ) -> io::Result<Self> {
        Self::open_checked(store, namespace, independent_receipt_sha256, None)
    }

    fn open_checked(
        store: &Path, namespace: &str, independent_receipt_sha256: [u8; 32],
        selected: Option<(&ResourcePartitionIndex, &ResourcePartition)>,
    ) -> io::Result<Self> {
        let root = HeldDir::open(canonical_root_argument(store)?)?;
        let catalog = HeldDir::open(root.path.join(CATALOG))?;
        Self::open_under(root, catalog, namespace, independent_receipt_sha256, selected)
    }

    fn open_under(
        root: HeldDir, catalog: HeldDir, namespace: &str, independent_receipt_sha256: [u8; 32],
        selected: Option<(&ResourcePartitionIndex, &ResourcePartition)>,
    ) -> io::Result<Self> {
        let shards = HeldDir::open(root.path.join(SHARDS))?;
        if catalog.id == shards.id || catalog.id.volume != root.id.volume || shards.id.volume != root.id.volume {
            return Err(invalid("resource directories are not distinct same-volume objects"));
        }
        let descriptor = read_pinned_from(&catalog, namespace, independent_receipt_sha256)?;
        if let Some((index, row)) = selected {
            index.check_child(row, &descriptor)?;
        }
        let artifact = descriptor.root();
        let mut bytes = vec![0; artifact.bytes().len().min(MAX_CATALOG_ROOT_BYTES)];
        let len = read_catalog(&catalog, artifact, "root", &mut bytes)?;
        let directory = CatalogRoot::open(namespace, artifact.digest(), &bytes[..len])?;
        let objects = descriptor.objects().collect();
        Ok(Self { root, catalog, shards, descriptor, directory, objects })
    }

    /// One bounded range, with an explicit full-payload hash budget checked
    /// before opening the selected shard. No bytes leave this method until
    /// the selected shard's exact SHA-256 and EOF are proven.
    pub fn read_asset_range(
        &self, asset: AssetId, offset: u64, length: usize, max_verify_bytes: u64,
    ) -> io::Result<VerifiedResourceRange> {
        self.root.check()?;
        self.catalog.check()?;
        self.shards.check()?;
        read_selected(&self.directory, &self.objects, asset, offset, length, max_verify_bytes,
            |digest, scratch| self.fetch_page(digest, scratch),
            |object| open_exact(&self.shards.path.join(shard_name(object)), self.shards.id.volume, object)
                .map(|(file, _)| file))
    }

    fn fetch_page(&self, digest: &[u8; 32], scratch: &mut [u8]) -> io::Result<usize> {
        let page = self.descriptor.pages().iter().find(|page| page.digest() == *digest)
            .ok_or_else(|| invalid("selected resource page is not in the pinned receipt"))?;
        read_catalog(&self.catalog, page, "page", scratch)
    }
}

/// Read from an explicit caller-pinned partition table. Opening the table
/// reads no filesystem data. Every request opens only its selected child
/// through the ordinary cooperating Win64, no-writer-lock reader.
pub struct PartitionedLocalResourceReader {
    store: PathBuf,
    index: ResourcePartitionIndex,
}

impl PartitionedLocalResourceReader {
    pub fn open(
        store: &Path, namespace: &str, partition_sha256: [u8; 32], partition_bytes: &[u8],
    ) -> io::Result<Self> {
        let index = ResourcePartitionIndex::open(namespace, partition_sha256, partition_bytes)?;
        let store = canonical_root_argument(store)?;
        Ok(Self { store, index })
    }

    /// Verify child scope and exact bounds before any shard is opened.
    /// A missing/corrupt selected child never probes an unrelated one.
    pub fn read_asset_range(
        &self, asset: AssetId, offset: u64, length: usize, max_verify_bytes: u64,
    ) -> io::Result<VerifiedResourceRange> {
        if length > MAX_LOCAL_RESOURCE_RANGE_BYTES || offset.checked_add(length as u64).is_none() {
            return Err(invalid("invalid bounded resource output range"));
        }
        self.index.with_selected(asset, |row| {
            let child = LocalResourceReader::open_checked(
                &self.store, self.index.namespace(), row.receipt_sha256, Some((&self.index, row)),
            )?;
            child.read_asset_range(asset, offset, length, max_verify_bytes)
        })
    }
}

fn read_catalog(dir: &HeldDir, artifact: &CatalogArtifact, suffix: &str, scratch: &mut [u8]) -> io::Result<usize> {
    let len = artifact.bytes().len();
    let dst = scratch.get_mut(..len).ok_or_else(|| invalid("bounded resource metadata buffer is too small"))?;
    let name = format!("{}.{}", hex::encode(artifact.digest()), suffix);
    let expected = ShardObject { digest: artifact.digest(), len: len as u64 };
    let (mut file, _) = open_exact(&dir.path.join(name), dir.id.volume, expected)?;
    file.read_exact(dst)?;
    let mut sentinel = [0];
    loop {
        match file.read(&mut sentinel) {
            Ok(0) => break,
            Ok(_) => return Err(invalid("resource catalog exceeds its pinned length")),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    // The parsers independently verify SHA and binding; the comparison also
    // pins this persisted V1 artifact to the canonical receipt reconstruction.
    if &*dst != artifact.bytes() { return Err(invalid("resource catalog is not the pinned artifact")); }
    Ok(len)
}

fn read_selected<F, O, R>(
    directory: &CatalogRoot, objects: &[ShardObject], asset: AssetId, offset: u64, length: usize,
    max_verify_bytes: u64, fetch_page: F, open_shard: O,
) -> io::Result<VerifiedResourceRange>
where
    F: FnOnce(&[u8; 32], &mut [u8]) -> io::Result<usize>,
    O: FnMut(ShardObject) -> io::Result<R>,
    R: Read + Seek,
{
    if length > MAX_LOCAL_RESOURCE_RANGE_BYTES {
        return Err(invalid("requested resource output exceeds the byte limit"));
    }
    let mut source = VerifiedSource {
        objects, open_shard, max_verify_bytes, selected: false, verified_bytes: 0, marker: PhantomData,
    };
    let mut bytes = vec![0; length];
    let mut scratch = vec![0; MAX_CATALOG_PAGE_BYTES + 1];
    directory.read_asset_at(asset, offset, &mut bytes, &mut scratch, fetch_page, &mut source)?;
    Ok(VerifiedResourceRange { bytes, verified_shard_bytes: source.verified_bytes })
}

struct VerifiedSource<'a, O, R> {
    objects: &'a [ShardObject],
    open_shard: O,
    max_verify_bytes: u64,
    selected: bool,
    verified_bytes: u64,
    marker: PhantomData<fn() -> R>,
}

impl<O, R> ShardSource for VerifiedSource<'_, O, R>
where O: FnMut(ShardObject) -> io::Result<R>, R: Read + Seek
{
    fn read_exact_at(&mut self, ordinal: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
        // Current resource writer emits one physical shard per page. Refuse
        // another callback even if a future catalog changes this invariant.
        if self.selected { return Err(invalid("resource range must touch at most one shard")); }
        let object = *self.objects.get(ordinal).ok_or_else(|| invalid("resource ordinal is not pinned"))?;
        let end = offset.checked_add(dst.len() as u64).ok_or_else(|| invalid("resource shard offset overflow"))?;
        if end > object.len { return Err(invalid("resource range exceeds pinned shard length")); }
        if object.len > self.max_verify_bytes { return Err(invalid("selected resource shard exceeds verification budget")); }
        self.selected = true;
        let mut held = (self.open_shard)(object)?;
        // Verify and seek on the same held reader; no pathname reopen.
        verify_content(&mut held, object)?;
        held.seek(SeekFrom::Start(offset))?;
        held.read_exact(dst)?;
        self.verified_bytes = object.len;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
