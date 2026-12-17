//! Explicit partition index enrollment, revision publication and exact local reopen.
//! Nothing here infers an active snapshot or verifies child payload.
use super::{
    file_options, identify, invalid, HeldDir, Identity, LocalPackStore, CATALOG, FILE_SHARE_READ,
    product::{canonical_root_argument, contains_physical, exact_hex, open_source, source_key,
        verify_persisted_child_root, verify_persisted_child_root_in_catalog},
    read::{read_held_partition_range, VerifiedResourceRange},
    receipt,
};
use crate::project_shards::pack::{
    encode_resource_partition_index, AssetId, EncodedResourcePartitionIndex, ResourcePartition,
    ResourcePartitionId, ResourcePartitionIndex, MAX_PARTITION_INDEX_BYTES, MAX_RESOURCE_PARTITIONS,
};
use crate::project_shards::pack::chunks::{AuthenticatedRange, ChunkIndexPin, ChunkReadLimits};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{fs::File, io::{self, Read}, os::windows::fs::MetadataExt, path::Path};

const SUFFIX: &str = "parts";
const SPARSE_FILE: u32 = 0x200;
pub const MAX_RESOURCE_PARTITION_PLAN_BYTES: usize = 128 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnrollmentWire {
    version: u16,
    namespace: String,
    partitions: Vec<PartitionWire>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartitionWire {
    first: String,
    last: String,
    id: String,
    receipt_sha256: String,
    root_sha256: String,
}

fn admit_plan(bytes: &[u8], expected_plan: [u8; 32], namespace: &str)
    -> io::Result<(EncodedResourcePartitionIndex, ResourcePartitionIndex)>
{
    if bytes.len() > MAX_RESOURCE_PARTITION_PLAN_BYTES {
        return Err(invalid("partition enrollment plan above byte limit"));
    }
    if <[u8; 32]>::from(Sha256::digest(bytes)) != expected_plan {
        return Err(invalid("partition enrollment plan digest mismatch"));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| invalid("partition enrollment plan must be UTF-8"))?;
    // Admission has a hard byte ceiling before TOML decoding; validate the
    // count again before allocating the canonical typed rows.
    let wire: EnrollmentWire = toml::from_str(text)
        .map_err(|_| invalid("invalid partition enrollment TOML or unknown field"))?;
    if wire.version != 1 || wire.namespace != namespace {
        return Err(invalid("partition enrollment version or namespace mismatch"));
    }
    if wire.partitions.is_empty() || wire.partitions.len() > MAX_RESOURCE_PARTITIONS {
        return Err(invalid("invalid partition enrollment row count"));
    }
    let rows = wire.partitions.into_iter().map(|row| Ok(ResourcePartition {
        first: exact_hex(&row.first)?, last: exact_hex(&row.last)?, id: exact_hex(&row.id)?,
        receipt_sha256: exact_hex(&row.receipt_sha256)?, root_sha256: exact_hex(&row.root_sha256)?,
    })).collect::<io::Result<Vec<_>>>()?;
    let encoded = encode_resource_partition_index(namespace, &rows)?;
    let index = ResourcePartitionIndex::open(namespace, encoded.sha256(), encoded.bytes())?;
    Ok((encoded, index))
}

fn read_exact_bytes(mut reader: impl Read, size: u64, cap: usize) -> io::Result<Vec<u8>> {
    if size > cap as u64 {
        return Err(invalid("partition metadata above byte limit"));
    }
    let size = size as usize;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size).map_err(|_| io::Error::other("partition metadata allocation refused"))?;
    bytes.resize(size, 0);
    reader.read_exact(&mut bytes)?;
    let mut sentinel = [0];
    loop {
        match reader.read(&mut sentinel) {
            Ok(0) => return Ok(bytes),
            Ok(_) => return Err(invalid("partition metadata exceeds exact opened length")),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
}

pub struct LocalPartitionIndex {
    bytes: Vec<u8>,
    index: ResourcePartitionIndex,
    sha256: [u8; 32],
}

impl LocalPartitionIndex {
    pub fn bytes(&self) -> &[u8] { &self.bytes }
    pub fn index(&self) -> &ResourcePartitionIndex { &self.index }
    pub fn sha256(&self) -> [u8; 32] { self.sha256 }
}

fn hold_pinned_from(catalog: &HeldDir, namespace: &str, sha256: [u8; 32])
    -> io::Result<(File, Identity, LocalPartitionIndex)>
{
    catalog.check()?;
    let path = catalog.path.join(format!("{}.{}", hex::encode(sha256), SUFFIX));
    let file = file_options(FILE_SHARE_READ).read(true).open(&path)?;
    let id = identify(&file, false)?;
    let metadata = file.metadata()?;
    if id.volume != catalog.id.volume || metadata.file_attributes() & SPARSE_FILE != 0
        || path.canonicalize()? != path
    {
        return Err(invalid("partition index requires an exact plain file on the catalog volume"));
    }
    let bytes = read_exact_bytes(&file, metadata.len(), MAX_PARTITION_INDEX_BYTES)?;
    let index = ResourcePartitionIndex::open(namespace, sha256, &bytes)?;
    if identify(&file, false)? != id {
        return Err(invalid("partition index identity changed"));
    }
    Ok((file, id, LocalPartitionIndex { bytes, index, sha256 }))
}

fn read_pinned_from(catalog: &HeldDir, namespace: &str, sha256: [u8; 32]) -> io::Result<LocalPartitionIndex> {
    hold_pinned_from(catalog, namespace, sha256).map(|(_, _, index)| index)
}

/// Open only a caller-pinned index, with no writer, children, scan or lookup
/// of a current/previous pointer. The digest is not inferred from file bytes.
pub fn open_local_resource_partition_index(
    store: &Path, namespace: &str, independent_index_sha256: [u8; 32],
) -> io::Result<LocalPartitionIndex> {
    open_held_local_partition_index(store, namespace, independent_index_sha256)
        .map(|(_, _, index)| index)
}

pub(super) fn open_held_local_partition_index(
    store: &Path, namespace: &str, independent_index_sha256: [u8; 32],
) -> io::Result<(HeldDir, HeldDir, LocalPartitionIndex)> {
    let (root, catalog) = open_partition_catalog(store)?;
    let index = read_pinned_from(&catalog, namespace, independent_index_sha256)?;
    Ok((root, catalog, index))
}

fn open_partition_catalog(store: &Path) -> io::Result<(HeldDir, HeldDir)> {
    let root = HeldDir::open(canonical_root_argument(store)?)?;
    let catalog = HeldDir::open(root.path.join(CATALOG))?;
    if root.id == catalog.id || root.id.volume != catalog.id.volume {
        return Err(invalid("partition catalog must be a distinct same-volume directory"));
    }
    Ok((root, catalog))
}

/// Encode only an in-memory candidate from an already installed parent
/// and an already published selected V2 receipt. No writer lease, sibling,
/// payload, publication, activation or output path is involved.
pub fn prepare_local_resource_partition_candidate(
    store: &Path, namespace: &str, independent_parent_sha256: [u8; 32],
    selected_id: ResourcePartitionId, independent_child_receipt_sha256: [u8; 32],
) -> io::Result<EncodedResourcePartitionIndex> {
    if !crate::hot_schema::valid_id(namespace) || namespace.len() > u8::MAX as usize {
        return Err(invalid("invalid resource partition namespace"));
    }
    let (root, catalog) = open_partition_catalog(store)?;
    let (parent_file, parent_id, parent) =
        hold_pinned_from(&catalog, namespace, independent_parent_sha256)?;
    let (slot, row) = parent.index().rows().iter().enumerate()
        .find(|(_, row)| row.id == selected_id)
        .ok_or_else(|| invalid("selected resource partition is absent"))?;
    let prior = receipt::read_pinned_from(&catalog, namespace, row.receipt_sha256)?;
    parent.index().check_child(row, &prior)?;
    verify_persisted_child_root_in_catalog(&catalog, &prior)?;
    let replacement = if independent_child_receipt_sha256 == row.receipt_sha256 {
        *row
    } else {
        let child = receipt::read_pinned_from(&catalog, namespace, independent_child_receipt_sha256)?;
        let replacement = ResourcePartition {
            receipt_sha256: independent_child_receipt_sha256,
            root_sha256: child.root().digest(),
            ..*row
        };
        parent.index().check_child(&replacement, &child)?;
        verify_persisted_child_root_in_catalog(&catalog, &child)?;
        replacement
    };
    let mut rows = parent.index().rows().to_vec();
    rows[slot] = replacement;
    let encoded = encode_resource_partition_index(namespace, &rows)?;
    root.check()?;
    catalog.check()?;
    if identify(&parent_file, false)? != parent_id {
        return Err(invalid("partition candidate parent identity changed"));
    }
    Ok(encoded)
}

/// Receipt for an immutable top-index publication, not active selection.
pub struct ResourcePartitionEnrollment {
    pub index: LocalPartitionIndex,
    /// Exact immutable relative key, never a caller-supplied output path.
    pub key: String,
    /// Catalog bytes newly installed, zero for exact same-file reuse.
    pub newly_published_index_bytes: u64,
}

/// Enroll the exact bounded direct plan pinned by the caller. Deliberate
/// initial enrollment checks all and only declared child receipt/root pairs,
/// not their payloads. Publish one content-addressed top index add-only.
pub fn enroll_local_resource_partition_index(
    source: &Path, store: &Path, plan_leaf: &str, independent_plan_sha256: [u8; 32], namespace: &str,
) -> io::Result<ResourcePartitionEnrollment> {
    source_key(plan_leaf, true)?;
    let source = HeldDir::open(canonical_root_argument(source)?)?;
    let (plan, size) = open_source(&source, plan_leaf)?;
    let bytes = read_exact_bytes(plan, size, MAX_RESOURCE_PARTITION_PLAN_BYTES)?;
    let (encoded, index) = admit_plan(&bytes, independent_plan_sha256, namespace)?;

    let store_root = HeldDir::open(canonical_root_argument(store)?)?;
    if contains_physical(&source, &store_root)? || contains_physical(&store_root, &source)? {
        return Err(invalid("resource source and store roots must be disjoint"));
    }
    let mut store = LocalPackStore::open(&store_root.path)?;
    for row in index.rows() {
        let child = store.read_reuse_receipt(namespace, row.receipt_sha256)?;
        index.check_child(row, &child)?;
        verify_persisted_child_root(&store, &child)?;
    }
    store.check_receipt_custody()?;
    let sha256 = encoded.sha256();
    let name = store.files.metadata(encoded.bytes(), sha256, SUFFIX)?;
    let reopened = read_pinned_from(&store.files.catalog, namespace, sha256)?;
    if reopened.bytes() != encoded.bytes() {
        return Err(invalid("published partition index readback differs"));
    }
    store.check_receipt_custody()?;
    Ok(ResourcePartitionEnrollment { index: reopened, key: format!("catalog/{name}"),
        newly_published_index_bytes: store.files.usage.newly_published_metadata_bytes })
}

/// Append an explicitly pinned candidate for one partition of an installed
/// parent. The caller chooses both digests; neither is an active pointer.
/// Only the selected child's prior/new metadata is opened, never payloads
/// or a sibling. The parent's read-share-only handle stays live across the
/// add-only publication. Failure cannot overwrite the parent or candidate;
/// a just-published leaf can remain unreachable if final readback fails.
pub fn publish_local_resource_partition_revision(
    store: &Path, namespace: &str, independent_parent_sha256: [u8; 32],
    selected_id: ResourcePartitionId, independent_candidate_sha256: [u8; 32],
    candidate_bytes: &[u8],
) -> io::Result<ResourcePartitionEnrollment> {
    let candidate = ResourcePartitionIndex::open(namespace, independent_candidate_sha256, candidate_bytes)?;
    let mut store = LocalPackStore::open(&canonical_root_argument(store)?)?;
    let (parent_file, parent_id, parent) =
        hold_pinned_from(&store.files.catalog, namespace, independent_parent_sha256)?;

    let (before, after) = selected_revision_rows(parent.index(), &candidate, selected_id)?;
    let previous_child = store.read_reuse_receipt(namespace, before.receipt_sha256)?;
    parent.index().check_child(before, &previous_child)?;
    verify_persisted_child_root(&store, &previous_child)?;
    if before != after {
        let updated_child = store.read_reuse_receipt(namespace, after.receipt_sha256)?;
        candidate.check_child(after, &updated_child)?;
        verify_persisted_child_root(&store, &updated_child)?;
    }

    store.check_receipt_custody()?;
    let name = store.files.metadata(candidate_bytes, independent_candidate_sha256, SUFFIX)?;
    let reopened = read_pinned_from(&store.files.catalog, namespace, independent_candidate_sha256)?;
    if reopened.bytes() != candidate_bytes {
        return Err(invalid("published partition revision readback differs"));
    }
    store.check_receipt_custody()?;
    if identify(&parent_file, false)? != parent_id {
        return Err(invalid("partition revision parent identity changed"));
    }
    Ok(ResourcePartitionEnrollment { index: reopened, key: format!("catalog/{name}"),
        newly_published_index_bytes: store.files.usage.newly_published_metadata_bytes })
}

fn selected_revision_rows<'a>(
    parent: &'a ResourcePartitionIndex, candidate: &'a ResourcePartitionIndex,
    selected_id: ResourcePartitionId,
) -> io::Result<(&'a ResourcePartition, &'a ResourcePartition)> {
    if parent.rows().len() != candidate.rows().len() {
        return Err(invalid("resource partition revision changed the row count"));
    }
    let mut selected = None;
    for (before, after) in parent.rows().iter().zip(candidate.rows()) {
        if before.id == selected_id {
            if (before.id, before.first, before.last) != (after.id, after.first, after.last) {
                return Err(invalid("resource partition revision changed the selected interval or ID"));
            }
            selected = Some((before, after));
        } else if before != after {
            return Err(invalid("resource partition revision changed an unselected row"));
        }
    }
    selected.ok_or_else(|| invalid("selected resource partition is absent"))
}

/// File-facing adapter for the same add-only publisher. Admit only one
/// direct ordinary leaf under a separate held source root. Keep its original
/// read-share-only handle and both roots live through publication.
pub fn publish_local_resource_partition_revision_from_file(
    source: &Path, store: &Path, candidate_leaf: &str, namespace: &str,
    independent_parent_sha256: [u8; 32], selected_id: ResourcePartitionId,
    independent_candidate_sha256: [u8; 32],
) -> io::Result<ResourcePartitionEnrollment> {
    source_key(candidate_leaf, true)?;
    if !crate::hot_schema::valid_id(namespace) || namespace.len() > u8::MAX as usize {
        return Err(invalid("invalid resource partition namespace"));
    }
    let source = canonical_root_argument(source)?;
    let store = canonical_root_argument(store)?;
    let source = HeldDir::open(source)?;
    let store = HeldDir::open(store)?;
    if contains_physical(&source, &store)? || contains_physical(&store, &source)? {
        return Err(invalid("resource source and store roots must be disjoint"));
    }
    let (mut candidate, size) = open_source(&source, candidate_leaf)?;
    let bytes = read_exact_bytes(&mut candidate, size, MAX_PARTITION_INDEX_BYTES)?;
    let published = publish_local_resource_partition_revision(
        &store.path, namespace, independent_parent_sha256, selected_id,
        independent_candidate_sha256, &bytes,
    )?;
    drop(candidate);
    Ok(published)
}

/// Compare-and-select token for this one process-local selection. Generation
/// is not a release sequence or persistent downgrade protection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalPartitionSelectionVersion {
    pub generation: u64,
    pub index_sha256: [u8; 32],
}

struct SelectedIndex {
    generation: u64,
    file: File,
    id: Identity,
    index: LocalPartitionIndex,
}

/// An opt-in in-process reader selection for one held store. This only
/// changes which installed index this value reads. It neither activates a
/// store-wide current version nor modifies disk, payload caches or other
/// readers. Metadata-only selection does not check payload availability.
/// Verified selection additionally authenticates one caller-selected shard
/// witness, not the whole candidate snapshot.
pub struct LocalPartitionSelection {
    root: HeldDir,
    catalog: HeldDir,
    active: SelectedIndex,
}

impl LocalPartitionSelection {
    /// Open a caller-selected installed pin at local generation zero.
    /// Opening reads only the index, not child metadata or payloads.
    pub fn open(store: &Path, namespace: &str, independent_index_sha256: [u8; 32]) -> io::Result<Self> {
        if !crate::hot_schema::valid_id(namespace) || namespace.len() > u8::MAX as usize {
            return Err(invalid("invalid resource partition namespace"));
        }
        let (root, catalog) = open_partition_catalog(store)?;
        let (file, id, index) = hold_pinned_from(&catalog, namespace, independent_index_sha256)?;
        Ok(Self { root, catalog, active: SelectedIndex { generation: 0, file, id, index } })
    }

    pub fn version(&self) -> LocalPartitionSelectionVersion {
        LocalPartitionSelectionVersion {
            generation: self.active.generation, index_sha256: self.active.index.sha256(),
        }
    }

    fn check_custody(&self) -> io::Result<()> {
        self.root.check()?;
        self.catalog.check()?;
        if identify(&self.active.file, false)? != self.active.id {
            return Err(invalid("selected resource partition index identity changed"));
        }
        Ok(())
    }

    /// At the expected generation and digest, admit one explicitly authorized,
    /// distinct installed pin, with only the selected partition's receipt and
    /// root allowed to change. All errors leave this reader's old selection.
    /// The caller authorizes the digest; a local generation is not proof that
    /// its contents are a newer release or usable after a restart.
    pub fn select_revision(
        &mut self, expected: LocalPartitionSelectionVersion,
        selected_id: ResourcePartitionId, independent_next_sha256: [u8; 32],
    ) -> io::Result<LocalPartitionSelectionVersion> {
        let next = self.stage_revision(expected, selected_id, independent_next_sha256)?;
        self.activate(next)
    }

    /// Verify one nonempty asset witness in the selected partition before
    /// changing this reader. The asset's first byte and its entire containing
    /// shard are authenticated within the caller's shard budget. This does not
    /// verify sibling partitions, other shards, or future disk availability.
    /// On success, the caller also gets the original held witness stream.
    pub fn select_verified_revision(
        &mut self, expected: LocalPartitionSelectionVersion,
        selected_id: ResourcePartitionId, independent_next_sha256: [u8; 32],
        witness_asset: AssetId, max_verify_bytes: u64,
    ) -> io::Result<(LocalPartitionSelectionVersion, super::LocalResourceAssetStream)> {
        self.select_verified_revision_range(expected, selected_id, independent_next_sha256,
            witness_asset, 0, 1, max_verify_bytes)
    }

    /// Select and return a held nonempty range instead of just the first byte.
    /// The exact containing shard is verified before any selection mutation.
    /// Never reopens a path or takes a metadata-only fallback on failure.
    pub(super) fn select_verified_revision_range(
        &mut self, expected: LocalPartitionSelectionVersion,
        selected_id: ResourcePartitionId, independent_next_sha256: [u8; 32],
        witness_asset: AssetId, offset: u64, length: u64, max_verify_bytes: u64,
    ) -> io::Result<(LocalPartitionSelectionVersion, super::LocalResourceAssetStream)> {
        if length == 0 || offset.checked_add(length).is_none() {
            return Err(invalid("resource selection witness requires a nonempty representable range"));
        }
        let next = self.stage_revision(expected, selected_id, independent_next_sha256)?;
        let row = next.index.index().rows().iter().find(|row| row.id == selected_id)
            .ok_or_else(|| invalid("selected resource partition is absent"))?;
        if witness_asset < row.first || witness_asset > row.last {
            return Err(invalid("resource selection witness is outside the selected partition"));
        }
        let witness = super::read::stream::open_held_partition_stream(
            self.root.try_clone()?, self.catalog.try_clone()?, next.index.index(),
            witness_asset, offset, length, max_verify_bytes,
        )?;
        Ok((self.activate(next)?, witness))
    }

    fn stage_revision(
        &self, expected: LocalPartitionSelectionVersion,
        selected_id: ResourcePartitionId, independent_next_sha256: [u8; 32],
    ) -> io::Result<SelectedIndex> {
        if self.version() != expected {
            return Err(invalid("stale local partition selection generation or pin"));
        }
        if expected.index_sha256 == independent_next_sha256 {
            return Err(invalid("local partition selection requires a distinct next pin"));
        }
        let generation = expected.generation.checked_add(1)
            .ok_or_else(|| invalid("local partition selection generation exhausted"))?;
        self.check_custody()?;
        let parent = self.active.index.index();
        let namespace = parent.namespace();
        let (file, id, index) = hold_pinned_from(&self.catalog, namespace, independent_next_sha256)?;
        let (before, after) = selected_revision_rows(parent, index.index(), selected_id)?;
        let previous_child = receipt::read_pinned_from(&self.catalog, namespace, before.receipt_sha256)?;
        parent.check_child(before, &previous_child)?;
        verify_persisted_child_root_in_catalog(&self.catalog, &previous_child)?;
        let selected_child = receipt::read_pinned_from(&self.catalog, namespace, after.receipt_sha256)?;
        index.index().check_child(after, &selected_child)?;
        verify_persisted_child_root_in_catalog(&self.catalog, &selected_child)?;

        self.check_custody()?;
        Ok(SelectedIndex { generation, file, id, index })
    }

    fn activate(&mut self, next: SelectedIndex) -> io::Result<LocalPartitionSelectionVersion> {
        self.check_custody()?;
        if identify(&next.file, false)? != next.id {
            return Err(invalid("next resource partition index identity changed"));
        }
        self.active = next;
        Ok(self.version())
    }

    /// Open a sequential range against exactly this in-process selection.
    /// A stale version or overflowing range is refused before any metadata
    /// open. Once returned, the stream owns its verified shard handle: a
    /// later selection changes new opens, not any stream already handed out.
    pub fn open_asset_stream(
        &self, expected: LocalPartitionSelectionVersion, asset: AssetId, offset: u64,
        length: u64, max_verify_bytes: u64,
    ) -> io::Result<super::LocalResourceAssetStream> {
        if self.version() != expected {
            return Err(invalid("stale local partition selection generation or pin"));
        }
        if offset.checked_add(length).is_none() {
            return Err(invalid("resource stream range end overflows u64"));
        }
        self.check_custody()?;
        let stream = super::read::stream::open_held_partition_stream(
            self.root.try_clone()?, self.catalog.try_clone()?, self.active.index.index(),
            asset, offset, length, max_verify_bytes,
        )?;
        self.check_custody()?;
        Ok(stream)
    }


    /// Read one nonempty resource range from this generation's selected child
    /// using the caller's independent ordinary chunk pin. The held index and
    /// child's V2 authorize the asset and shard, not the sidecar. No fallback
    /// and no generation movement occur on success or refusal.
    pub fn read_asset_range_with_chunk_index(
        &self, expected: LocalPartitionSelectionVersion, asset: AssetId, offset: u64,
        length: u64, independent_pin: ChunkIndexPin, limits: ChunkReadLimits,
    ) -> io::Result<AuthenticatedRange> {
        if self.version() != expected {
            return Err(invalid("stale local partition selection generation or pin"));
        }
        super::read::chunks::validate_chunk_range(offset, length)?;
        self.check_custody()?;
        let child = super::read::open_held_partition_child(
            self.root.try_clone()?, self.catalog.try_clone()?, self.active.index.index(), asset,
        )?;
        let verified = child.read_asset_range_with_chunk_index(asset, offset, length, independent_pin, limits)?;
        self.check_custody()?;
        Ok(verified)
    }

    /// Read using this selection only. The ordinary bounded read still
    /// verifies the requested child/page/shard and has no other fallback.
    pub fn read_asset_range(
        &self, asset: AssetId, offset: u64, length: usize, max_verify_bytes: u64,
    ) -> io::Result<VerifiedResourceRange> {
        self.check_custody()?;
        read_held_partition_range(self.root.try_clone()?, self.catalog.try_clone()?,
            self.active.index.index(), asset, offset, length, max_verify_bytes)
    }
}

mod selection_receipt;
pub use selection_receipt::{LocalPartitionSelectionReceipt, MAX_RESOURCE_SELECTION_RECEIPT_BYTES};

#[cfg(test)]
mod tests;
