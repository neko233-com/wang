//! Sequential verified ranges for an explicitly opened Win64 local receipt.

use super::{invalid, open_exact, open_held_partition_child, read_catalog, shard_name, verify_content,
    AssetId, HeldDir, LocalResourceReader, ResourcePartitionIndex, ShardObject,
    MAX_CATALOG_PAGE_BYTES, MAX_CATALOG_ROOT_BYTES};
use crate::project_shards::pack::PACK_BUFFER_BYTES;
use std::{fs::File, io::{self, Read, Seek, SeekFrom}};

/// A sequential reader over one exact selected resource range. Owns one
/// verified read-only shard handle, or none for a valid empty range. Every
/// read uses caller-owned storage and returns at most 64 KiB. Dropping the
/// stream releases the handle.
pub struct LocalResourceAssetStream {
    range: AssetRange<File>,
    verified_shard_bytes: u64,
}

impl LocalResourceAssetStream {
    pub fn remaining(&self) -> u64 { self.range.remaining }
    pub fn verified_shard_bytes(&self) -> u64 { self.verified_shard_bytes }
}

impl Read for LocalResourceAssetStream {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> { self.range.read(dst) }
}

pub(in crate::project_shards::pack::local) fn open_held_partition_stream(
    root: HeldDir, catalog: HeldDir, index: &ResourcePartitionIndex, asset: AssetId,
    offset: u64, length: u64, max_verify_bytes: u64,
) -> io::Result<LocalResourceAssetStream> {
    open_held_partition_child(root, catalog, index, asset)?
        .open_asset_stream(asset, offset, length, max_verify_bytes)
}

impl LocalResourceReader {
    /// Open an explicitly bounded u64 range of one asset without allocating its
    /// output. Recheck the pinned root and selected page once. Verify the whole
    /// selected shard (subject to the separate limit) before exposing any
    /// data; all later reads use that same no-write/no-delete handle, not a
    /// path reopen. Unsupported multiple-shard pages are refused. Later read
    /// or destination failure can leave a caller with a partial output stream.
    pub fn open_asset_stream(
        &self, asset: AssetId, offset: u64, length: u64, max_verify_bytes: u64,
    ) -> io::Result<LocalResourceAssetStream> {
        if offset.checked_add(length).is_none() {
            return Err(invalid("resource stream range end overflows u64"));
        }
        self.root.check()?;
        self.catalog.check()?;
        self.shards.check()?;
        let root = self.descriptor.root();
        let mut scratch = vec![0; root.bytes().len().min(MAX_CATALOG_ROOT_BYTES)];
        read_catalog(&self.catalog, root, "root", &mut scratch)?;
        scratch.resize(MAX_CATALOG_PAGE_BYTES + 1, 0);
        let selected = self.directory.single_shard_asset_range(asset, offset, length, &mut scratch,
            |digest, page| self.fetch_page(digest, page))?;

        let (range, verified_shard_bytes) = open_verified_range(&self.objects, selected, length,
            max_verify_bytes, |object| {
                open_exact(&self.shards.path.join(shard_name(object)), self.shards.id.volume, object)
                    .map(|(file, _)| file)
            })?;
        self.root.check()?;
        self.catalog.check()?;
        self.shards.check()?;
        Ok(LocalResourceAssetStream { range, verified_shard_bytes })
    }
}

struct AssetRange<R> {
    reader: Option<R>,
    remaining: u64,
}

impl<R: Read> Read for AssetRange<R> {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
        let count = self.remaining.min(dst.len().min(PACK_BUFFER_BYTES) as u64) as usize;
        if count == 0 { return Ok(0); }
        let reader = self.reader.as_mut().ok_or_else(|| invalid("resource stream has no held shard"))?;
        let n = reader.read(&mut dst[..count])?;
        if n == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "verified resource stream ended early"));
        }
        self.remaining -= n as u64;
        Ok(n)
    }
}

fn open_verified_range<R: Read + Seek>(
    objects: &[ShardObject], selected: Option<(usize, u64)>, length: u64,
    max_verify_bytes: u64, open: impl FnOnce(ShardObject) -> io::Result<R>,
) -> io::Result<(AssetRange<R>, u64)> {
    if length == 0 && selected.is_none() {
        return Ok((AssetRange { reader: None, remaining: 0 }, 0));
    }
    let (ordinal, offset) = selected.ok_or_else(|| invalid("resource stream has no selected shard"))?;
    let object = *objects.get(ordinal).ok_or_else(|| invalid("resource stream ordinal is not pinned"))?;
    if length == 0 || offset.checked_add(length).is_none_or(|end| end > object.len) {
        return Err(invalid("resource stream range exceeds pinned shard length"));
    }
    if object.len > max_verify_bytes {
        return Err(invalid("selected resource shard exceeds verification budget"));
    }
    let mut reader = open(object)?;
    verify_content(&mut reader, object)?;
    reader.seek(SeekFrom::Start(offset))?;
    Ok((AssetRange { reader: Some(reader), remaining: length }, object.len))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::{cell::Cell, io::Cursor};

    #[test]
    fn verified_stream_checks_before_return_and_reads_only_the_bounded_range() {
        let payload = b"0123456789";
        let pin = ShardObject { len: 10, digest: Sha256::digest(payload).into() };
        let unselected = ShardObject { len: 2u64 << 40, digest: [0; 32] };
        let objects = [unselected, pin];
        let opens = Cell::new(0);
        let open = |selected| {
            opens.set(opens.get() + 1);
            assert_eq!(selected, pin);
            Ok(Cursor::new(payload))
        };
        assert!(open_verified_range(&objects, Some((1, 2)), 5, 9, open).is_err());
        assert!(open_verified_range(&objects, Some((1, u64::MAX)), 1, 10, open).is_err());
        let (mut empty, verified) = open_verified_range(&objects, None, 0, 0, open).unwrap();
        assert_eq!(empty.read(&mut [0; 1]).unwrap(), 0);
        assert_eq!(verified, 0);
        assert_eq!(opens.get(), 0);
        assert!(open_verified_range(&objects, Some((1, 2)), 5, 10,
            |_| Ok(Cursor::new(b"012345678X"))).is_err());

        let (mut stream, verified) = open_verified_range(&objects, Some((1, 2)), 5, 10, open).unwrap();
        assert_eq!(verified, 10);
        let mut pair = [0; 2];
        stream.read_exact(&mut pair).unwrap();
        assert_eq!(&pair, b"23");
        stream.read_exact(&mut pair).unwrap();
        assert_eq!(&pair, b"45");
        assert_eq!(stream.read(&mut pair).unwrap(), 1);
        assert_eq!(pair[0], b'6');
        assert_eq!(stream.remaining, 0);
        assert_eq!(stream.read(&mut pair).unwrap(), 0);
        assert_eq!(opens.get(), 1);
    }
}
