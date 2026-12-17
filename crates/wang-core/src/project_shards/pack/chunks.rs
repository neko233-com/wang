//! Optional authenticated chunk primitives for ordinary immutable resource
//! shards. Does not alter the legacy receipt, shard, or full-hash reader.

use super::{ShardObject, MAX_SHA256_MESSAGE_BYTES};
use sha2::{Digest, Sha256};
use std::io::{self, Read, Seek, SeekFrom};

pub mod persisted;

/// V1 chunk geometry is fixed, not input to the parser.
pub const CHUNK_BYTES: usize = 64 * 1024;
pub const MAX_RANGE_BYTES: u64 = 1024 * 1024;
const MAX_HEIGHT: usize = 63;
type Sha = [u8; 32];

/// This pin must come from independently admitted metadata. An untrusted
/// proof provider must not decide the expected root or shard identity.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChunkIndexPin {
    pub shard: ShardObject,
    pub root: [u8; 32],
}

/// Coordinate in the V1 binary tree. Level zero is the leaf level.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct ChunkNode {
    pub level: u8,
    pub index: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChunkReadLimits {
    pub payload_bytes: u64,
    /// Raw sibling digest bytes, excluding any transport/codec overhead.
    pub proof_bytes: u64,
}

#[derive(Debug, Eq, PartialEq)]
pub struct AuthenticatedRange {
    pub bytes: Vec<u8>,
    pub verified_payload_bytes: u64,
    pub verified_proof_bytes: u64,
}

fn invalid(why: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

fn hash(tag: u8, fields: &[&[u8]]) -> Sha {
    let mut h = Sha256::new();
    h.update(b"wang-ordinary-resource-chunk-index/v1");
    h.update([tag]);
    for field in fields { h.update(*field); }
    h.finalize().into()
}

fn leaf(index: u64, bytes: &[u8]) -> Sha {
    hash(0, &[&index.to_le_bytes(), &(bytes.len() as u64).to_le_bytes(), bytes])
}

fn branch(level: u8, left: &Sha, right: &Sha) -> Sha {
    hash(1, &[&[level], left, right])
}

fn empty_leaf() -> Sha { hash(2, &[]) }

fn root_for(shard: ShardObject, top: &Sha) -> Sha {
    hash(3, &[&shard.len.to_le_bytes(), &shard.digest,
        &(CHUNK_BYTES as u64).to_le_bytes(), top])
}

fn geometry(shard: ShardObject) -> io::Result<(u64, usize)> {
    if shard.len > MAX_SHA256_MESSAGE_BYTES {
        return Err(invalid("chunk index shard length exceeds SHA-256 format limit"));
    }
    let leaves = shard.len.div_ceil(CHUNK_BYTES as u64);
    let height = leaves.max(1).next_power_of_two().trailing_zeros() as usize;
    if height >= MAX_HEIGHT {
        return Err(invalid("chunk index exceeds supported proof height"));
    }
    Ok((leaves, height))
}

fn push_node(
    stack: &mut [Option<Sha>; MAX_HEIGHT], mut node: ChunkNode, mut digest: Sha,
    emit: &mut impl FnMut(ChunkNode, [u8; 32]) -> io::Result<()>,
) -> io::Result<()> {
    loop {
        emit(node, digest)?;
        let slot = stack.get_mut(node.level as usize)
            .ok_or_else(|| invalid("chunk index escaped its bounded tree"))?;
        if node.index % 2 == 0 {
            if slot.is_some() {
                return Err(invalid("chunk index node order is inconsistent"));
            }
            *slot = Some(digest);
            return Ok(());
        }
        let left = slot.take().ok_or_else(|| invalid("chunk index is missing a left node"))?;
        node = ChunkNode { level: node.level + 1, index: node.index / 2 };
        digest = branch(node.level, &left, &digest);
    }
}

/// Build an index in one sequential pass over the exact shard, checking its
/// full length, digest and physical EOF. Emit complete nodes to a caller-owned
/// private stage with constant working memory (one chunk and a depth stack).
/// The caller must discard that stage on any failure; only the returned pin
/// can authorize its subsequent use. No root, hook, or publication is written
/// by this function. Missing tail subtrees are represented by single nodes.
pub fn produce_chunk_index(
    shard: ShardObject, mut payload: impl Read,
    mut emit: impl FnMut(ChunkNode, [u8; 32]) -> io::Result<()>,
) -> io::Result<ChunkIndexPin> {
    let (leaves, height) = geometry(shard)?;
    let mut content = Sha256::new();
    let mut stack = [None; MAX_HEIGHT];
    if leaves != 0 {
        let mut scratch = vec![0; CHUNK_BYTES];
        let mut remaining = shard.len;
        for index in 0..leaves {
            let count = remaining.min(CHUNK_BYTES as u64) as usize;
            let bytes = &mut scratch[..count];
            payload.read_exact(bytes)?;
            content.update(&*bytes);
            push_node(&mut stack, ChunkNode { level: 0, index }, leaf(index, bytes), &mut emit)?;
            remaining -= count as u64;
        }
    }
    let actual: Sha = content.finalize().into();
    let mut extra = [0; 1];
    loop {
        match payload.read(&mut extra) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
            Ok(0) if actual == shard.digest => break,
            Ok(_) => return Err(invalid("chunk producer input differs from the pinned shard")),
        }
    }
    if leaves == 0 {
        let empty = empty_leaf();
        emit(ChunkNode { level: 0, index: 0 }, empty)?;
        return Ok(ChunkIndexPin { shard, root: root_for(shard, &empty) });
    }
    let mut index = leaves;
    let mut empty = empty_leaf();
    let mut empty_level = 0;
    let padded = 1u64 << height;
    while index < padded {
        let level = index.trailing_zeros() as u8;
        while empty_level < level {
            empty_level += 1;
            empty = branch(empty_level, &empty, &empty);
        }
        push_node(&mut stack, ChunkNode { level, index: index >> level }, empty, &mut emit)?;
        index += 1u64 << level;
    }
    let top = stack[height].take().ok_or_else(|| invalid("chunk index root missing"))?;
    if stack.iter().any(Option::is_some) {
        return Err(invalid("chunk index contains an unfinished subtree"));
    }
    Ok(ChunkIndexPin { shard, root: root_for(shard, &top) })
}

fn fold(index: u64, mut digest: Sha, proof: &[Sha]) -> Sha {
    for (i, sibling) in proof.iter().enumerate() {
        let level = (i + 1) as u8;
        digest = if (index >> i) & 1 == 0 {
            branch(level, &digest, sibling)
        } else {
            branch(level, sibling, &digest)
        };
    }
    digest
}

fn read_geometry(shard: ShardObject, offset: u64, length: u64) -> io::Result<(u64, usize)> {
    let (_, height) = geometry(shard)?;
    let end = offset.checked_add(length).filter(|end| *end <= shard.len)
        .ok_or_else(|| invalid("chunk range is outside the shard"))?;
    if length > MAX_RANGE_BYTES { return Err(invalid("chunk range exceeds the output limit")); }
    Ok((end, height))
}

fn range_charge(shard: ShardObject, offset: u64, end: u64, height: usize) -> (u64, u64) {
    if end == offset { return (0, 0); }
    let chunk = CHUNK_BYTES as u64;
    let first = offset / chunk;
    let last = (end - 1) / chunk;
    let stop = ((last + 1) * chunk).min(shard.len);
    (stop - first * chunk, (last - first + 1) * (height as u64) * 32)
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(super) fn chunk_range_cost(shard: ShardObject, offset: u64, length: u64) -> io::Result<(u64, u64)> {
    let (end, height) = read_geometry(shard, offset, length)?;
    Ok(range_charge(shard, offset, end, height))
}

/// Read only the touched chunks, without a whole-shard fallback. Refuse
/// overflow, oversize ranges and either exceeded budget before opening the
/// payload or requesting a proof. The provider supplies one sibling per level
/// in leaf-to-root order, writing into the supplied fixed slice. For level
/// i (zero-based), request node (i, (chunk_index >> i) ^ 1).
///
/// Both content and metadata can come from ordinary positional I/O. The open
/// callback must select the exact named shard in the caller's store; this
/// function authenticates the returned bytes against the pre-admitted pin,
/// not the store/path. No data is returned until all requested chunks verify.
pub fn read_authenticated_range<R: Read + Seek>(
    pin: ChunkIndexPin, offset: u64, length: u64, limits: ChunkReadLimits,
    open: impl FnOnce(ShardObject) -> io::Result<R>,
    mut proof_for: impl FnMut(u64, &mut [[u8; 32]]) -> io::Result<()>,
) -> io::Result<AuthenticatedRange> {
    let (end, height) = read_geometry(pin.shard, offset, length)?;
    if length == 0 {
        return Ok(AuthenticatedRange {
            bytes: Vec::new(), verified_payload_bytes: 0, verified_proof_bytes: 0,
        });
    }
    let chunk = CHUNK_BYTES as u64;
    let first = offset / chunk;
    let last = (end - 1) / chunk;
    let (payload_bytes, proof_bytes) = range_charge(pin.shard, offset, end, height);
    if payload_bytes > limits.payload_bytes || proof_bytes > limits.proof_bytes {
        return Err(invalid("chunk range exceeds a verification budget"));
    }
    let mut reader = open(pin.shard)?;
    let mut scratch = vec![0; CHUNK_BYTES];
    let mut proof = [[0; 32]; MAX_HEIGHT];
    let mut bytes = Vec::with_capacity(length as usize);
    reader.seek(SeekFrom::Start(first * chunk))?;
    for index in first..=last {
        let start = index * chunk;
        let count = (pin.shard.len - start).min(chunk);
        let data = &mut scratch[..count as usize];
        let siblings = &mut proof[..height];
        siblings.fill([0; 32]);
        proof_for(index, siblings)?;
        reader.read_exact(data)?;
        let top = fold(index, leaf(index, data), siblings);
        if root_for(pin.shard, &top) != pin.root {
            return Err(invalid("chunk bytes or proof did not match the independent pin"));
        }
        let left = offset.saturating_sub(start) as usize;
        let right = (end - start).min(count) as usize;
        bytes.extend_from_slice(&data[left..right]);
    }
    Ok(AuthenticatedRange { bytes, verified_payload_bytes: payload_bytes, verified_proof_bytes: proof_bytes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::Cell, collections::BTreeMap, io::Cursor};

    #[test]
    fn tiny_chunk_producer_and_reader_match_exact_ranges_and_refuse_mutation() {
        let mut payload = vec![9; CHUNK_BYTES * 2 + 3];
        payload[CHUNK_BYTES * 2..].copy_from_slice(b"end");
        let shard = ShardObject { len: payload.len() as u64, digest: Sha256::digest(&payload).into() };
        let mut index = BTreeMap::new();
        let pin = produce_chunk_index(shard, Cursor::new(&payload), |node, digest| {
            assert!(index.insert(node, digest).is_none());
            Ok(())
        }).unwrap();
        let proof = |chunk, out: &mut [Sha]| {
            for (level, digest) in out.iter_mut().enumerate() {
                *digest = index[&ChunkNode { level: level as u8, index: (chunk >> level) ^ 1 }];
            }
            Ok(())
        };
        let limits = ChunkReadLimits { payload_bytes: CHUNK_BYTES as u64 + 3, proof_bytes: 128 };
        let offset = CHUNK_BYTES as u64 * 2 - 1;
        let result = read_authenticated_range(pin, offset, 4, limits, |_| Ok(Cursor::new(&payload)), proof).unwrap();
        assert_eq!(result.bytes.as_slice(), b"\tend");
        assert_eq!(result.verified_payload_bytes, CHUNK_BYTES as u64 + 3);
        assert_eq!(result.verified_proof_bytes, 128);
        let mut wrong_data = payload.clone();
        wrong_data[CHUNK_BYTES * 2] ^= 1; // second chunk fails; no partial result
        assert!(read_authenticated_range(pin, offset, 4, limits,
            |_| Ok(Cursor::new(&wrong_data)), proof).is_err());
        assert!(read_authenticated_range(pin, offset, 4, limits, |_| Ok(Cursor::new(&payload)),
            |chunk, out| proof(chunk ^ 1, out)).is_err());
        let mut wrong_shard = pin;
        wrong_shard.shard.digest[0] ^= 1;
        assert!(read_authenticated_range(wrong_shard, offset, 4, limits,
            |_| Ok(Cursor::new(&payload)), proof).is_err());
        assert!(produce_chunk_index(shard, Cursor::new(&payload[..payload.len() - 1]), |_, _| Ok(())).is_err());
        assert!(produce_chunk_index(shard, Cursor::new(&wrong_data), |_, _| Ok(())).is_err());
        let mut extra = payload;
        extra.push(3);
        assert!(produce_chunk_index(shard, Cursor::new(extra), |_, _| Ok(())).is_err());
    }

    /// One real final chunk with virtual earlier bytes. A synthetic pin
    /// authenticates the final chunk against opaque, deterministic siblings;
    /// this does not simulate hashing the rest of the large file.
    struct VirtualTail { at: u64, len: u64, touched: usize, seeks: usize }

    impl Seek for VirtualTail {
        fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
            let SeekFrom::Start(at) = pos else { panic!("only absolute seek"); };
            assert_eq!(at, self.len - 3);
            self.at = at;
            self.seeks += 1;
            Ok(at)
        }
    }

    impl Read for VirtualTail {
        fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
            assert!(self.at >= self.len - 3);
            let tail = &b"end"[usize::try_from(self.at - (self.len - 3)).unwrap()..];
            let count = dst.len().min(tail.len());
            dst[..count].copy_from_slice(&tail[..count]);
            self.at += count as u64;
            self.touched += count;
            Ok(count)
        }
    }

    #[test]
    fn virtual_offsets_check_only_three_bytes_and_admit_budgets_before_open() {
        for offset in [2u64 << 30, 4u64 << 30, 2u64 << 40] {
            let shard = ShardObject { len: offset + 3, digest: [73; 32] };
            let (leaves, height) = geometry(shard).unwrap();
            let index = leaves - 1;
            let siblings = [[5; 32]; MAX_HEIGHT];
            let top = fold(index, leaf(index, b"end"), &siblings[..height]);
            let pin = ChunkIndexPin { shard, root: root_for(shard, &top) };
            let mut source = VirtualTail { at: 0, len: shard.len, touched: 0, seeks: 0 };
            let opens = Cell::new(0);
            let proofs = Cell::new(0);
            let proof = |selected, out: &mut [Sha]| {
                assert_eq!(index, selected);
                proofs.set(proofs.get() + 1);
                out.copy_from_slice(&siblings[..height]);
                Ok(())
            };
            let limit = ChunkReadLimits { payload_bytes: 3, proof_bytes: height as u64 * 32 };
            let refused = ChunkReadLimits { proof_bytes: limit.proof_bytes - 1, ..limit };
            let no_open = |_| -> io::Result<Cursor<Vec<u8>>> { panic!("no payload open"); };
            assert!(read_authenticated_range(pin, offset + 1, 1, refused, no_open, proof).is_err());
            let refused = ChunkReadLimits { payload_bytes: 2, ..limit };
            assert!(read_authenticated_range(pin, offset, 1, refused, no_open, proof).is_err());
            assert!(read_authenticated_range(pin, u64::MAX, 1, limit, no_open, proof).is_err());
            assert!(read_authenticated_range(pin, shard.len, 1, limit, no_open, proof).is_err());
            assert!(read_authenticated_range(pin, 0, MAX_RANGE_BYTES + 1, limit, no_open, proof).is_err());
            assert!(read_authenticated_range(pin, shard.len, 0, limit, no_open, proof).unwrap().bytes.is_empty());
            assert_eq!(proofs.get(), 0);
            let result = read_authenticated_range(pin, offset + 1, 1, limit, |selected| {
                assert_eq!(selected, shard);
                opens.set(opens.get() + 1);
                Ok(&mut source)
            }, proof).unwrap();
            assert_eq!(result.bytes.as_slice(), b"n");
            assert_eq!(result.verified_payload_bytes, 3);
            assert_eq!(result.verified_proof_bytes, limit.proof_bytes);
            assert_eq!((opens.get(), proofs.get(), source.seeks, source.touched), (1, 1, 1, 3));
        }
    }
}
