//! Indexed range reads over project data shards, independent of Wang code archives.
//!
//! A caller supplies an ordered logical layout and already-open byte sources.
//! This module performs no path resolution, bundle parsing, or payload allocation.

pub mod catalog;
pub mod pack;

use std::io::{self, Read, Seek, SeekFrom};

/// One nonempty shard, starting at a byte offset in the logical project stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShardSpan {
    pub logical_start: u64,
    pub len: u64,
}

/// Sources are addressed by their ordinal in the validated index.
pub trait ShardSource {
    /// Fill the entire buffer from a byte offset relative to the chosen shard.
    fn read_exact_at(&mut self, shard: usize, offset: u64, dst: &mut [u8]) -> io::Result<()>;
}

/// The source slice can contain already-open files or any seekable readers.
/// This implementation changes the selected reader's cursor.
impl<R: Read + Seek> ShardSource for [R] {
    fn read_exact_at(&mut self, shard: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
        let reader = self.get_mut(shard).ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "project shard source is absent")
        })?;
        reader.seek(SeekFrom::Start(offset))?;
        reader.read_exact(dst)
    }
}

/// An immutable view of the contiguous, zero-based logical project stream.
///
/// Validation is linear in the shard count. Each read starts with a binary
/// search, then touches only the shards intersecting the requested range.
#[derive(Debug)]
pub struct ShardIndex<'a> {
    spans: &'a [ShardSpan],
    len: u64,
}

impl<'a> ShardIndex<'a> {
    /// Reject empty shards, gaps, overlaps, descending offsets, and overflow.
    /// An empty list represents an empty project stream.
    pub fn new(spans: &'a [ShardSpan]) -> io::Result<Self> {
        let mut len = 0u64;
        for span in spans {
            if span.len == 0 || span.logical_start != len {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "project shards must be nonempty, ordered, and contiguous from byte zero",
                ));
            }
            len = len.checked_add(span.len).ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "project shard end overflows u64",
                )
            })?;
        }
        Ok(Self { spans, len })
    }

    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Read exactly the caller's buffer length. Reuse a fixed-size buffer for
    /// streaming. Invalid logical ranges are rejected before any source reads;
    /// an I/O failure can leave the destination partly filled.
    pub fn read_exact_at<S: ShardSource + ?Sized>(
        &self,
        source: &mut S,
        offset: u64,
        mut dst: &mut [u8],
    ) -> io::Result<()> {
        let count = buffer_len(dst)?;
        let end = offset
            .checked_add(count)
            .ok_or_else(|| invalid_range("project read end overflows u64"))?;
        if end > self.len {
            return Err(invalid_range(
                "project read range is outside the indexed stream",
            ));
        }
        if dst.is_empty() {
            return Ok(());
        }

        // A nonempty, validated range starts within a shard. The immutable
        // index keeps this invariant for every subsequent crossed boundary.
        let first = self
            .spans
            .partition_point(|span| span.logical_start <= offset)
            .checked_sub(1)
            .ok_or_else(|| invalid_range("project read does not start in a shard"))?;
        let mut offset_in_shard = offset - self.spans[first].logical_start;
        for (shard, span) in self.spans.iter().enumerate().skip(first) {
            let chunk = (span.len - offset_in_shard).min(buffer_len(dst)?);
            let chunk = usize::try_from(chunk)
                .map_err(|_| invalid_range("project read chunk does not fit the caller buffer"))?;
            let (prefix, rest) = dst.split_at_mut(chunk);
            source.read_exact_at(shard, offset_in_shard, prefix)?;
            if rest.is_empty() {
                return Ok(());
            }
            dst = rest;
            offset_in_shard = 0;
        }
        Err(invalid_range("project read did not reach its indexed end"))
    }
}

fn invalid_range(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn buffer_len(dst: &[u8]) -> io::Result<u64> {
    u64::try_from(dst.len()).map_err(|_| invalid_range("project read buffer length exceeds u64"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    const ABOVE_32_BITS: u64 = 1u64 << 32;
    const TWO_TIB: u64 = 2u64 << 40;
    const FIRST_END: u64 = TWO_TIB + 36;

    #[derive(Default)]
    struct FakeSource {
        reads: Vec<(usize, u64, usize)>,
    }

    impl ShardSource for FakeSource {
        fn read_exact_at(&mut self, shard: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
            self.reads.push((shard, offset, dst.len()));
            let expected: &[u8] = match (shard, offset, dst.len()) {
                (0, 32, 2) => &[0xa1, 0xa2],
                (0, n, 2) if n == ABOVE_32_BITS + 32 => &[0xb1, 0xb2],
                (0, n, 2) if n == TWO_TIB + 32 => &[0xe1, 0xe2],
                (0, n, 2) if n == FIRST_END - 2 => &[0xc1, 0xc2],
                (1, 0, 2) => &[0xd1, 0xd2],
                _ => panic!("unexpected source read"),
            };
            dst.copy_from_slice(expected);
            Ok(())
        }
    }

    #[test]
    fn project_shards_keep_high_offsets_and_split_exactly_at_boundaries() {
        let spans = [
            ShardSpan {
                logical_start: 0,
                len: FIRST_END,
            },
            ShardSpan {
                logical_start: FIRST_END,
                len: 2,
            },
        ];
        let index = ShardIndex::new(&spans).unwrap();
        assert_eq!(index.len(), FIRST_END + 2);

        let mut source = FakeSource::default();
        let mut bytes = [0; 4];
        index
            .read_exact_at(&mut source, 32, &mut bytes[..2])
            .unwrap();
        assert_eq!(&bytes[..2], &[0xa1, 0xa2]);
        index
            .read_exact_at(&mut source, ABOVE_32_BITS + 32, &mut bytes[..2])
            .unwrap();
        assert_eq!(&bytes[..2], &[0xb1, 0xb2]);
        index
            .read_exact_at(&mut source, TWO_TIB + 32, &mut bytes[..2])
            .unwrap();
        assert_eq!(&bytes[..2], &[0xe1, 0xe2]);
        index
            .read_exact_at(&mut source, FIRST_END - 2, &mut bytes)
            .unwrap();
        assert_eq!(bytes, [0xc1, 0xc2, 0xd1, 0xd2]);
        assert_eq!(
            source.reads,
            [
                (0, 32, 2),
                (0, ABOVE_32_BITS + 32, 2),
                (0, TWO_TIB + 32, 2),
                (0, FIRST_END - 2, 2),
                (1, 0, 2),
            ]
        );
    }

    #[test]
    fn project_shards_reject_invalid_layout_and_range_before_io() {
        for spans in [
            [
                ShardSpan {
                    logical_start: 1,
                    len: 1,
                },
                ShardSpan {
                    logical_start: 2,
                    len: 1,
                },
            ],
            [
                ShardSpan {
                    logical_start: 0,
                    len: 2,
                },
                ShardSpan {
                    logical_start: 3,
                    len: 1,
                },
            ],
            [
                ShardSpan {
                    logical_start: 0,
                    len: 2,
                },
                ShardSpan {
                    logical_start: 1,
                    len: 1,
                },
            ],
            [
                ShardSpan {
                    logical_start: 0,
                    len: 0,
                },
                ShardSpan {
                    logical_start: 0,
                    len: 1,
                },
            ],
            [
                ShardSpan {
                    logical_start: 0,
                    len: u64::MAX,
                },
                ShardSpan {
                    logical_start: u64::MAX,
                    len: 1,
                },
            ],
        ] {
            assert_eq!(
                ShardIndex::new(&spans).unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }

        let mut source = FakeSource::default();
        let empty = ShardIndex::new(&[]).unwrap();
        assert!(empty.is_empty());
        empty.read_exact_at(&mut source, 0, &mut []).unwrap();
        assert!(empty.read_exact_at(&mut source, 1, &mut []).is_err());
        let spans = [ShardSpan {
            logical_start: 0,
            len: u64::MAX,
        }];
        let index = ShardIndex::new(&spans).unwrap();
        assert_eq!(index.len(), u64::MAX);
        index.read_exact_at(&mut source, u64::MAX, &mut []).unwrap();
        let mut bytes = [0x99; 2];
        let overflow = index
            .read_exact_at(&mut source, u64::MAX - 1, &mut bytes)
            .unwrap_err();
        assert_eq!(overflow.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(overflow.to_string(), "project read end overflows u64");

        let spans = [ShardSpan {
            logical_start: 0,
            len: 1,
        }];
        let index = ShardIndex::new(&spans).unwrap();
        let outside = index.read_exact_at(&mut source, 0, &mut bytes).unwrap_err();
        assert_eq!(outside.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            outside.to_string(),
            "project read range is outside the indexed stream"
        );
        assert_eq!(bytes, [0x99; 2]);
        assert!(source.reads.is_empty());
    }

    #[test]
    fn project_shards_seekable_sources_propagate_truncation() {
        let spans = [
            ShardSpan {
                logical_start: 0,
                len: 2,
            },
            ShardSpan {
                logical_start: 2,
                len: 2,
            },
        ];
        let index = ShardIndex::new(&spans).unwrap();
        let mut sources = [Cursor::new(&b"ab"[..]), Cursor::new(&b"cd"[..])];
        let mut bytes = [0; 3];
        index
            .read_exact_at(&mut sources[..], 1, &mut bytes)
            .unwrap();
        assert_eq!(&bytes, b"bcd");

        sources[1] = Cursor::new(&b"c"[..]);
        assert_eq!(
            index
                .read_exact_at(&mut sources[..], 1, &mut bytes)
                .unwrap_err()
                .kind(),
            io::ErrorKind::UnexpectedEof,
        );
        assert_eq!(
            index
                .read_exact_at(&mut sources[..1], 2, &mut bytes[..1])
                .unwrap_err()
                .kind(),
            io::ErrorKind::NotFound,
        );
    }
}
