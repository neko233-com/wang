//! An ordinary, opt-in receipt for one asset across physical stripes.
//! The V2 single-shard-per-page receipt and defaults are unchanged.

use super::{chunks::ChunkIndexPin, AssetId, ShardObject, MAX_SHA256_MESSAGE_BYTES};
use crate::project_shards::catalog::{encode_striped_asset_page, CatalogPage};
use sha2::{Digest, Sha256};
use std::io;

const MAGIC: &[u8] = b"WANG.resource.striped\0\x01";
const ROW_BYTES: usize = 104;
pub(super) const MIN_STRIPES: usize = 2;
pub(super) const MAX_STRIPES: usize = 16;
pub(super) const MAX_RECEIPT_BYTES: usize = MAGIC.len() + 1 + 255 + 16 + 8 + 2 + 32 + ROW_BYTES * MAX_STRIPES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Row {
    pub(super) pin: ChunkIndexPin,
    // The reader uses chunk proofs. This complete sidecar SHA is used to
    // independently reaffirm an existing object for incremental reuse.
    pub(super) sidecar_sha256: [u8; 32],
}

pub(super) struct Receipt {
    pub(super) rows: Vec<Row>,
    pub(super) page: CatalogPage,
}

pub(super) fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub(super) fn checked_namespace(namespace: &str) -> io::Result<()> {
    if namespace.len() > 255 || !crate::hot_schema::valid_id(namespace) {
        return Err(invalid("striped asset requires a stable resource namespace"));
    }
    Ok(())
}

pub(super) fn checked_layout(namespace: &str, stripes: &[ShardObject]) -> io::Result<(u64, usize)> {
    checked_namespace(namespace)?;
    if !(MIN_STRIPES..=MAX_STRIPES).contains(&stripes.len()) {
        return Err(invalid("striped asset requires between 2 and 16 physical stripes"));
    }
    let mut total = 0u64;
    for stripe in stripes {
        if stripe.len == 0 || stripe.len > MAX_SHA256_MESSAGE_BYTES {
            return Err(invalid("invalid striped asset shard length"));
        }
        total = total.checked_add(stripe.len).ok_or_else(|| invalid("striped asset length overflows"))?;
    }
    Ok((total, MAGIC.len() + 1 + namespace.len() + 16 + 8 + 2 + 32 + ROW_BYTES * stripes.len()))
}

fn page_for(namespace: &str, asset: AssetId, objects: &[ShardObject]) -> io::Result<Vec<u8>> {
    let lengths: Vec<_> = objects.iter().map(|object| object.len).collect();
    encode_striped_asset_page(namespace, asset, &lengths)
}

pub(super) fn encode(namespace: &str, asset: AssetId, rows: &[Row]) -> io::Result<Vec<u8>> {
    let objects: Vec<_> = rows.iter().map(|row| row.pin.shard).collect();
    let (total, bytes) = checked_layout(namespace, &objects)?;
    let page = page_for(namespace, asset, &objects)?;
    let mut result = Vec::with_capacity(bytes);
    result.extend_from_slice(MAGIC);
    result.push(namespace.len() as u8);
    result.extend_from_slice(namespace.as_bytes());
    result.extend_from_slice(&asset);
    result.extend_from_slice(&total.to_le_bytes());
    result.extend_from_slice(&(rows.len() as u16).to_le_bytes());
    result.extend_from_slice(&Sha256::digest(page));
    for row in rows {
        result.extend_from_slice(&row.pin.shard.len.to_le_bytes());
        result.extend_from_slice(&row.pin.shard.digest);
        result.extend_from_slice(&row.pin.root);
        result.extend_from_slice(&row.sidecar_sha256);
    }
    Ok(result)
}

fn take<const N: usize>(cursor: &mut &[u8]) -> io::Result<[u8; N]> {
    let (bytes, rest) = cursor.split_at_checked(N).ok_or_else(|| invalid("truncated striped receipt"))?;
    *cursor = rest;
    Ok(bytes.try_into().expect("checked receipt field size"))
}

pub(super) fn decode(
    namespace: &str, asset: AssetId, independently_pinned: [u8; 32], bytes: &[u8],
) -> io::Result<Receipt> {
    if bytes.len() > MAX_RECEIPT_BYTES || <[u8; 32]>::from(Sha256::digest(bytes)) != independently_pinned {
        return Err(invalid("striped receipt length or independent digest mismatch"));
    }
    let mut cur = bytes.strip_prefix(MAGIC).ok_or_else(|| invalid("unknown striped receipt magic"))?;
    let scope_len = usize::from(take::<1>(&mut cur)?[0]);
    let (scope, rest) = cur.split_at_checked(scope_len)
        .ok_or_else(|| invalid("truncated striped receipt namespace"))?;
    if scope != namespace.as_bytes() { return Err(invalid("striped receipt namespace mismatch")); }
    cur = rest;
    if take::<16>(&mut cur)? != asset { return Err(invalid("striped receipt asset mismatch")); }
    let declared_total = u64::from_le_bytes(take(&mut cur)?);
    let count = usize::from(u16::from_le_bytes(take(&mut cur)?));
    let page_pin = take(&mut cur)?;
    if !(MIN_STRIPES..=MAX_STRIPES).contains(&count) || cur.len() != count * ROW_BYTES {
        return Err(invalid("invalid striped receipt row count or length"));
    }
    let mut rows = Vec::with_capacity(count);
    let mut objects = Vec::with_capacity(count);
    for _ in 0..count {
        let shard = ShardObject { len: u64::from_le_bytes(take(&mut cur)?), digest: take(&mut cur)? };
        objects.push(shard);
        rows.push(Row { pin: ChunkIndexPin { shard, root: take(&mut cur)? }, sidecar_sha256: take(&mut cur)? });
    }
    let (total, length) = checked_layout(namespace, &objects)?;
    if total != declared_total || length != bytes.len() {
        return Err(invalid("striped receipt does not match its checked extent"));
    }
    let page = CatalogPage::open(namespace, page_pin, &page_for(namespace, asset, &objects)?)?;
    Ok(Receipt { rows, page })
}
