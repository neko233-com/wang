//! Bounded, explicitly pinned directory of independent resource packs.
//! This is a handoff codec, not a filesystem object, installer or pointer.
use super::{open_reuse_receipt, AssetId, PackDescriptor};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io};

const MAGIC: &[u8] = b"WANG.resource.partitions\0\x01";
const ROW_BYTES: usize = 16 + 16 + 16 + 32 + 32;
pub const MAX_RESOURCE_PARTITIONS: usize = 256;
pub const MAX_PARTITION_INDEX_BYTES: usize =
    MAGIC.len() + 1 + u8::MAX as usize + 2 + MAX_RESOURCE_PARTITIONS * ROW_BYTES;

pub type ResourcePartitionId = [u8; 16];

/// The assigned interval is reserved, not inferred from the current assets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourcePartition {
    pub first: AssetId,
    pub last: AssetId,
    pub id: ResourcePartitionId,
    pub receipt_sha256: [u8; 32],
    pub root_sha256: [u8; 32],
}

#[derive(Debug)]
pub struct EncodedResourcePartitionIndex {
    bytes: Vec<u8>,
    sha256: [u8; 32],
}

impl EncodedResourcePartitionIndex {
    pub fn bytes(&self) -> &[u8] { &self.bytes }
    pub fn sha256(&self) -> [u8; 32] { self.sha256 }
}

#[derive(Debug)]
pub struct ResourcePartitionIndex {
    namespace: String,
    rows: Vec<ResourcePartition>,
}

fn invalid(message: &'static str) -> io::Error { io::Error::new(io::ErrorKind::InvalidData, message) }

fn check_namespace(namespace: &str) -> io::Result<()> {
    if !crate::hot_schema::valid_id(namespace) || namespace.len() > u8::MAX as usize {
        return Err(invalid("invalid resource partition namespace"));
    }
    Ok(())
}

fn check_rows(rows: &[ResourcePartition]) -> io::Result<()> {
    if rows.is_empty() || rows.len() > MAX_RESOURCE_PARTITIONS {
        return Err(invalid("invalid resource partition count"));
    }
    let mut ids = BTreeSet::new();
    let mut previous = None;
    for row in rows {
        if row.first > row.last || previous.is_some_and(|last| last >= row.first) {
            return Err(invalid("unordered or overlapping resource partition intervals"));
        }
        if !ids.insert(row.id) {
            return Err(invalid("duplicate resource partition ID"));
        }
        previous = Some(row.last);
    }
    Ok(())
}

/// Encode stable intervals exactly as authored. Never sort or rebalance them.
pub fn encode_resource_partition_index(
    namespace: &str, rows: &[ResourcePartition],
) -> io::Result<EncodedResourcePartitionIndex> {
    check_namespace(namespace)?;
    check_rows(rows)?;
    let mut bytes = Vec::with_capacity(MAGIC.len() + 1 + namespace.len() + 2 + rows.len() * ROW_BYTES);
    bytes.extend_from_slice(MAGIC);
    bytes.push(namespace.len() as u8);
    bytes.extend_from_slice(namespace.as_bytes());
    bytes.extend_from_slice(&(rows.len() as u16).to_le_bytes());
    for row in rows {
        bytes.extend_from_slice(&row.first);
        bytes.extend_from_slice(&row.last);
        bytes.extend_from_slice(&row.id);
        bytes.extend_from_slice(&row.receipt_sha256);
        bytes.extend_from_slice(&row.root_sha256);
    }
    let sha256 = Sha256::digest(&bytes).into();
    Ok(EncodedResourcePartitionIndex { bytes, sha256 })
}

impl ResourcePartitionIndex {
    /// Admit only the exact independently retained index pin, never one
    /// computed from the same untrusted bytes as a substitute for authority.
    pub fn open(namespace: &str, expected_sha256: [u8; 32], bytes: &[u8]) -> io::Result<Self> {
        check_namespace(namespace)?;
        if bytes.len() > MAX_PARTITION_INDEX_BYTES {
            return Err(invalid("resource partition index above byte limit"));
        }
        if <[u8; 32]>::from(Sha256::digest(bytes)) != expected_sha256 {
            return Err(invalid("resource partition index digest mismatch"));
        }
        let mut wire = bytes.strip_prefix(MAGIC)
            .ok_or_else(|| invalid("unknown resource partition index format"))?;
        let len = usize::from(take::<1>(&mut wire)?[0]);
        let (name, rest) = wire.split_at_checked(len).ok_or_else(|| invalid("truncated resource partition namespace"))?;
        if name != namespace.as_bytes() {
            return Err(invalid("resource partition index namespace mismatch"));
        }
        wire = rest;
        let count = usize::from(u16::from_le_bytes(take(&mut wire)?));
        // Cap and verify exact width/EOF before allocation.
        if count == 0 || count > MAX_RESOURCE_PARTITIONS || wire.len() != count * ROW_BYTES {
            return Err(invalid("invalid resource partition count or exact size"));
        }
        let mut rows = Vec::with_capacity(count);
        for _ in 0..count {
            rows.push(ResourcePartition {
                first: take(&mut wire)?,
                last: take(&mut wire)?,
                id: take(&mut wire)?,
                receipt_sha256: take(&mut wire)?,
                root_sha256: take(&mut wire)?,
            });
        }
        check_rows(&rows)?;
        Ok(Self { namespace: namespace.to_owned(), rows })
    }

    pub fn namespace(&self) -> &str { &self.namespace }
    pub fn rows(&self) -> &[ResourcePartition] { &self.rows }

    /// A gap does not probe a child or fall back to a neighboring interval.
    pub fn route(&self, asset: AssetId) -> Option<&ResourcePartition> {
        let index = self.rows.partition_point(|row| row.last < asset);
        self.rows.get(index).filter(|row| row.first <= asset)
    }

    pub(super) fn with_selected<T>(
        &self, asset: AssetId, load: impl FnOnce(&ResourcePartition) -> io::Result<T>,
    ) -> io::Result<T> {
        let row = self.route(asset).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no resource partition owns this asset ID"))?;
        load(row)
    }

    /// Admit V2 metadata for this selected child only. This does not open a
    /// catalog/shard file or verify payload. A failed child never selects another.
    pub fn open_child_receipt(&self, asset: AssetId, receipt_bytes: &[u8]) -> io::Result<PackDescriptor> {
        self.with_selected(asset, |row| {
            let child = open_reuse_receipt(&self.namespace, row.receipt_sha256, receipt_bytes)?;
            self.check_child(row, &child)?;
            Ok(child)
        })
    }

    // Private callers must have opened V2 with the selected row's exact pin.
    pub(super) fn check_child(&self, row: &ResourcePartition, child: &PackDescriptor) -> io::Result<()> {
        if child.namespace() != self.namespace() || child.root().digest() != row.root_sha256 {
            return Err(invalid("resource partition child namespace or root pin mismatch"));
        }
        let first = child.groups.first().and_then(|group| group.assets.first());
        let last = child.groups.last().and_then(|group| group.assets.last());
        // Child V2 admission already checked the full group's stable order.
        if !matches!((first, last), (Some(first), Some(last)) if row.first <= first.id && last.id <= row.last) {
            return Err(invalid("resource partition child escapes its assigned interval or is empty"));
        }
        Ok(())
    }
}

fn take<const N: usize>(wire: &mut &[u8]) -> io::Result<[u8; N]> {
    let (bytes, rest) = wire.split_at_checked(N).ok_or_else(|| invalid("truncated resource partition index"))?;
    *wire = rest;
    Ok(bytes.try_into().expect("checked fixed field width"))
}

#[cfg(test)]
mod tests;
