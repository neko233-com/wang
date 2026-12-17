//! One bounded, digest-pinned resource catalog page for a project shard window.
//!
//! The caller chooses and pins a page for its project; this is not a catalog
//! root, page discovery, payload authentication, or a publication protocol.
//! The supplied shard source must belong to the same pinned resource snapshot.
//!
//! V1 wire layout: magic, u8 namespace byte count, namespace bytes, u64
//! absolute window start, u32 first shard ordinal, u16 span count, u16 asset
//! count, one u64 nonzero length per span, then sorted records of
//! (16-byte stable asset ID, u64 absolute start, u64 length). Integers are LE.

mod root;
pub use root::{CatalogPageCache, CatalogRoot, MAX_CATALOG_ROOT_BYTES};

use super::{buffer_len, invalid_range, ShardIndex, ShardSource, ShardSpan};
use crate::manifest::Project;
use sha2::{Digest, Sha256};
use std::io;

const MAGIC: &[u8] = b"WANGASSET\x01";

const MAX_SPANS: usize = 256;
const MAX_ASSETS: usize = 1024;
/// The v1 page byte limit. Bound external reads to this limit plus one before decoding.
pub const MAX_CATALOG_PAGE_BYTES: usize = 64 * 1024;

/// An opaque asset key supplied by the project's content pipeline.
pub type AssetId = [u8; 16];

#[derive(Debug)]
struct Asset {
    id: AssetId,
    start: u64,
    len: u64,
}

/// Validated metadata for one resource window; never owns asset bytes.
#[derive(Debug)]
pub struct CatalogPage {
    base: u64,
    first_shard: usize,
    spans: Vec<ShardSpan>,
    assets: Vec<Asset>,
}

impl CatalogPage {
    /// Open a page using an explicit stable project identity, not its filesystem path,
    /// manifest display name or version. The digest is independent caller authority.
    pub fn open_for_project(
        project: &Project,
        expected_digest: [u8; 32],
        metadata: &[u8],
    ) -> io::Result<Self> {
        let namespace = project
            .manifest
            .package
            .stable_id
            .as_deref()
            .ok_or_else(|| invalid_range("resource catalog requires a stable project namespace"))?;
        Self::open(namespace, expected_digest, metadata)
    }

    /// Open a page against an independently pinned namespace and SHA-256 digest.
    pub fn open(namespace: &str, expected_digest: [u8; 32], metadata: &[u8]) -> io::Result<Self> {
        if !crate::hot_schema::valid_id(namespace) {
            return Err(invalid_range("invalid stable resource namespace"));
        }
        if metadata.len() > MAX_CATALOG_PAGE_BYTES {
            return Err(bad_page("resource catalog page above byte limit"));
        }
        let actual: [u8; 32] = Sha256::digest(metadata).into();
        if actual != expected_digest {
            return Err(bad_page("resource catalog page digest mismatch"));
        }
        let mut cursor = metadata
            .strip_prefix(MAGIC)
            .ok_or_else(|| bad_page("unknown resource catalog page format"))?;
        let ns_len = usize::from(take::<1>(&mut cursor)?[0]);
        let (encoded_ns, rest) = cursor
            .split_at_checked(ns_len)
            .ok_or_else(|| bad_page("truncated resource namespace"))?;
        if encoded_ns != namespace.as_bytes() {
            return Err(bad_page("resource catalog namespace mismatch"));
        }
        cursor = rest;
        let base = u64::from_le_bytes(take(&mut cursor)?);
        let first_ordinal = u32::from_le_bytes(take(&mut cursor)?);
        let first_shard = usize::try_from(first_ordinal)
            .map_err(|_| bad_page("resource shard ordinal cannot fit the source"))?;
        let span_count = usize::from(u16::from_le_bytes(take(&mut cursor)?));
        let asset_count = usize::from(u16::from_le_bytes(take(&mut cursor)?));
        if span_count > MAX_SPANS
            || asset_count > MAX_ASSETS
            || cursor.len() != span_count * 8 + asset_count * 32
            || span_count
                .checked_sub(1)
                .is_some_and(|last| first_ordinal.checked_add(last as u32).is_none())
        {
            return Err(bad_page("invalid resource catalog record counts"));
        }

        let mut spans = Vec::with_capacity(span_count);
        let mut extent = 0u64;
        for _ in 0..span_count {
            let len = u64::from_le_bytes(take(&mut cursor)?);
            spans.push(ShardSpan {
                logical_start: extent,
                len,
            });
            extent = extent
                .checked_add(len)
                .ok_or_else(|| bad_page("resource span end overflows"))?;
        }
        let window = ShardIndex::new(&spans)?;
        let window_end = base
            .checked_add(window.len())
            .ok_or_else(|| bad_page("resource window end overflows"))?;

        let mut assets: Vec<Asset> = Vec::with_capacity(asset_count);
        for _ in 0..asset_count {
            let id = take(&mut cursor)?;
            let start = u64::from_le_bytes(take(&mut cursor)?);
            let len = u64::from_le_bytes(take(&mut cursor)?);
            let end = start
                .checked_add(len)
                .ok_or_else(|| bad_page("resource asset end overflows"))?;
            if start < base || end > window_end || assets.last().is_some_and(|last| last.id >= id) {
                return Err(bad_page(
                    "unordered, duplicated or out-of-window resource asset",
                ));
            }
            assets.push(Asset {
                id,
                start: start - base,
                len,
            });
        }
        Ok(Self {
            base,
            first_shard,
            spans,
            assets,
        })
    }

    /// Absolute logical start of the validated window, for page selection/diagnostics.
    pub fn logical_start(&self) -> u64 {
        self.base
    }

    /// Read a portion of a known resource into caller-owned storage. Validation
    /// finishes before payload I/O; a source failure can partially fill the buffer.
    pub fn read_asset_at<S: ShardSource + ?Sized>(
        &self,
        id: AssetId,
        relative: u64,
        dst: &mut [u8],
        source: &mut S,
    ) -> io::Result<()> {
        let offset = self.checked_asset_offset(id, relative, buffer_len(dst)?)?;
        let mut source = OrdinalSource {
            source,
            first: self.first_shard,
        };
        ShardIndex::new(&self.spans)?.read_exact_at(&mut source, offset, dst)
    }

    /// Resolve a range in the writer's one-shard page layout without a payload callback.
    fn single_shard_range(&self, id: AssetId, relative: u64, length: u64) -> io::Result<Option<(usize, u64)>> {
        let offset = self.checked_asset_offset(id, relative, length)?;
        if length == 0 {
            return Ok(None);
        }
        if self.spans.len() != 1 {
            return Err(bad_page("resource stream requires one shard per selected page"));
        }
        Ok(Some((self.first_shard, offset)))
    }

    fn checked_asset_offset(&self, id: AssetId, relative: u64, length: u64) -> io::Result<u64> {
        let slot = self
            .assets
            .binary_search_by_key(&id, |asset| asset.id)
            .map_err(|_| io::Error::new(io::ErrorKind::NotFound, "unknown resource asset ID"))?;
        let asset = &self.assets[slot];
        let end = relative
            .checked_add(length)
            .ok_or_else(|| invalid_range("resource asset read end overflows"))?;
        if end > asset.len {
            return Err(invalid_range(
                "resource read range is outside the indexed asset",
            ));
        }
        asset.start
            .checked_add(relative)
            .ok_or_else(|| invalid_range("resource read offset overflows"))
    }
}

struct OrdinalSource<'a, S: ?Sized> {
    source: &'a mut S,
    first: usize,
}

impl<S: ShardSource + ?Sized> ShardSource for OrdinalSource<'_, S> {
    fn read_exact_at(&mut self, shard: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
        let ordinal = self
            .first
            .checked_add(shard)
            .ok_or_else(|| invalid_range("resource ordinal overflows"))?;
        self.source.read_exact_at(ordinal, offset, dst)
    }
}

fn take<const N: usize>(cursor: &mut &[u8]) -> io::Result<[u8; N]> {
    let (head, rest) = cursor
        .split_at_checked(N)
        .ok_or_else(|| bad_page("truncated resource page"))?;
    *cursor = rest;
    Ok(head.try_into().expect("fixed checked field width"))
}

fn bad_page(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

pub(super) use root::encode_pack_root;

/// The writer emits at most one contiguous physical shard per page. Asset
/// offsets are absolute in this snapshot and checked against its prefix sum.
pub(super) fn encode_pack_catalog(
    namespace: &str,
    base: u64,
    ordinal: u32,
    shard_len: u64,
    rows: impl ExactSizeIterator<Item = (AssetId, u64, u64)>,
) -> io::Result<Vec<u8>> {
    let namespace_len = u8::try_from(namespace.len()).map_err(|_| bad_page("oversized resource namespace"))?;
    let asset_count = rows.len();
    if shard_len == 0 || asset_count == 0 || asset_count > MAX_ASSETS {
        return Err(bad_page("invalid output resource page counts"));
    }
    let mut page = MAGIC.to_vec();
    page.push(namespace_len);
    page.extend_from_slice(namespace.as_bytes());
    page.extend_from_slice(&base.to_le_bytes());
    page.extend_from_slice(&ordinal.to_le_bytes());
    page.extend_from_slice(&1u16.to_le_bytes());
    page.extend_from_slice(&(asset_count as u16).to_le_bytes());
    page.extend_from_slice(&shard_len.to_le_bytes());
    for (id, start, len) in rows {
        page.extend_from_slice(&id);
        page.extend_from_slice(&start.to_le_bytes());
        page.extend_from_slice(&len.to_le_bytes());
    }
    Ok(page)
}

/// Encode the new striped receipt's one canonical V1 page. Existing pack
/// page writers still emit one span and keep their byte layout unchanged.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(super) fn encode_striped_asset_page(namespace: &str, asset: AssetId, stripes: &[u64]) -> io::Result<Vec<u8>> {
    if !crate::hot_schema::valid_id(namespace) || stripes.is_empty() || stripes.len() > MAX_SPANS {
        return Err(bad_page("invalid striped resource page shape"));
    }
    let ns_len = u8::try_from(namespace.len()).map_err(|_| bad_page("oversized resource namespace"))?;
    let total = stripes.iter().try_fold(0u64, |sum, &length| {
        if length == 0 { return Err(bad_page("empty resource stripe")); }
        sum.checked_add(length).ok_or_else(|| bad_page("striped resource window overflow"))
    })?;
    let mut page = MAGIC.to_vec();
    page.push(ns_len);
    page.extend_from_slice(namespace.as_bytes());
    page.extend_from_slice(&0u64.to_le_bytes()); // relative stream base
    page.extend_from_slice(&0u32.to_le_bytes()); // first local ordinal
    page.extend_from_slice(&(stripes.len() as u16).to_le_bytes());
    page.extend_from_slice(&1u16.to_le_bytes()); // one asset
    for length in stripes { page.extend_from_slice(&length.to_le_bytes()); }
    page.extend_from_slice(&asset);
    page.extend_from_slice(&0u64.to_le_bytes());
    page.extend_from_slice(&total.to_le_bytes());
    Ok(page)
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl CatalogPage {
    /// Resolve a checked range to ordered physical ordinals without opening data.
    pub(super) fn striped_asset_segments(&self, asset: AssetId, relative: u64, length: u64)
        -> io::Result<Vec<(usize, u64, u64)>>
    {
        let mut offset = self.checked_asset_offset(asset, relative, length)?;
        let mut remaining = length;
        let mut result = Vec::new();
        for (ordinal, span) in self.spans.iter().enumerate() {
            if remaining == 0 { break; }
            let end = span.logical_start.checked_add(span.len)
                .ok_or_else(|| bad_page("resource stripe endpoint overflow"))?;
            if offset >= end { continue; }
            let within = offset.checked_sub(span.logical_start).ok_or_else(|| bad_page("resource stripe gap"))?;
            let count = remaining.min(span.len - within);
            let ordinal = self.first_shard.checked_add(ordinal).ok_or_else(|| bad_page("resource ordinal overflow"))?;
            result.push((ordinal, within, count));
            offset += count; // bounded by the already validated asset extent
            remaining -= count;
        }
        if remaining != 0 { return Err(bad_page("resource range did not reach the checked stripe endpoint")); }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;
    use std::path::PathBuf;

    const NS: &str = "studio.game";
    const GIB4: u64 = 4 * 1024 * 1024 * 1024;
    const TIB2: u64 = 2 * 1024 * 1024 * 1024 * 1024;

    fn wire(base: u64, first: u32, spans: &[u64], assets: &[(AssetId, u64, u64)]) -> Vec<u8> {
        let mut page = MAGIC.to_vec();
        page.push(NS.len() as u8);
        page.extend_from_slice(NS.as_bytes());
        page.extend_from_slice(&base.to_le_bytes());
        page.extend_from_slice(&first.to_le_bytes());
        page.extend_from_slice(&(spans.len() as u16).to_le_bytes());
        page.extend_from_slice(&(assets.len() as u16).to_le_bytes());
        for span in spans {
            page.extend_from_slice(&span.to_le_bytes());
        }
        for (id, start, len) in assets {
            page.extend_from_slice(id);
            page.extend_from_slice(&start.to_le_bytes());
            page.extend_from_slice(&len.to_le_bytes());
        }
        page
    }

    fn digest(bytes: &[u8]) -> [u8; 32] {
        Sha256::digest(bytes).into()
    }

    #[derive(Default)]
    struct VirtualSource(Vec<(usize, u64, usize)>);

    impl ShardSource for VirtualSource {
        fn read_exact_at(&mut self, shard: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
            self.0.push((shard, offset, dst.len()));
            let bytes: &[u8] = match (shard, offset, dst.len()) {
                (5, 32, 2) => b"lo",
                (5, x, 2) if x == GIB4 + 32 => b"hi",
                (19, 32, 2) => b"tb",
                (20, 0, 2) => b"!!",
                _ => panic!("unexpected virtual resource read"),
            };
            dst.copy_from_slice(bytes);
            Ok(())
        }
    }

    #[test]
    fn pinned_catalog_rebases_and_reads_high_offsets_across_real_shard_mapper() {
        let mut manifest = Manifest::synthetic("mutable-display-name", "main.wang");
        manifest.package.stable_id = Some(NS.to_owned());
        let project = Project {
            root: PathBuf::new(),
            entry: PathBuf::new(),
            manifest,
            single_file: false,
        };
        let page = wire(
            0,
            5,
            &[GIB4 + 34],
            &[([1; 16], 32, 2), ([2; 16], GIB4 + 32, 2)],
        );
        let early = CatalogPage::open_for_project(&project, digest(&page), &page).unwrap();
        let mut source = VirtualSource::default();
        let mut bytes = [0; 4];
        early
            .read_asset_at([1; 16], 0, &mut bytes[..2], &mut source)
            .unwrap();
        assert_eq!(&bytes[..2], b"lo");
        early
            .read_asset_at([2; 16], 0, &mut bytes[..2], &mut source)
            .unwrap();
        assert_eq!(&bytes[..2], b"hi");
        let page = wire(TIB2, 19, &[34, 2], &[([3; 16], TIB2 + 32, 4)]);
        let late = CatalogPage::open_for_project(&project, digest(&page), &page).unwrap();
        assert_eq!(late.logical_start(), TIB2);
        late.read_asset_at([3; 16], 0, &mut bytes, &mut source)
            .unwrap();
        assert_eq!(&bytes, b"tb!!");
        assert_eq!(
            source.0,
            [(5, 32, 2), (5, GIB4 + 32, 2), (19, 32, 2), (20, 0, 2)]
        );
    }

    #[test]
    fn pinned_catalog_refuses_wrong_metadata_and_invalid_asset_reads_before_io() {
        let page = wire(
            TIB2,
            19,
            &[34, 2],
            &[([3; 16], TIB2 + 32, 4), ([4; 16], TIB2 + 36, 0)],
        );
        let stamp = digest(&page);
        let mut changed = page.clone();
        *changed.last_mut().unwrap() ^= 1;
        assert!(CatalogPage::open(NS, stamp, &changed).is_err());
        assert!(CatalogPage::open("other.game", stamp, &page).is_err());
        assert!(
            CatalogPage::open(NS, digest(&page[..page.len() - 1]), &page[..page.len() - 1])
                .is_err()
        );
        for invalid in [
            wire(u64::MAX - 1, 0, &[2], &[]),
            wire(u64::MAX - 4, 0, &[4], &[([1; 16], u64::MAX - 1, 3)]),
            wire(0, 0, &[3], &[([1; 16], 2, 2)]),
            wire(0, 0, &[1], &[([1; 16], 0, 1), ([1; 16], 0, 1)]),
            wire(0, 0, &[0], &[]),
            wire(0, u32::MAX, &[1, 1], &[]),
            wire(0, 0, &[1; MAX_SPANS + 1], &[]),
        ] {
            assert!(CatalogPage::open(NS, digest(&invalid), &invalid).is_err());
        }
        let catalog = CatalogPage::open(NS, stamp, &page).unwrap();
        let mut source = VirtualSource::default();
        catalog
            .read_asset_at([3; 16], 4, &mut [], &mut source)
            .unwrap();
        catalog
            .read_asset_at([4; 16], 0, &mut [], &mut source)
            .unwrap();
        let mut untouched = [0x55];
        for (id, relative) in [([3; 16], 4), ([3; 16], u64::MAX), ([0; 16], 0)] {
            assert!(catalog
                .read_asset_at(id, relative, &mut untouched, &mut source)
                .is_err());
        }
        assert_eq!(untouched, [0x55]);
        assert!(source.0.is_empty());
    }
}
