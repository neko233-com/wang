//! Explicit one-shard session for a cooperating Win64 local store.
use super::{
    invalid, open_exact, read_catalog, shard_name, verify_content, AssetId,
    CatalogRoot, LocalResourceReader, ShardObject, ShardSource, MAX_CATALOG_PAGE_BYTES,
    MAX_CATALOG_ROOT_BYTES, MAX_LOCAL_RESOURCE_RANGE_BYTES,
};
use super::super::{identify, Identity};
use std::{fs::File, io::{self, Read, Seek, SeekFrom}};

/// How this successful range obtained its payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalResourceReadKind {
    /// Valid zero-length range: no payload handle was touched.
    NoPayload,
    /// The complete selected shard was verified for this call.
    VerifiedNow,
    /// The same still-held, previously verified shard was used.
    ReusedHeld,
}

#[derive(Debug)]
pub struct LocalResourceSessionRange {
    pub bytes: Vec<u8>,
    pub kind: LocalResourceReadKind,
    /// Complete bytes hashed in this call; zero on a hit or empty range.
    pub verified_shard_bytes: u64,
}

struct HeldShard<R, I> {
    ordinal: usize,
    object: ShardObject,
    file: R,
    id: I,
}

/// Borrow the exact receipt admitted by a LocalResourceReader. The session
/// owns no writer lock and retains at most one payload handle, with at most
/// one transient replacement. Normal Win64 write/delete sharing is denied
/// while the retained handle lives. This is not a sandbox or a new snapshot.
pub struct LocalResourceReadSession<'a> {
    reader: &'a LocalResourceReader,
    max_verify_bytes: u64,
    held: Option<HeldShard<File, Identity>>,
}

impl LocalResourceReader {
    /// Opt in to held-shard reuse with a fixed whole-shard verification
    /// budget. The limit applies before any payload open and cannot change
    /// while this session is live. Zero is valid for metadata-only ranges.
    pub fn begin_range_session(&self, max_verify_bytes: u64) -> LocalResourceReadSession<'_> {
        LocalResourceReadSession { reader: self, max_verify_bytes, held: None }
    }
}

impl LocalResourceReadSession<'_> {
    /// Release the retained handle now; the next nonempty range must verify
    /// again. Dropping the session also releases the handle.
    pub fn clear(&mut self) { self.held = None; }

    /// Read only from the supplied receipt, never from a current pointer.
    /// Check directory custody and exact persisted root and selected page on
    /// each call. No range is returned after an I/O or verification failure.
    pub fn read_asset_range(
        &mut self, asset: AssetId, offset: u64, length: usize,
    ) -> io::Result<LocalResourceSessionRange> {
        if length > MAX_LOCAL_RESOURCE_RANGE_BYTES || offset.checked_add(length as u64).is_none() {
            return Err(invalid("invalid bounded resource output range"));
        }
        let reader = self.reader;
        let root_check = (|| {
            reader.root.check()?;
            reader.catalog.check()?;
            reader.shards.check()?;
            let root = reader.descriptor.root();
            let mut bytes = vec![0; root.bytes().len().min(MAX_CATALOG_ROOT_BYTES)];
            read_catalog(&reader.catalog, root, "root", &mut bytes)?;
            Ok::<(), io::Error>(())
        })();
        if let Err(error) = root_check {
            self.clear();
            return Err(error);
        }
        read_with_held(&reader.directory, &reader.objects, &mut self.held, asset, offset,
            length, self.max_verify_bytes, |digest, scratch| reader.fetch_page(digest, scratch),
            |object| open_exact(&reader.shards.path.join(shard_name(object)), reader.shards.id.volume, object),
            |file: &File, id, object| {
                if identify(file, false)? != id || id.volume != reader.shards.id.volume
                    || file.metadata()?.len() != object.len {
                    return Err(invalid("held resource shard identity or length changed"));
                }
                Ok(())
            })
    }
}

fn read_with_held<F, O, C, R, I>(
    directory: &CatalogRoot, objects: &[ShardObject], held: &mut Option<HeldShard<R, I>>,
    asset: AssetId, offset: u64, length: usize, max_verify_bytes: u64,
    fetch_page: F, open: O, check: C,
) -> io::Result<LocalResourceSessionRange>
where
    F: FnOnce(&[u8; 32], &mut [u8]) -> io::Result<usize>,
    O: FnMut(ShardObject) -> io::Result<(R, I)>,
    C: FnMut(&R, I, ShardObject) -> io::Result<()>,
    R: Read + Seek,
    I: Copy,
{
    if length > MAX_LOCAL_RESOURCE_RANGE_BYTES || offset.checked_add(length as u64).is_none() {
        return Err(invalid("invalid bounded resource output range"));
    }
    let mut source = HeldRangeSource {
        objects, held, candidate: None, open, check, max_verify_bytes,
        kind: LocalResourceReadKind::NoPayload, verified_shard_bytes: 0,
    };
    let mut bytes = vec![0; length];
    let mut scratch = vec![0; MAX_CATALOG_PAGE_BYTES + 1];
    directory.read_asset_at(asset, offset, &mut bytes, &mut scratch, fetch_page, &mut source)?;
    if let Some(candidate) = source.candidate.take() {
        *source.held = Some(candidate);
    }
    Ok(LocalResourceSessionRange {
        bytes, kind: source.kind, verified_shard_bytes: source.verified_shard_bytes,
    })
}

struct HeldRangeSource<'a, O, C, R, I> {
    objects: &'a [ShardObject],
    held: &'a mut Option<HeldShard<R, I>>,
    candidate: Option<HeldShard<R, I>>,
    open: O,
    check: C,
    max_verify_bytes: u64,
    kind: LocalResourceReadKind,
    verified_shard_bytes: u64,
}

impl<O, C, R, I> ShardSource for HeldRangeSource<'_, O, C, R, I>
where
    O: FnMut(ShardObject) -> io::Result<(R, I)>,
    C: FnMut(&R, I, ShardObject) -> io::Result<()>,
    R: Read + Seek,
    I: Copy,
{
    fn read_exact_at(&mut self, ordinal: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
        if self.kind != LocalResourceReadKind::NoPayload {
            return Err(invalid("resource range must touch at most one shard"));
        }
        let object = *self.objects.get(ordinal).ok_or_else(|| invalid("resource ordinal is not pinned"))?;
        let end = offset.checked_add(dst.len() as u64)
            .ok_or_else(|| invalid("resource shard offset overflow"))?;
        if end > object.len {
            return Err(invalid("resource range exceeds pinned shard length"));
        }
        if object.len > self.max_verify_bytes {
            return Err(invalid("selected resource shard exceeds verification budget"));
        }

        if let Some(hit) = self.held.as_mut().filter(|shard| shard.ordinal == ordinal && shard.object == object) {
            let check = &mut self.check;
            let read = (|| {
                check(&hit.file, hit.id, object)?;
                hit.file.seek(SeekFrom::Start(offset))?;
                hit.file.read_exact(dst)?;
                check(&hit.file, hit.id, object)
            })();
            if let Err(error) = read {
                // A fault on the retained reader invalidates this handle.
                *self.held = None;
                return Err(error);
            }
            self.kind = LocalResourceReadKind::ReusedHeld;
            return Ok(());
        }

        let (mut file, id) = (self.open)(object)?;
        verify_content(&mut file, object)?;
        file.seek(SeekFrom::Start(offset))?;
        file.read_exact(dst)?;
        (self.check)(&file, id, object)?;
        // The caller installs this only after the complete catalog read
        // returns Ok. Failure here does not evict a different incumbent.
        self.candidate = Some(HeldShard { ordinal, object, file, id });
        self.kind = LocalResourceReadKind::VerifiedNow;
        self.verified_shard_bytes = object.len;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
