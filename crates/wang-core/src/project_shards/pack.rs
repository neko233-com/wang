//! Incremental resource packing for explicitly partitioned, local project data.
//!
//! The passed fingerprints must describe an independently trusted immutable
//! input snapshot, not timestamps or sizes guessed by the packer. This writes
//! no code archive and never installs a manifest; the caller publishes the
//! complete returned descriptor only after every shard is confirmed.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub mod local;

pub mod chunks;

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod striped;

mod change;
pub use change::{ResourceAssetChange, ResourceAssetChanges, ResourceAssetState};

mod partition;
pub use partition::{
    encode_resource_partition_index, EncodedResourcePartitionIndex, ResourcePartition,
    ResourcePartitionId, ResourcePartitionIndex, MAX_PARTITION_INDEX_BYTES, MAX_RESOURCE_PARTITIONS,
};

mod receipt;
pub use receipt::{encode_reuse_receipt, open_reuse_receipt, ReuseReceipt, MAX_PACK_RECEIPT_BYTES};

use super::catalog::{encode_pack_catalog, AssetId};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::{self, Read, Write}};

pub const PACK_BUFFER_BYTES: usize = 64 * 1024;
pub const MAX_PACK_GROUPS: usize = 256;
pub const MAX_PACK_GROUP_ASSETS: usize = 1024;
// SHA-256 encodes its message length as a 64-bit bit count.
const MAX_SHA256_MESSAGE_BYTES: u64 = u64::MAX / 8;

pub type GroupId = [u8; 16];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetFingerprint {
    pub id: AssetId,
    pub len: u64,
    pub digest: [u8; 32],
}

/// Groups are supplied in increasing, nonoverlapping AssetId interval order;
/// asset IDs are strictly increasing within a group. Keep identities/grouping
/// stable across edits; the packer never repartitions a group into its peers.
pub struct PackGroup<'a> {
    pub id: GroupId,
    pub assets: &'a [AssetFingerprint],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShardObject {
    pub digest: [u8; 32],
    pub len: u64,
}

impl ShardObject {
    /// A portable relative key, never derived from a user-supplied path.
    pub fn key(&self) -> String {
        use std::fmt::Write as _;
        let mut key = String::from("shards/");
        for byte in self.digest {
            write!(&mut key, "{byte:02x}").expect("writing to String");
        }
        key.push_str(".bin");
        key
    }
}

/// Trusted immutable object custody. There is deliberately no method to
/// replace an object or to publish a descriptor/active pointer.
pub trait PackStore {
    /// One new private stage; dropping it before a seal cleans only this
    /// stage. Never alias a prior object. Write accounts for exact stage bytes.
    type Stage: Write;

    fn begin_shard(&mut self) -> io::Result<Self::Stage>;

    /// Consume the private stage, verifying the exact immutable object is
    /// installed under object.key(). May deduplicate an already identical
    /// object; must not replace a conflicting one or leave a live stage.
    fn seal_shard(&mut self, stage: Self::Stage, object: ShardObject) -> io::Result<()>;

    /// Reaffirm an exact, already retained digest+length under its immutable
    /// key, without fetching data through the asset materializer or staging a
    /// copy. A trusted adapter may know this from its custody. If it cannot
    /// independently confirm retention/identity, return an error, not a hit.
    fn confirm_retained(&mut self, object: ShardObject) -> io::Result<()>;
}

#[derive(Debug)]
struct GroupRecord {
    id: GroupId,
    assets: Vec<AssetFingerprint>,
    object: ShardObject,
}

#[derive(Debug)]
pub struct CatalogArtifact {
    digest: [u8; 32],
    bytes: Vec<u8>,
}

impl CatalogArtifact {
    fn new(bytes: Vec<u8>) -> Self {
        Self { digest: Sha256::digest(&bytes).into(), bytes }
    }

    pub fn digest(&self) -> [u8; 32] { self.digest }
    pub fn bytes(&self) -> &[u8] { &self.bytes }
}

/// The root and ordinal-to-object map must travel together. V1 catalog
/// metadata alone does not assert payload integrity. The descriptor digest
/// commits to the namespace, root, every group/object, and all input
/// fingerprints; it does not by itself confer trust or publish an install.
#[derive(Debug)]
pub struct PackDescriptor {
    namespace: String,
    groups: Vec<GroupRecord>,
    root: CatalogArtifact,
    pages: Vec<CatalogArtifact>,
    digest: [u8; 32],
}

impl PackDescriptor {
    pub fn namespace(&self) -> &str { &self.namespace }
    pub fn root(&self) -> &CatalogArtifact { &self.root }
    pub fn pages(&self) -> &[CatalogArtifact] { &self.pages }
    pub fn digest(&self) -> [u8; 32] { self.digest }
    pub fn objects(&self) -> impl ExactSizeIterator<Item = ShardObject> + '_ {
        self.groups.iter().map(|group| group.object)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct PackStats {
    pub changed_shards: usize,
    pub reused_shards: usize,
    /// Logical payload bytes sent to the staging writer, even if seal dedups.
    pub changed_shard_bytes: u64,
    /// Largest single writer stage in logical bytes. This is not process
    /// scratch, real disk allocation, or any private adapter's extra scratch.
    pub peak_stage_bytes: u64,
}

#[derive(Debug)]
pub struct PreparedPack {
    pub descriptor: PackDescriptor,
    pub stats: PackStats,
}

/// Write changed shards and fully prepare an immutable snapshot descriptor.
/// A returned error leaves the previous descriptor unchanged; an already
/// sealed but unreachable new object may remain. There is no active pointer
/// write or garbage collection in this API. Reused groups never open inputs.
/// The implementation streams with one fixed transfer buffer, one stage at a
/// time, and explicitly bounded metadata.
pub fn prepare_pack<S, R, F>(
    namespace: &str,
    groups: &[PackGroup<'_>],
    prior: Option<&PackDescriptor>,
    store: &mut S,
    mut open_asset: F,
) -> io::Result<PreparedPack>
where
    S: PackStore,
    R: Read,
    F: FnMut(GroupId, AssetId) -> io::Result<R>,
{
    let lengths = validate_pack(namespace, groups, prior)?;
    let mut selected = Vec::with_capacity(groups.len());
    // All reuse custody checks finish before any changed materializer runs.
    for group in groups {
        let retained = prior.and_then(|prior| prior.groups.iter()
            .find(|old| old.id == group.id && old.assets.as_slice() == group.assets))
            .map(|old| old.object);
        if let Some(object) = retained { store.confirm_retained(object)?; }
        selected.push(retained);
    }

    let mut stats = PackStats::default();
    let mut records = Vec::with_capacity(groups.len());
    let mut scratch = [0u8; PACK_BUFFER_BYTES];
    for ((group, len), retained) in groups.iter().zip(lengths).zip(selected) {
        let object = if let Some(object) = retained {
            stats.reused_shards += 1;
            object
        } else {
            let mut stage = store.begin_shard()?;
            let mut shard_hash = Sha256::new();
            for asset in group.assets {
                let mut reader = open_asset(group.id, asset.id)?;
                transfer(&mut reader, &mut stage, &mut scratch, asset, &mut shard_hash)?;
            }
            stage.flush()?;
            let object = ShardObject { len, digest: shard_hash.finalize().into() };
            store.seal_shard(stage, object)?;
            stats.changed_shards += 1;
            // Validation already proved a u64 sum across ALL groups.
            stats.changed_shard_bytes += len;
            stats.peak_stage_bytes = stats.peak_stage_bytes.max(len);
            object
        };
        records.push(GroupRecord { id: group.id, assets: group.assets.to_vec(), object });
    }
    finish(namespace, records, stats)
}

fn validate_pack(namespace: &str, groups: &[PackGroup<'_>], prior: Option<&PackDescriptor>)
    -> io::Result<Vec<u64>>
{
    validate_pack_with_total(namespace, groups, prior).map(|(lengths, _)| lengths)
}

/// Return the same checked shard lengths and aggregate used for pack admission.
fn validate_pack_with_total(namespace: &str, groups: &[PackGroup<'_>], prior: Option<&PackDescriptor>)
    -> io::Result<(Vec<u64>, u64)>
{
    if !crate::hot_schema::valid_id(namespace) || namespace.len() > usize::from(u8::MAX)
        || prior.is_some_and(|old| old.namespace != namespace) || groups.len() > MAX_PACK_GROUPS
    {
        return Err(invalid("invalid pack namespace, prior scope, or group count"));
    }
    let mut ids = BTreeSet::new();
    let mut previous = None;
    let mut total = 0u64;
    let mut lengths = Vec::with_capacity(groups.len());
    for group in groups {
        if !ids.insert(group.id) || group.assets.is_empty() || group.assets.len() > MAX_PACK_GROUP_ASSETS {
            return Err(invalid("invalid pack group identity or asset count"));
        }
        let mut len = 0u64;
        for asset in group.assets {
            if previous.is_some_and(|id| id >= asset.id) {
                return Err(invalid("group asset intervals must be strictly ordered"));
            }
            previous = Some(asset.id);
            len = len.checked_add(asset.len).ok_or_else(|| invalid("shard length overflows u64"))?;
        }
        if len == 0 { return Err(invalid("empty payload shard")); }
        if len > MAX_SHA256_MESSAGE_BYTES {
            return Err(invalid("shard exceeds SHA-256 message length"));
        }
        total = total.checked_add(len).ok_or_else(|| invalid("pack length overflows u64"))?;
        lengths.push(len);
    }
    Ok((lengths, total))
}

fn transfer(
    reader: &mut impl Read, writer: &mut impl Write, scratch: &mut [u8],
    asset: &AssetFingerprint, shard_hash: &mut Sha256,
) -> io::Result<()> {
    let mut remaining = asset.len;
    let mut fingerprint = Sha256::new();
    while remaining != 0 {
        let count = remaining.min(scratch.len() as u64) as usize;
        let chunk = &mut scratch[..count];
        reader.read_exact(chunk)?;
        fingerprint.update(&*chunk);
        shard_hash.update(&*chunk);
        writer.write_all(chunk)?;
        remaining -= count as u64;
    }
    // Read one sentinel byte, retrying only Interrupted. Require exact EOF.
    loop {
        match reader.read(&mut scratch[..1]) {
            Ok(0) => break,
            Ok(_) => return Err(io::Error::new(io::ErrorKind::InvalidData, "asset exceeds its declared length")),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    let actual: [u8; 32] = fingerprint.finalize().into();
    if actual != asset.digest {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "asset fingerprint mismatch"));
    }
    Ok(())
}

fn finish(namespace: &str, groups: Vec<GroupRecord>, stats: PackStats) -> io::Result<PreparedPack> {
    let mut base = 0u64;
    let mut pages = Vec::with_capacity(groups.len());
    let mut directory = Vec::with_capacity(groups.len());
    let mut hash = Sha256::new();
    hash.update(b"WANG.resource.pack\0\x01");
    hash.update([namespace.len() as u8]);
    hash.update(namespace.as_bytes());
    hash.update((groups.len() as u16).to_le_bytes());
    for (ordinal, group) in groups.iter().enumerate() {
        let mut start = base;
        let page = encode_pack_catalog(namespace, base, ordinal as u32, group.object.len,
            group.assets.iter().map(|asset| {
                let row = (asset.id, start, asset.len);
                start += asset.len; // whole sum already checked
                row
            }))?;
        let page = CatalogArtifact::new(page);
        directory.push((group.assets[0].id, group.assets[group.assets.len() - 1].id, page.digest));
        pages.push(page);
        base = start;
        hash.update(group.id);
        hash.update(group.object.digest);
        hash.update(group.object.len.to_le_bytes());
        hash.update((group.assets.len() as u16).to_le_bytes());
        for asset in &group.assets {
            hash.update(asset.id);
            hash.update(asset.len.to_le_bytes());
            hash.update(asset.digest);
        }
    }
    let root = CatalogArtifact::new(super::catalog::encode_pack_root(namespace, &directory)?);
    hash.update(root.digest);
    let descriptor = PackDescriptor {
        namespace: namespace.to_owned(), groups, root, pages, digest: hash.finalize().into(),
    };
    Ok(PreparedPack { descriptor, stats })
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests;
