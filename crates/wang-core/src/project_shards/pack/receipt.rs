//! Explicit digest-pinned V2 reuse receipt. Nothing here reads a path,
//! trusts an ambient snapshot, installs a pointer, or verifies stored objects.
use super::{
    finish, validate_pack, AssetFingerprint, GroupRecord, PackDescriptor, PackGroup, PackStats,
    ShardObject, MAX_PACK_GROUPS, MAX_PACK_GROUP_ASSETS,
};
use sha2::{Digest, Sha256};
use std::io;

// Exact LE layout:
// magic, u8 namespace length, namespace, descriptor+root SHA-256, u16 groups;
// group ID, shard SHA-256, u64 shard length, u16 asset count;
// then sorted (asset ID, u64 length, SHA-256) for that group.
// Group order is also the shard ordinal and catalog page order.
const MAGIC: &[u8] = b"WANG.resource.receipt\0\x02";
const HEADER_BYTES: usize = 1 + 32 + 32 + 2;
const GROUP_BYTES: usize = 16 + 32 + 8 + 2;
const ASSET_BYTES: usize = 16 + 8 + 32;
/// Ingress cap, including all headers. A file adapter should enforce this
/// limit before allocation, using one no-follow file handle and exact EOF.
pub const MAX_PACK_RECEIPT_BYTES: usize = MAGIC.len() + HEADER_BYTES + 255
    + MAX_PACK_GROUPS * (GROUP_BYTES + MAX_PACK_GROUP_ASSETS * ASSET_BYTES);

/// Certified only by separate caller trust in its digest. Canonical encoding
/// does not make this receipt an authenticated statement by itself.
#[derive(Debug)]
pub struct ReuseReceipt {
    contents: Vec<u8>,
    sha256: [u8; 32],
}

impl ReuseReceipt {
    pub fn bytes(&self) -> &[u8] { &self.contents }
    pub fn sha256(&self) -> [u8; 32] { self.sha256 }
}

/// Export exact reuse metadata from a prepared descriptor. A caller may
/// store this immutable artifact under its digest; this API performs no I/O.
/// This is not the V1 local .pack catalog manifest and does not replace it.
pub fn encode_reuse_receipt(descriptor: &PackDescriptor) -> ReuseReceipt {
    let size = MAGIC.len() + HEADER_BYTES + descriptor.namespace.len()
        + descriptor.groups.iter().map(|g| GROUP_BYTES + g.assets.len() * ASSET_BYTES).sum::<usize>();
    let mut bytes = Vec::with_capacity(size);
    bytes.extend_from_slice(MAGIC);
    bytes.push(descriptor.namespace.len() as u8);
    bytes.extend_from_slice(descriptor.namespace.as_bytes());
    bytes.extend_from_slice(&descriptor.digest);
    bytes.extend_from_slice(&descriptor.root.digest);
    bytes.extend_from_slice(&(descriptor.groups.len() as u16).to_le_bytes());
    for group in &descriptor.groups {
        bytes.extend_from_slice(&group.id);
        bytes.extend_from_slice(&group.object.digest);
        bytes.extend_from_slice(&group.object.len.to_le_bytes());
        bytes.extend_from_slice(&(group.assets.len() as u16).to_le_bytes());
        for asset in &group.assets {
            bytes.extend_from_slice(&asset.id);
            bytes.extend_from_slice(&asset.len.to_le_bytes());
            bytes.extend_from_slice(&asset.digest);
        }
    }
    let sha256 = Sha256::digest(&bytes).into();
    ReuseReceipt { contents: bytes, sha256 }
}

/// Admit only the explicitly pinned exact V2 receipt for this resource scope.
/// The expected storage digest must be supplied independently; do not
/// compute it from the untrusted file that is being opened. Reconstruct the
/// canonical V1 catalog root/pages and descriptor from the checked metadata.
/// Passing the recovered descriptor to prepare_pack still requires every
/// retained payload object to be verified by the PackStore.
pub fn open_reuse_receipt(
    namespace: &str, expected_sha256: [u8; 32], bytes: &[u8],
) -> io::Result<PackDescriptor> {
    if !crate::hot_schema::valid_id(namespace) || namespace.len() > 255 {
        return Err(bad("invalid pack receipt namespace"));
    }
    if bytes.len() > MAX_PACK_RECEIPT_BYTES {
        return Err(bad("pack receipt above byte limit"));
    }
    if <[u8; 32]>::from(Sha256::digest(bytes)) != expected_sha256 {
        return Err(bad("pack receipt digest mismatch"));
    }
    let mut rest = bytes.strip_prefix(MAGIC).ok_or_else(|| bad("unknown pack receipt format"))?;
    let len = usize::from(take::<1>(&mut rest)?[0]);
    if take_slice(&mut rest, len)? != namespace.as_bytes() {
        return Err(bad("pack receipt namespace mismatch"));
    }
    let descriptor_pin = take::<32>(&mut rest)?;
    let root_pin = take::<32>(&mut rest)?;
    let group_count = usize::from(u16::from_le_bytes(take(&mut rest)?));
    if group_count > MAX_PACK_GROUPS || rest.len() < group_count * (GROUP_BYTES + ASSET_BYTES) {
        return Err(bad("invalid pack receipt group count"));
    }

    let mut records = Vec::with_capacity(group_count);
    for _ in 0..group_count {
        let id = take(&mut rest)?;
        let digest = take(&mut rest)?;
        let len = u64::from_le_bytes(take(&mut rest)?);
        let asset_count = usize::from(u16::from_le_bytes(take(&mut rest)?));
        if asset_count == 0 || asset_count > MAX_PACK_GROUP_ASSETS {
            return Err(bad("invalid pack receipt asset count"));
        }
        // Reserve only after the declared bounded records are all present.
        let mut asset_rows = take_slice(&mut rest, asset_count * ASSET_BYTES)?;
        let mut assets = Vec::with_capacity(asset_count);
        for _ in 0..asset_count {
            assets.push(AssetFingerprint {
                id: take(&mut asset_rows)?,
                len: u64::from_le_bytes(take(&mut asset_rows)?),
                digest: take(&mut asset_rows)?,
            });
        }
        records.push(GroupRecord { id, object: ShardObject { digest, len }, assets });
    }
    if !rest.is_empty() {
        return Err(bad("unexpected trailing pack receipt data"));
    }
    let groups: Vec<_> = records.iter().map(|r| PackGroup { id: r.id, assets: &r.assets }).collect();
    let lengths = validate_pack(namespace, &groups, None).map_err(|_| bad("invalid pack receipt layout"))?;
    if !lengths.into_iter().zip(&records).all(|(len, r)| len == r.object.len) {
        return Err(bad("pack receipt shard length mismatch"));
    }
    let descriptor = finish(namespace, records, PackStats::default())?.descriptor;
    if descriptor.root.digest != root_pin || descriptor.digest != descriptor_pin {
        return Err(bad("pack receipt derived catalog or descriptor mismatch"));
    }
    Ok(descriptor)
}

fn take_slice<'a>(rest: &mut &'a [u8], size: usize) -> io::Result<&'a [u8]> {
    let (value, tail) = rest.split_at_checked(size).ok_or_else(|| bad("truncated pack receipt"))?;
    *rest = tail;
    Ok(value)
}

fn take<const N: usize>(rest: &mut &[u8]) -> io::Result<[u8; N]> {
    Ok(take_slice(rest, N)?.try_into().expect("checked fixed width"))
}

fn bad(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
mod tests;