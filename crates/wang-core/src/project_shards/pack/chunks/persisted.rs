//! Canonical fixed-record storage for the ordinary V1 chunk proof tree.
//!
//! A caller supplies a fresh, owned staging handle and independently admits
//! its returned pin. No filesystem discovery, active pointer, or fallback.

use super::{geometry, invalid, produce_chunk_index, read_authenticated_range, AuthenticatedRange,
    ChunkIndexPin, ChunkNode, ChunkReadLimits, ShardObject, CHUNK_BYTES};
use std::io::{self, Read, Seek, SeekFrom, Write};

const MAGIC: &[u8; 8] = b"WANGCHIX";
const VERSION: u16 = 1;
const HEADER_BYTES: usize = 104;
const RECORD_BYTES: u64 = 32;

#[derive(Clone, Copy)]
struct Layout {
    leaves: u64,
    height: u8,
    records: u64,
    bytes: u64,
}

// Preceding missing leaves are collapsed in maximal all-empty subtrees.
// The tail's population count gives their number. The resulting full binary
// tree has two nodes per terminal (real leaf or collapsed subtree), minus one.
fn subtree_records(leaves: u64, span: u64) -> u64 {
    2 * (leaves + u64::from((span - leaves).count_ones())) - 1
}

impl Layout {
    fn new(shard: ShardObject) -> io::Result<Self> {
        let (leaves, height) = geometry(shard)?;
        let records = subtree_records(leaves, 1u64 << height);
        let bytes = records.checked_mul(RECORD_BYTES).and_then(|n| n.checked_add(HEADER_BYTES as u64))
            .ok_or_else(|| invalid("persisted chunk index length overflows u64"))?;
        Ok(Self { leaves, height: height as u8, records, bytes })
    }

    fn record(self, node: ChunkNode) -> io::Result<u64> {
        let span = 1u64.checked_shl(u32::from(self.height))
            .ok_or_else(|| invalid("persisted chunk index height invalid"))?;
        let width = 1u64.checked_shl(u32::from(node.level))
            .filter(|width| *width <= span)
            .ok_or_else(|| invalid("persisted chunk node level outside the tree"))?;
        let wanted = node.index.checked_mul(width).filter(|start| *start < span)
            .ok_or_else(|| invalid("persisted chunk node index outside the tree"))?;
        let mut before = 0;
        let mut start = 0;
        let mut size = span;
        while size > width {
            if start >= self.leaves {
                return Err(invalid("persisted chunk node is inside a collapsed empty subtree"));
            }
            size /= 2;
            if wanted >= start + size {
                let left_leaves = (self.leaves - start).min(size);
                before += subtree_records(left_leaves, size);
                start += size;
            }
        }
        let count = self.leaves.saturating_sub(start).min(size);
        let ordinal = before + subtree_records(count, size) - 1;
        if ordinal >= self.records {
            return Err(invalid("persisted chunk node offset outside the index"));
        }
        Ok(HEADER_BYTES as u64 + ordinal * RECORD_BYTES)
    }
}

/// Exact logical size of the canonical index. A caller can admit its own
/// staging/storage budget before opening a shard or creating an output.
pub fn chunk_index_storage_bytes(shard: ShardObject) -> io::Result<u64> {
    Ok(Layout::new(shard)?.bytes)
}


fn header(pin: ChunkIndexPin, layout: Layout) -> [u8; HEADER_BYTES] {
    let mut bytes = [0; HEADER_BYTES];
    bytes[..8].copy_from_slice(MAGIC);
    bytes[8..10].copy_from_slice(&VERSION.to_le_bytes());
    // Bytes 10..16 are reserved and must be zero.
    bytes[16..24].copy_from_slice(&(CHUNK_BYTES as u64).to_le_bytes());
    bytes[24..32].copy_from_slice(&pin.shard.len.to_le_bytes());
    bytes[32..64].copy_from_slice(&pin.shard.digest);
    bytes[64..96].copy_from_slice(&pin.root);
    bytes[96..104].copy_from_slice(&layout.records.to_le_bytes());
    bytes
}

/// Deterministic relative leaf for a caller-controlled immutable index store.
/// This names the exact shard and proof pin; it is not itself authentication.
pub fn chunk_index_leaf(pin: ChunkIndexPin) -> String {
    use std::fmt::Write as _;
    let mut name = String::with_capacity(155);
    for byte in pin.shard.digest { write!(&mut name, "{byte:02x}").unwrap(); }
    write!(&mut name, "-{}-", pin.shard.len).unwrap();
    for byte in pin.root { write!(&mut name, "{byte:02x}").unwrap(); }
    name.push_str(".chunks");
    name
}

/// One held index, admitted against a caller-supplied independent pin. Opens
/// neither sibling indexes nor a data shard. The index holds no decoded tree.
pub struct PersistedChunkIndex<R> {
    input: R,
    pin: ChunkIndexPin,
    layout: Layout,
}

impl<R: Read + Seek> PersistedChunkIndex<R> {
    /// Validate the exact header and physical byte length on this handle.
    /// Future records are untrusted until authenticated by the range reader.
    pub fn open(mut input: R, independent_pin: ChunkIndexPin) -> io::Result<Self> {
        let layout = Layout::new(independent_pin.shard)?;
        if input.seek(SeekFrom::End(0))? != layout.bytes {
            return Err(invalid("persisted chunk index has the wrong physical length"));
        }
        let mut first = [0; HEADER_BYTES];
        input.seek(SeekFrom::Start(0))?;
        input.read_exact(&mut first)?;
        if first != header(independent_pin, layout) {
            return Err(invalid("persisted chunk index header does not match the independent pin"));
        }
        Ok(Self { input, pin: independent_pin, layout })
    }

    pub fn pin(&self) -> ChunkIndexPin { self.pin }
    pub fn stored_bytes(&self) -> u64 { self.layout.bytes }
    /// Recover the exact handle, e.g. to seal a stage in the caller's store.
    pub fn into_inner(self) -> R { self.input }

    /// Read one authenticated shard range. The only proof I/O is one
    /// 32-byte record per requested sibling, after the existing budgets.
    /// No unverified bytes are returned and there is no whole-shard fallback.
    pub fn read_range<P: Read + Seek>(
        &mut self, offset: u64, len: u64, limits: ChunkReadLimits,
        open_shard: impl FnOnce(ShardObject) -> io::Result<P>,
    ) -> io::Result<AuthenticatedRange> {
        let pin = self.pin;
        read_authenticated_range(pin, offset, len, limits, open_shard,
            |index, out| self.fill_proof(index, out))
    }

    fn fill_proof(&mut self, index: u64, out: &mut [[u8; 32]]) -> io::Result<()> {
        if index >= self.layout.leaves || out.len() != usize::from(self.layout.height) {
            return Err(invalid("persisted chunk proof request outside the admitted geometry"));
        }
        for (level, record) in out.iter_mut().enumerate() {
            let node = ChunkNode { level: level as u8, index: (index >> level) ^ 1 };
            let at = self.layout.record(node)?;
            self.input.seek(SeekFrom::Start(at))?;
            self.input.read_exact(record)?;
        }
        Ok(())
    }
}

/// Encode the index into one freshly created, empty, privately held stage.
/// Never use an installed path here. The caller owns disposal of the stage on
/// failure and sealing of the returned handle; this makes no durability claim.
/// Writes append the tree's 32-byte postorder records, without sparse gaps or
/// full-tree buffering. Only an exact-length, SHA-checked shard with EOF can
/// finalize the header. The returned handle is readmitted with its own pin.
pub fn write_persisted_chunk_index<S: Read + Write + Seek>(
    shard: ShardObject, payload: impl Read, mut empty_stage: S,
) -> io::Result<PersistedChunkIndex<S>> {
    let layout = Layout::new(shard)?;
    if empty_stage.seek(SeekFrom::End(0))? != 0 {
        return Err(invalid("persisted chunk index stage must be empty"));
    }
    empty_stage.write_all(&[0; HEADER_BYTES])?;
    let mut count = 0;
    let pin = produce_chunk_index(shard, payload, |_, digest| {
        if count >= layout.records {
            return Err(invalid("persisted chunk index produced too many records"));
        }
        empty_stage.write_all(&digest)?;
        count += 1;
        Ok(())
    })?;
    if count != layout.records || empty_stage.seek(SeekFrom::End(0))? != layout.bytes {
        return Err(invalid("persisted chunk index production did not fill its geometry"));
    }
    empty_stage.seek(SeekFrom::Start(0))?;
    empty_stage.write_all(&header(pin, layout))?;
    empty_stage.flush()?;
    PersistedChunkIndex::open(empty_stage, pin)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::Cursor;

    #[test]
    fn persisted_geometry_matches_compact_postorder_without_gaps() {
        // Independent small reference walk (no payload or large allocation).
        fn walk(out: &mut Vec<ChunkNode>, level: u8, index: u64, leaves: u64) {
            if level != 0 && (index << level) < leaves {
                walk(out, level - 1, index * 2, leaves);
                walk(out, level - 1, index * 2 + 1, leaves);
            }
            out.push(ChunkNode { level, index });
        }
        for leaves in 0..=17 {
            let shard = ShardObject { len: leaves * CHUNK_BYTES as u64, digest: [0; 32] };
            let layout = Layout::new(shard).unwrap();
            let mut expected = Vec::new();
            walk(&mut expected, layout.height, 0, leaves);
            assert_eq!(layout.records as usize, expected.len());
            for (ordinal, node) in expected.iter().copied().enumerate() {
                assert_eq!(layout.record(node).unwrap(), HEADER_BYTES as u64 + ordinal as u64 * 32);
            }
        }
        let partial = Layout::new(ShardObject { len: 5 * CHUNK_BYTES as u64, digest: [0; 32] }).unwrap();
        assert!(partial.record(ChunkNode { level: 0, index: 6 }).is_err());
        assert!(partial.record(ChunkNode { level: 1, index: 3 }).is_ok());
        assert!(partial.record(ChunkNode { level: 1, index: u64::MAX }).is_err());
    }

    #[test]
    fn persisted_chunk_round_trip_refuses_wrong_header_geometry_and_records() {
        let mut payload = vec![7; 2 * CHUNK_BYTES + 3];
        payload[2 * CHUNK_BYTES..].copy_from_slice(b"end");
        let shard = ShardObject { len: payload.len() as u64, digest: Sha256::digest(&payload).into() };
        let index = write_persisted_chunk_index(shard, Cursor::new(payload.as_slice()), Cursor::new(Vec::new())).unwrap();
        let pin = index.pin();
        let bytes = index.into_inner().into_inner();
        let mut opened = PersistedChunkIndex::open(Cursor::new(bytes.as_slice()), pin).unwrap();
        assert_eq!(opened.stored_bytes(), HEADER_BYTES as u64 + 7 * 32);
        let limits = ChunkReadLimits { payload_bytes: CHUNK_BYTES as u64 + 3, proof_bytes: 128 };
        let start = 2 * CHUNK_BYTES as u64 - 1;
        assert_eq!(opened.read_range(start, 4, limits, |_| Ok(Cursor::new(payload.as_slice())))
            .unwrap().bytes.as_slice(), b"\x07end");
        for at in [0, 8, 10, 16, 24, 32, 64, 96] {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            assert!(PersistedChunkIndex::open(Cursor::new(bad), pin).is_err());
        }
        let mut wrong_pin = pin;
        wrong_pin.root[0] ^= 1;
        assert_ne!(chunk_index_leaf(pin), chunk_index_leaf(wrong_pin));
        assert!(PersistedChunkIndex::open(Cursor::new(bytes.as_slice()), wrong_pin).is_err());
        let mut oversized = bytes.clone();
        oversized.push(1);
        assert!(PersistedChunkIndex::open(Cursor::new(oversized), pin).is_err());
        assert!(PersistedChunkIndex::open(Cursor::new(&bytes[..bytes.len() - 1]), pin).is_err());
        let mut changed = bytes.clone();
        let index_layout = Layout::new(shard).unwrap();
        let record = index_layout.record(ChunkNode { level: 0, index: 0 }).unwrap() as usize;
        changed[record] ^= 1;
        let mut corrupt_record = PersistedChunkIndex::open(Cursor::new(changed), pin).unwrap();
        assert!(corrupt_record.read_range(start, 4, limits, |_| Ok(Cursor::new(payload.as_slice()))).is_err());
        assert!(write_persisted_chunk_index(shard, Cursor::new(payload.as_slice()), Cursor::new(vec![1])).is_err());

        // Errors can leave an owned stage, but its placeholder must never
        // become an admissible header, even if the emitted node count is exact.
        let tiny = b"end";
        let shard = ShardObject { len: tiny.len() as u64, digest: Sha256::digest(tiny).into() };
        let approved = write_persisted_chunk_index(shard, Cursor::new(tiny), Cursor::new(Vec::new()))
            .unwrap().pin();
        let failures = [
            ("wrong hash", &b"bad"[..], HEADER_BYTES + RECORD_BYTES as usize),
            ("truncated", &b"en"[..], HEADER_BYTES),
            ("trailing", &b"end!"[..], HEADER_BYTES + RECORD_BYTES as usize),
        ];
        for (case, payload, staged_len) in failures {
            let mut failed = Cursor::new(Vec::new());
            assert!(write_persisted_chunk_index(shard, Cursor::new(payload), &mut failed).is_err(), "{case}");
            assert_eq!(failed.get_ref().len(), staged_len, "{case} fixture");
            assert_eq!(&failed.get_ref()[..HEADER_BYTES], &[0; HEADER_BYTES], "{case}");
            assert!(PersistedChunkIndex::open(failed, approved).is_err(), "{case}");
        }
    }

    #[test]
    fn persisted_large_logical_proof_reads_only_header_and_selected_records() {
        use std::{cell::Cell, collections::BTreeMap};
        struct VirtualIndex<'a> {
            pos: u64, len: u64, first: [u8; HEADER_BYTES],
            proof: BTreeMap<u64, [u8; 32]>, touched: &'a Cell<usize>,
        }
        impl Seek for VirtualIndex<'_> {
            fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
                self.pos = match pos {
                    SeekFrom::End(0) => self.len,
                    SeekFrom::Start(at) => at,
                    _ => panic!("unexpected relative seek"),
                };
                Ok(self.pos)
            }
        }
        impl Read for VirtualIndex<'_> {
            fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
                let bytes: &[u8] = if self.pos == 0 { &self.first } else { &self.proof[&self.pos] };
                assert_eq!(dst.len(), bytes.len());
                dst.copy_from_slice(bytes);
                self.touched.set(self.touched.get() + dst.len());
                self.pos += dst.len() as u64;
                Ok(dst.len())
            }
        }

        let logical = 8u64 << 40;
        let shard = ShardObject { len: logical + 3, digest: [17; 32] };
        let layout = Layout::new(shard).unwrap();
        // This offset exceeds 32-bit on a virtual metadata tree. Only the
        // proof records for the requested leaf are represented in memory.
        assert!(layout.bytes > u64::from(u32::MAX));
        let pin = ChunkIndexPin { shard, root: [22; 32] };
        let last = layout.leaves - 1;
        let mut nodes = BTreeMap::new();
        let mut expected = [[0; 32]; super::super::MAX_HEIGHT];
        for level in 0..layout.height {
            let digest = [level + 1; 32];
            expected[usize::from(level)] = digest;
            let node = ChunkNode { level, index: (last >> level) ^ 1 };
            assert!(nodes.insert(layout.record(node).unwrap(), digest).is_none());
        }
        let touched = Cell::new(0);
        let source = VirtualIndex { pos: 0, len: layout.bytes, first: header(pin, layout), proof: nodes, touched: &touched };
        let mut reader = PersistedChunkIndex::open(source, pin).unwrap();
        assert_eq!(touched.get(), HEADER_BYTES);
        let mut actual = [[0; 32]; super::super::MAX_HEIGHT];
        let height = usize::from(layout.height);
        let no_open = |_| -> io::Result<Cursor<Vec<u8>>> { panic!("must not open shard"); };
        assert!(reader.read_range(logical, 1, ChunkReadLimits { payload_bytes: 3, proof_bytes: 0 }, no_open).is_err());
        assert_eq!(touched.get(), HEADER_BYTES);
        reader.fill_proof(last, &mut actual[..height]).unwrap();
        assert_eq!(actual[..height], expected[..height]);
        assert_eq!(touched.get(), HEADER_BYTES + height * 32);
    }
}
