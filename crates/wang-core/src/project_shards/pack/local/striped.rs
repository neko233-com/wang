//! Opt-in storage for one ordinary asset striped across exact physical shards.

use super::{file_options, identify, invalid, publish_with, shard_name, verify_content,
    FilePolicy, HeldDir, Identity, LocalPackStore, Stage, CATALOG, FILE_SHARE_READ, PACK_BUFFER_BYTES, SHARDS,
    product::{canonical_root_argument, contains_physical, source_key},
};
use crate::project_shards::pack::{
    chunks::{chunk_range_cost, AuthenticatedRange, ChunkReadLimits, MAX_RANGE_BYTES,
        persisted::{chunk_index_leaf, chunk_index_storage_bytes, PersistedChunkIndex}},
    striped::{checked_layout, decode, encode, Receipt, Row, MAX_RECEIPT_BYTES},
    AssetId, ShardObject,
};
use sha2::{Digest, Sha256};
use std::{cell::Cell, fs::File, io::{self, Read, Write}, path::Path, rc::Rc};

const SUFFIX: &str = "stripes";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalStripedAssetLimits {
    /// Total source bytes for this asset. Every stripe is checked even on reuse.
    pub source_bytes: u64,
    /// Maximum logical length of any one simultaneously live stage.
    pub stage_bytes: u64,
    /// Conservative upper bound for all new objects and receipt before reuse.
    pub publication_bytes: u64,
}

#[derive(Debug, Eq, PartialEq)]
pub struct LocalStripedAssetInstall {
    /// Retain this digest independently before admitting the returned layout.
    pub receipt_sha256: [u8; 32],
    pub receipt_key: String,
    pub receipt_bytes: u64,
    pub new_receipt_bytes: u64,
    pub reused_stripes: usize,
    pub new_shard_bytes: u64,
    pub new_sidecar_bytes: u64,
    pub peak_owned_stage_bytes: u64,
}

fn open_physical(path: &Path, volume: u32, object: ShardObject) -> io::Result<File> {
    FilePolicy::NonSparse.open(path, volume, object).map(|(file, _)| file)
}

fn eof(input: &mut impl Read) -> io::Result<()> {
    let mut byte = [0; 1];
    loop {
        match input.read(&mut byte) {
            Ok(0) => return Ok(()),
            Ok(_) => return Err(invalid("striped asset exceeds its exact physical length")),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
}

fn article(dir: &HeldDir, path: &Path) -> io::Result<(File, Identity)> {
    dir.check()?;
    let file = file_options(FILE_SHARE_READ).read(true).open(path)?;
    let id = identify(&file, false)?;
    FilePolicy::NonSparse.check(&file)?;
    if id.volume != dir.id.volume || path.canonicalize()? != path {
        return Err(invalid("striped resource path is not the exact ordinary file on its held volume"));
    }
    Ok((file, id))
}

fn hold_receipt(
    catalog: &HeldDir, namespace: &str, asset: AssetId, independent_sha: [u8; 32],
) -> io::Result<(File, Identity, Receipt)> {
    let path = catalog.path.join(format!("{}.{}", hex::encode(independent_sha), SUFFIX));
    let (mut file, id) = article(catalog, &path)?;
    let count = file.metadata()?.len();
    if count > MAX_RECEIPT_BYTES as u64 {
        return Err(invalid("striped receipt exceeds its small byte bound"));
    }
    let mut bytes = vec![0; count as usize];
    file.read_exact(&mut bytes)?;
    eof(&mut file)?;
    let receipt = decode(namespace, asset, independent_sha, &bytes)?;
    if identify(&file, false)? != id { return Err(invalid("striped receipt identity changed")); }
    catalog.check()?;
    Ok((file, id, receipt))
}

fn transfer_stripe(
    source: &mut File, object: ShardObject, mut output: Option<&mut Stage>, scratch: &mut [u8],
) -> io::Result<()> {
    let mut hash = Sha256::new();
    let mut remaining = object.len;
    while remaining != 0 {
        let count = remaining.min(scratch.len() as u64) as usize;
        let bytes = &mut scratch[..count];
        source.read_exact(bytes)?;
        hash.update(&*bytes);
        if let Some(stage) = output.as_deref_mut() { stage.write_all(bytes)?; }
        remaining -= count as u64;
    }
    if <[u8; 32]>::from(hash.finalize()) != object.digest {
        return Err(invalid("striped source does not match its expected stripe fingerprint"));
    }
    Ok(())
}

/// Prepare and seal one new immutable ordinary striped receipt. The external
/// plan identifies one direct source leaf and 2..=16 ordered shard objects.
/// No V2 catalog, default read path, current pointer or other asset changes.
/// Failures can leave bounded unreachable sealed objects, not a replacement.
pub fn prepare_local_striped_asset(
    source_root: &Path, source_leaf: &str, store: &Path, namespace: &str, asset: AssetId,
    expected_stripes: &[ShardObject], prior_receipt_pin: Option<[u8; 32]>, limits: LocalStripedAssetLimits,
) -> io::Result<LocalStripedAssetInstall> {
    source_key(source_leaf, true)?;
    let (total, receipt_len) = checked_layout(namespace, expected_stripes)?;
    let mut peak = receipt_len as u64;
    let mut worst = receipt_len as u64;
    let mut index_lengths = Vec::with_capacity(expected_stripes.len());
    for &object in expected_stripes {
        let index_len = chunk_index_storage_bytes(object)?;
        peak = peak.max(object.len).max(index_len);
        worst = worst.checked_add(object.len).and_then(|n| n.checked_add(index_len))
            .ok_or_else(|| invalid("striped asset publication worst-case byte count overflows"))?;
        index_lengths.push(index_len);
    }
    if total > limits.source_bytes || peak > limits.stage_bytes || worst > limits.publication_bytes {
        return Err(invalid("striped asset would exceed an explicit staging or publication budget"));
    }

    let source_dir = HeldDir::open(canonical_root_argument(source_root)?)?;
    let store_dir = HeldDir::open(canonical_root_argument(store)?)?;
    if contains_physical(&source_dir, &store_dir)? || contains_physical(&store_dir, &source_dir)? {
        return Err(invalid("striped source and store must occupy disjoint held roots"));
    }
    let (mut input, source_id) = article(&source_dir, &source_dir.path.join(source_leaf))?;
    if input.metadata()?.len() != total {
        return Err(invalid("striped source is not the complete declared asset"));
    }
    let mut writer = LocalPackStore::open(&store_dir.path)?;
    if writer.root.id != store_dir.id { return Err(invalid("striped writer store identity changed")); }
    let prior = prior_receipt_pin.map(|pin| hold_receipt(&writer.files.catalog, namespace, asset, pin))
        .transpose()?;
    let stage_peak = Rc::new(Cell::new(0));
    let mut scratch = [0; PACK_BUFFER_BYTES];
    let mut rows = Vec::with_capacity(expected_stripes.len());
    let (mut new_shard_bytes, mut new_sidecar_bytes, mut reused) = (0, 0, 0);
    for (ordinal, (&object, &index_len)) in expected_stripes.iter().zip(&index_lengths).enumerate() {
        let retained = prior.as_ref().and_then(|(_, _, receipt)| receipt.rows.get(ordinal)).copied()
            .filter(|row| row.pin.shard == object);
        if let Some(row) = retained {
            transfer_stripe(&mut input, object, None, &mut scratch)?;
            writer.files.shards.check()?;
            writer.files.catalog.check()?;
            let payload_path = writer.files.shards.path.join(shard_name(object));
            let mut payload = open_physical(&payload_path, writer.files.shards.id.volume, object)?;
            verify_content(&mut payload, object)?;
            let index_path = writer.files.catalog.path.join(chunk_index_leaf(row.pin));
            let expected = ShardObject { len: index_len, digest: row.sidecar_sha256 };
            let mut index = open_physical(&index_path, writer.files.catalog.id.volume, expected)?;
            verify_content(&mut index, expected)?;
            PersistedChunkIndex::open(index, row.pin)?;
            rows.push(row);
            reused += 1;
            continue;
        }
        let mut stage = Stage::create(&writer.files.shards, &stage_peak)?;
        transfer_stripe(&mut input, object, Some(&mut stage), &mut scratch)?;
        if publish_with(stage, &writer.files.shards, &shard_name(object), object, FilePolicy::NonSparse)? {
            new_shard_bytes += object.len;
        }
        let index = writer.install_admitted_chunk_index(object, index_len, FilePolicy::NonSparse)?;
        stage_peak.set(stage_peak.get().max(index.peak_owned_stage_bytes));
        new_sidecar_bytes += index.newly_added_bytes;
        rows.push(Row { pin: index.pin, sidecar_sha256: index.sha256 });
    }
    eof(&mut input)?;
    source_dir.check()?;
    if identify(&input, false)? != source_id || input.metadata()?.len() != total {
        return Err(invalid("striped source identity changed"));
    }
    if let Some((file, id, _)) = &prior {
        if identify(file, false)? != *id { return Err(invalid("prior striped receipt identity changed")); }
    }
    writer.check_receipt_custody()?;
    let bytes = encode(namespace, asset, &rows)?;
    if bytes.len() != receipt_len { return Err(invalid("striped receipt geometry changed")); }
    let receipt_sha256 = Sha256::digest(&bytes).into();
    let leaf = writer.files.metadata_with(&bytes, receipt_sha256, SUFFIX, FilePolicy::NonSparse)?;
    hold_receipt(&writer.files.catalog, namespace, asset, receipt_sha256)?;
    let new_receipt_bytes = writer.files.usage.newly_published_metadata_bytes;
    Ok(LocalStripedAssetInstall {
        receipt_sha256, receipt_key: format!("catalog/{leaf}"), receipt_bytes: receipt_len as u64,
        new_receipt_bytes, reused_stripes: reused, new_shard_bytes, new_sidecar_bytes,
        peak_owned_stage_bytes: stage_peak.get().max(writer.files.peak.get()),
    })
}

/// One caller-pinned ordinary striped asset. The exact .stripes handle
/// and its parent identities remain held through each read.
pub struct LocalStripedAssetReader {
    root: HeldDir,
    catalog: HeldDir,
    shards: HeldDir,
    file: File,
    id: Identity,
    receipt: Receipt,
    asset: AssetId,
}

impl LocalStripedAssetReader {
    pub fn open(store: &Path, namespace: &str, asset: AssetId, independent_receipt_sha256: [u8; 32])
        -> io::Result<Self>
    {
        let root = HeldDir::open(canonical_root_argument(store)?)?;
        let catalog = HeldDir::open(root.path.join(CATALOG))?;
        let shards = HeldDir::open(root.path.join(SHARDS))?;
        if catalog.id.volume != root.id.volume || shards.id.volume != root.id.volume || catalog.id == shards.id {
            return Err(invalid("striped catalog and shards require distinct held paths on the store volume"));
        }
        let (file, id, receipt) = hold_receipt(&catalog, namespace, asset, independent_receipt_sha256)?;
        Ok(Self { root, catalog, shards, file, id, receipt, asset })
    }

    fn check(&self) -> io::Result<()> {
        self.root.check()?;
        self.catalog.check()?;
        self.shards.check()?;
        if identify(&self.file, false)? != self.id { return Err(invalid("striped receipt identity changed")); }
        Ok(())
    }

    /// Resolve and budget the complete range before opening any proof or data
    /// file. Only one proof/data handle pair is live at a time. A failed later
    /// stripe discards the private prefix; no bytes from it are returned.
    pub fn read_range(&self, offset: u64, length: u64, limits: ChunkReadLimits) -> io::Result<AuthenticatedRange> {
        if length == 0 || length > MAX_RANGE_BYTES || offset.checked_add(length).is_none() {
            return Err(invalid("striped resource requires a bounded nonempty output range"));
        }
        self.check()?;
        let segments = self.receipt.page.striped_asset_segments(self.asset, offset, length)?;
        let mut plan = Vec::with_capacity(segments.len());
        let (mut payload_bytes, mut proof_bytes) = (0u64, 0u64);
        for (ordinal, start, len) in segments {
            let row = *self.receipt.rows.get(ordinal).ok_or_else(|| invalid("stripe ordinal is not admitted"))?;
            let (payload, proofs) = chunk_range_cost(row.pin.shard, start, len)?;
            payload_bytes = payload_bytes.checked_add(payload)
                .ok_or_else(|| invalid("striped payload verification budget overflows"))?;
            proof_bytes = proof_bytes.checked_add(proofs)
                .ok_or_else(|| invalid("striped proof verification budget overflows"))?;
            plan.push((row.pin, start, len, ChunkReadLimits { payload_bytes: payload, proof_bytes: proofs }));
        }
        if payload_bytes > limits.payload_bytes || proof_bytes > limits.proof_bytes {
            return Err(invalid("striped range exceeds an aggregate verification budget"));
        }
        let mut bytes = Vec::with_capacity(length as usize);
        for (pin, start, len, cost) in plan {
            let path = self.catalog.path.join(chunk_index_leaf(pin));
            let (file, _) = article(&self.catalog, &path)?;
            let mut index = PersistedChunkIndex::open(file, pin)?;
            let range = index.read_range(start, len, cost, |object| {
                open_physical(&self.shards.path.join(shard_name(object)), self.shards.id.volume, object)
            })?;
            if range.verified_payload_bytes != cost.payload_bytes || range.verified_proof_bytes != cost.proof_bytes {
                return Err(invalid("striped verifier did not reconcile with the approved budget"));
            }
            bytes.extend_from_slice(&range.bytes);
        }
        if bytes.len() != length as usize { return Err(invalid("striped output length did not reconcile")); }
        self.check()?;
        Ok(AuthenticatedRange { bytes, verified_payload_bytes: payload_bytes, verified_proof_bytes: proof_bytes })
    }
}
