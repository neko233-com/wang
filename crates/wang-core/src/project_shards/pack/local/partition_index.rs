//! Explicit initial partition index enrollment and exact local reopen.
//! Nothing here infers an active snapshot or verifies child payload.
use super::{
    file_options, identify, invalid, HeldDir, LocalPackStore, CATALOG, FILE_SHARE_READ,
    product::{canonical_root_argument, contains_physical, exact_hex, open_source, source_key,
        verify_persisted_child_root},
};
use crate::project_shards::pack::{
    encode_resource_partition_index, EncodedResourcePartitionIndex, ResourcePartition,
    ResourcePartitionIndex, MAX_PARTITION_INDEX_BYTES, MAX_RESOURCE_PARTITIONS,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{io::{self, Read}, os::windows::fs::MetadataExt, path::Path};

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

fn read_pinned_from(catalog: &HeldDir, namespace: &str, sha256: [u8; 32]) -> io::Result<LocalPartitionIndex> {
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
    Ok(LocalPartitionIndex { bytes, index, sha256 })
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
    let root = HeldDir::open(canonical_root_argument(store)?)?;
    let catalog = HeldDir::open(root.path.join(CATALOG))?;
    if root.id == catalog.id || root.id.volume != catalog.id.volume {
        return Err(invalid("partition catalog must be a distinct same-volume directory"));
    }
    let index = read_pinned_from(&catalog, namespace, independent_index_sha256)?;
    Ok((root, catalog, index))
}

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

#[cfg(test)]
mod tests;
