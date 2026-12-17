//! Explicit ordinary local reads against a separately retained proof pin.

use super::{invalid, open_exact, read_catalog, shard_name, AssetId, LocalResourceReader,
    MAX_CATALOG_PAGE_BYTES, MAX_CATALOG_ROOT_BYTES, MAX_LOCAL_RESOURCE_RANGE_BYTES};
use super::super::{file_options, identify, FILE_SHARE_READ};
use crate::project_shards::pack::chunks::{persisted::{chunk_index_leaf, PersistedChunkIndex},
    AuthenticatedRange, ChunkIndexPin, ChunkReadLimits};
use std::io;

impl LocalResourceReader {
    /// An explicitly opted-in nonempty range under this reader's pinned V2
    /// receipt. The independent proof pin must identify the exact shard
    /// resolved by catalog metadata. This opens one selected sidecar and no
    /// more than one selected payload, without a writer lease or fallback.
    pub fn read_asset_range_with_chunk_index(
        &self, asset: AssetId, offset: u64, length: u64,
        independent_pin: ChunkIndexPin, limits: ChunkReadLimits,
    ) -> io::Result<AuthenticatedRange> {
        validate_chunk_range(offset, length)?;
        self.root.check()?;
        self.catalog.check()?;
        self.shards.check()?;
        let root = self.descriptor.root();
        let mut scratch = vec![0; root.bytes().len().min(MAX_CATALOG_ROOT_BYTES)];
        read_catalog(&self.catalog, root, "root", &mut scratch)?;
        scratch.resize(MAX_CATALOG_PAGE_BYTES + 1, 0);
        let (ordinal, relative) = self.directory.single_shard_asset_range(asset, offset, length, &mut scratch,
            |digest, page| self.fetch_page(digest, page))?
            .ok_or_else(|| invalid("chunk-index range has no selected shard"))?;
        let object = self.objects.get(ordinal)
            .ok_or_else(|| invalid("chunk-index range has no pinned shard ordinal"))?;
        if *object != independent_pin.shard {
            return Err(invalid("independent chunk-index pin does not match the selected shard"));
        }
        let path = self.catalog.path.join(chunk_index_leaf(independent_pin));
        let file = file_options(FILE_SHARE_READ).read(true).open(path)?;
        if identify(&file, false)?.volume != self.catalog.id.volume {
            return Err(invalid("chunk index is not on the held catalog volume"));
        }
        let mut index = PersistedChunkIndex::open(file, independent_pin)?;
        let range = index.read_range(relative, length, limits, |object| {
            open_exact(&self.shards.path.join(shard_name(object)), self.shards.id.volume, object)
                .map(|(file, _)| file)
        })?;
        self.root.check()?;
        self.catalog.check()?;
        self.shards.check()?;
        Ok(range)
    }
}

/// A caller must choose one independently retained parent pin. A checkpoint
/// reopens its exact installed index with fresh handles; it is not a current
/// selection, a revision witness, or authority for the separate chunk pin.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalChunkPartitionReadPin<'a> {
    Index(&'a str),
    Checkpoint(&'a str),
}

struct CheckedChunkRange {
    asset: AssetId,
    offset: u64,
    length: u64,
    pin: ChunkIndexPin,
    limits: ChunkReadLimits,
}

fn parse_chunk_range(
    namespace: &str, asset: &str, offset: &str, length: &str,
    max_verify_bytes: &str, chunk_pin: &str, max_proof_bytes: &str,
) -> io::Result<CheckedChunkRange> {
    use super::super::product::exact_len;
    let (asset, offset, length, payload_bytes) = super::parse_range_arguments(asset, offset, length, max_verify_bytes)?;
    let limits = ChunkReadLimits { payload_bytes, proof_bytes: exact_len(max_proof_bytes)? };
    let pin = parse_chunk_pin(chunk_pin)?;
    validate_chunk_range(offset, length as u64)?;
    if !crate::hot_schema::valid_id(namespace) || namespace.len() > u8::MAX as usize {
        return Err(invalid("invalid resource chunk index namespace"));
    }
    Ok(CheckedChunkRange { asset, offset, length: length as u64, pin, limits })
}

pub(in crate::project_shards::pack::local) fn validate_chunk_range(offset: u64, length: u64) -> io::Result<()> {
    if length == 0 || length > MAX_LOCAL_RESOURCE_RANGE_BYTES as u64 || offset.checked_add(length).is_none() {
        return Err(invalid("chunk-index read requires a bounded nonempty resource range"));
    }
    Ok(())
}

/// One string-facing, explicitly chunk-pinned range. Malformed input is
/// refused before the V2 reader opens the store. No legacy route is called.
pub fn read_local_resource_range_with_chunk_index(
    store: &std::path::Path, namespace: &str, receipt_sha256: &str, asset: &str,
    offset: &str, length: &str, max_verify_bytes: &str, chunk_pin: &str,
    max_proof_bytes: &str,
) -> io::Result<AuthenticatedRange> {
    use super::super::product::exact_hex;
    let receipt = exact_hex(receipt_sha256)?;
    let request = parse_chunk_range(namespace, asset, offset, length, max_verify_bytes, chunk_pin, max_proof_bytes)?;
    LocalResourceReader::open(store, namespace, receipt)?
        .read_asset_range_with_chunk_index(request.asset, request.offset, request.length, request.pin, request.limits)
}

/// Read from exactly one pinned index or persisted checkpoint. Both retain
/// the resolved .parts index over the selected child range read. The caller
/// separately pins that child's precise shard and proof root; no activation,
/// fallback, sibling read, or writer lease.
pub fn read_local_resource_partition_range_with_chunk_index(
    store: &std::path::Path, namespace: &str, source: LocalChunkPartitionReadPin<'_>, asset: &str,
    offset: &str, length: &str, max_verify_bytes: &str, chunk_pin: &str,
    max_proof_bytes: &str,
) -> io::Result<AuthenticatedRange> {
    use super::super::{product::exact_hex, LocalPartitionSelection};
    let request = parse_chunk_range(namespace, asset, offset, length, max_verify_bytes, chunk_pin, max_proof_bytes)?;
    let selection = match source {
        LocalChunkPartitionReadPin::Index(pin) =>
            LocalPartitionSelection::open(store, namespace, exact_hex(pin)?)?,
        LocalChunkPartitionReadPin::Checkpoint(pin) =>
            LocalPartitionSelection::reopen_persisted_checkpoint(store, namespace, exact_hex(pin)?)?,
    };
    selection.read_asset_range_with_chunk_index(selection.version(), request.asset, request.offset,
        request.length, request.pin, request.limits)
}

fn parse_chunk_pin(input: &str) -> io::Result<ChunkIndexPin> {
    use super::super::product::{exact_hex, exact_len};
    let malformed = || invalid("expected shard-SHA256:shard-length:index-root-SHA256");
    let (shard_sha, remaining) = input.split_once(':').ok_or_else(malformed)?;
    let (shard_len, root) = remaining.split_once(':').ok_or_else(malformed)?;
    Ok(ChunkIndexPin {
        shard: super::ShardObject { digest: exact_hex(shard_sha)?, len: exact_len(shard_len)? },
        root: exact_hex(root)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunk_pin_flag_checks_all_three_coordinates_as_canonical_values() {
        let sha = "11".repeat(32);
        let root = "a2".repeat(32);
        let pin = parse_chunk_pin(&format!("{sha}:9007199254740993:{root}")).unwrap();
        assert_eq!((pin.shard.digest, pin.shard.len, pin.root), ([0x11; 32], 9007199254740993, [0xa2; 32]));
        for bad in [
            format!("{sha}:03:{root}"), format!("{sha}:18446744073709551616:{root}"),
            format!("{sha}:3:{}", root.to_ascii_uppercase()), format!("{sha}:3:{root}:"),
            format!("{sha}:3"), format!("{}:3:{root}", &sha[..62]),
        ] {
            assert!(parse_chunk_pin(&bad).is_err(), "{bad}");
        }
    }
}
