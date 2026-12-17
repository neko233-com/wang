//! Explicit ordinary proof-index installation in a held local store.

use super::{identify, invalid, publish_with, shard_name, FilePolicy, LocalPackStore, ShardObject, Stage,
    PACK_BUFFER_BYTES};
use crate::project_shards::pack::chunks::{persisted::{
    chunk_index_leaf, chunk_index_storage_bytes, write_persisted_chunk_index,
}, ChunkIndexPin};
use sha2::{Digest, Sha256};
use std::{cell::Cell, io::{self, Read, Seek, SeekFrom}, rc::Rc};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalChunkIndexBuildLimits {
    /// Complete shard bytes that may be read to construct the index.
    pub shard_bytes: u64,
    /// Final index length and maximum logical bytes of the owned stage.
    pub index_bytes: u64,
}

#[derive(Debug, Eq, PartialEq)]
pub struct LocalChunkIndexInstall {
    /// Deliberately separate from the V2 receipt. Retain this through the
    /// caller's trusted handoff; never infer it from an installed index.
    pub pin: ChunkIndexPin,
    pub key: String,
    /// SHA-256 of the complete canonical sidecar, for custody/audit only.
    /// Range reads do not hash the complete sidecar.
    pub sha256: [u8; 32],
    pub stored_bytes: u64,
    pub newly_added_bytes: u64,
    pub peak_owned_stage_bytes: u64,
}

impl LocalPackStore {
    /// Install one exact ordinary chunk index for a shard listed in an
    /// independently pinned V2 receipt. No receipt, shard or current pointer
    /// is changed. This explicit producer reads the whole selected shard;
    /// it does not open unrelated payloads or search for existing pins.
    pub fn install_chunk_index(
        &mut self, namespace: &str, independent_receipt_sha256: [u8; 32], shard: ShardObject,
        limits: LocalChunkIndexBuildLimits,
    ) -> io::Result<LocalChunkIndexInstall> {
        let stored_bytes = chunk_index_storage_bytes(shard)?;
        if shard.len > limits.shard_bytes || stored_bytes > limits.index_bytes {
            return Err(invalid("chunk index installation exceeds the explicit byte budget"));
        }
        let descriptor = self.read_reuse_receipt(namespace, independent_receipt_sha256)?;
        if !descriptor.objects().any(|object| object == shard) {
            return Err(invalid("chunk index shard is not in the independent receipt"));
        }
        self.install_admitted_chunk_index(shard, stored_bytes, FilePolicy::Legacy)
    }

    // Only callers that already admitted the exact shard may enter here.
    pub(super) fn install_admitted_chunk_index(
        &mut self, shard: ShardObject, stored_bytes: u64, policy: FilePolicy,
    ) -> io::Result<LocalChunkIndexInstall> {
        if chunk_index_storage_bytes(shard)? != stored_bytes {
            return Err(invalid("chunk index staging size does not match its geometry"));
        }
        self.files.shards.check()?;
        let (payload, _) = policy.open(&self.files.shards.path.join(shard_name(shard)),
            self.files.shards.id.volume, shard)?;

        let peak = Rc::new(Cell::new(0));
        let mut stage = Stage::create(&self.files.catalog, &peak)?;
        let (pin, sha256) = {
            let file = stage.file.as_mut().ok_or_else(|| invalid("chunk index stage is closed"))?;
            // The codec patches its header. Use the raw held stage file,
            // then charge actual logical bytes, not cumulative writes.
            let index = write_persisted_chunk_index(shard, payload, &mut *file)?;
            let pin = index.pin();
            if index.stored_bytes() != stored_bytes || pin.shard != shard {
                return Err(invalid("chunk index production changed the expected geometry"));
            }
            let file = index.into_inner();
            if identify(file, false)? != stage.id || file.metadata()?.len() != stored_bytes {
                return Err(invalid("chunk index stage identity changed"));
            }
            (pin, digest_exact(file, stored_bytes)?)
        };
        stage.bytes = stored_bytes;
        peak.set(stored_bytes);

        self.check_receipt_custody()?;
        self.files.shards.check()?;
        let leaf = chunk_index_leaf(pin);
        let expected = ShardObject { len: stored_bytes, digest: sha256 };
        // Existing publish handles a no-replace same-directory rename,
        // reuses only exactly equal bytes, and removes this owned stage.
        let added = publish_with(stage, &self.files.catalog, &leaf, expected, policy)?;
        Ok(LocalChunkIndexInstall { pin, key: format!("catalog/{leaf}"), sha256, stored_bytes,
            newly_added_bytes: if added { stored_bytes } else { 0 },
            peak_owned_stage_bytes: peak.get(),
        })
    }
}

fn digest_exact(file: &mut (impl Read + Seek), bytes: u64) -> io::Result<[u8; 32]> {
    let mut sha = Sha256::new();
    file.seek(SeekFrom::Start(0))?;
    let mut scratch = [0; PACK_BUFFER_BYTES];
    let mut remaining = bytes;
    while remaining != 0 {
        let count = remaining.min(PACK_BUFFER_BYTES as u64) as usize;
        file.read_exact(&mut scratch[..count])?;
        sha.update(&scratch[..count]);
        remaining -= count as u64;
    }
    let mut extra = [0; 1];
    loop {
        match file.read(&mut extra) {
            Ok(0) => return Ok(sha.finalize().into()),
            Ok(_) => return Err(invalid("chunk index stage extends past its encoded length")),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
}

/// String-facing installer boundary, shared by the ordinary resource CLI.
/// All authorization inputs and size ceilings are checked before opening
/// the store or its writer lease.
pub fn install_local_resource_chunk_index(
    store: &std::path::Path, namespace: &str, receipt_sha256: &str, shard_sha256: &str,
    shard_length: &str, max_shard_bytes: &str, max_index_bytes: &str,
) -> io::Result<LocalChunkIndexInstall> {
    use super::product::{canonical_root_argument, exact_hex, exact_len};
    let receipt = exact_hex(receipt_sha256)?;
    let shard = ShardObject { digest: exact_hex(shard_sha256)?, len: exact_len(shard_length)? };
    let limits = LocalChunkIndexBuildLimits {
        shard_bytes: exact_len(max_shard_bytes)?, index_bytes: exact_len(max_index_bytes)?,
    };
    if !crate::hot_schema::valid_id(namespace) || namespace.len() > u8::MAX as usize {
        return Err(invalid("invalid resource chunk index namespace"));
    }
    if shard.len > limits.shard_bytes || chunk_index_storage_bytes(shard)? > limits.index_bytes {
        return Err(invalid("chunk index installation exceeds the explicit byte budget"));
    }
    LocalPackStore::open(&canonical_root_argument(store)?)?.install_chunk_index(namespace, receipt, shard, limits)
}
