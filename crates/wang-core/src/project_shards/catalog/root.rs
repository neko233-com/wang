//! A bounded, independently pinned directory of immutable catalog pages.
//!
//! The root is selected and pinned by the caller. This format neither installs a
//! root nor authenticates shard payload bytes. All pages and the shard source
//! must belong to the corresponding immutable resource snapshot.
//!
//! V1: magic, u8 namespace length, namespace bytes, LE u16 entry count, then
//! records of (inclusive first asset ID, inclusive last asset ID, page SHA-256).
//! Each range must match its page's extrema; IDs between them may be absent.

use super::{bad_page, invalid_range, take, AssetId, CatalogPage, MAX_CATALOG_PAGE_BYTES};
use crate::manifest::Project;
use crate::project_shards::ShardSource;
use sha2::{Digest, Sha256};
use std::io;

const MAGIC: &[u8] = b"WANGASROOT\x01";
const MAX_ENTRIES: usize = 256;
const ENTRY_BYTES: usize = 64;
/// Limit for the root metadata supplied by the caller, independent of asset count.
pub const MAX_CATALOG_ROOT_BYTES: usize = 32 * 1024;

#[derive(Debug)]
struct Entry {
    first: AssetId,
    last: AssetId,
    digest: [u8; 32],
}

/// A pinned namespace and small page directory. No pages are kept in memory.
#[derive(Debug)]
pub struct CatalogRoot {
    namespace: String,
    entries: Vec<Entry>,
}

/// Caller-owned, single-page metadata cache. It holds neither shard bytes
/// nor authority for any root. Each read must still use the currently pinned
/// root and that snapshot's shard source.
///
/// On a miss, a replacement page is first checked and used independently;
/// only a successful read replaces the incumbent. At most one decoded page
/// remains between operations.
#[derive(Debug, Default)]
pub struct CatalogPageCache {
    page: Option<CachedPage>,
}

#[derive(Debug)]
struct CachedPage {
    namespace: String,
    digest: [u8; 32],
    page: CatalogPage,
}

impl CatalogRoot {
    /// Use the manifest's explicit stable ID, independent of project location.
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
            .ok_or_else(|| {
                invalid_range("resource catalog root requires a stable project namespace")
            })?;
        Self::open(namespace, expected_digest, metadata)
    }

    /// Pin and decode only the small root. Pages are not fetched during open.
    pub fn open(namespace: &str, expected_digest: [u8; 32], metadata: &[u8]) -> io::Result<Self> {
        if !crate::hot_schema::valid_id(namespace) {
            return Err(invalid_range("invalid stable resource namespace"));
        }
        if metadata.len() > MAX_CATALOG_ROOT_BYTES {
            return Err(bad_page("resource catalog root above byte limit"));
        }
        let actual: [u8; 32] = Sha256::digest(metadata).into();
        if actual != expected_digest {
            return Err(bad_page("resource catalog root digest mismatch"));
        }
        let mut cursor = metadata
            .strip_prefix(MAGIC)
            .ok_or_else(|| bad_page("unknown resource catalog root format"))?;
        let ns_len = usize::from(take::<1>(&mut cursor)?[0]);
        let (encoded_ns, rest) = cursor
            .split_at_checked(ns_len)
            .ok_or_else(|| bad_page("truncated resource catalog root namespace"))?;
        if encoded_ns != namespace.as_bytes() {
            return Err(bad_page("resource catalog root namespace mismatch"));
        }
        cursor = rest;
        let count = usize::from(u16::from_le_bytes(take(&mut cursor)?));
        if count > MAX_ENTRIES || cursor.len() != count * ENTRY_BYTES {
            return Err(bad_page("invalid resource catalog root entry count"));
        }
        let mut entries: Vec<Entry> = Vec::with_capacity(count);
        for _ in 0..count {
            let first = take(&mut cursor)?;
            let last = take(&mut cursor)?;
            let digest = take(&mut cursor)?;
            if first > last || entries.last().is_some_and(|prev| prev.last >= first) {
                return Err(bad_page("unordered or overlapping resource page ranges"));
            }
            entries.push(Entry {
                first,
                last,
                digest,
            });
        }
        Ok(Self {
            namespace: namespace.to_owned(),
            entries,
        })
    }

    /// Read a slice of one asset, fetching at most one metadata page.
    ///
    /// The fetcher is passed the selected digest and a bounded writable slice.
    /// It must return the complete page length or an error if it does not fit,
    /// e.g. use a bounded reader with cap+1 bytes for file-backed fetches. Pass
    /// up to MAX_CATALOG_PAGE_BYTES+1 scratch bytes; excess scratch is ignored.
    /// The same scratch can be reused on later calls. Missing root ranges do
    /// not invoke the fetcher. A missing ID within a page causes no shard I/O.
    pub fn read_asset_at<S, F>(
        &self,
        id: AssetId,
        relative: u64,
        dst: &mut [u8],
        page_scratch: &mut [u8],
        fetch_page: F,
        source: &mut S,
    ) -> io::Result<()>
    where
        S: ShardSource + ?Sized,
        F: FnOnce(&[u8; 32], &mut [u8]) -> io::Result<usize>,
    {
        let entry = self.entry_for(id)?;
        let page = self.fetch_entry(entry, page_scratch, fetch_page)?;
        page.read_asset_at(id, relative, dst, source)
    }

    /// Resolve only the selected persisted page, retaining exact root/page binding.
    pub(in crate::project_shards) fn single_shard_asset_range<F>(
        &self, id: AssetId, relative: u64, length: u64, page_scratch: &mut [u8], fetch_page: F,
    ) -> io::Result<Option<(usize, u64)>>
    where
        F: FnOnce(&[u8; 32], &mut [u8]) -> io::Result<usize>,
    {
        let entry = self.entry_for(id)?;
        let page = self.fetch_entry(entry, page_scratch, fetch_page)?;
        page.single_shard_range(id, relative, length)
    }

    /// Like the uncached read, but reuses one decoded metadata page across
    /// visits and across roots pinning that exact page for the same namespace
    /// and ID interval. The fetcher and scratch are untouched on a hit.
    /// Payload always comes from the supplied source, including on a hit.
    /// A rejected root, page or requested range won't invoke the source;
    /// if a source read itself fails, it may already have filled part of dst.
    pub fn read_asset_at_cached<S, F>(
        &self,
        id: AssetId,
        relative: u64,
        dst: &mut [u8],
        cache: &mut CatalogPageCache,
        page_scratch: &mut [u8],
        fetch_page: F,
        source: &mut S,
    ) -> io::Result<()>
    where
        S: ShardSource + ?Sized,
        F: FnOnce(&[u8; 32], &mut [u8]) -> io::Result<usize>,
    {
        // Never let the cache decide which authority applies to this read.
        let entry = self.entry_for(id)?;
        if let Some(hit) = cache.page.as_ref().filter(|page| {
            page.namespace.as_str() == self.namespace.as_str() && page.digest == entry.digest
        }) {
            // The current root can pin the same digest under a different
            // range; revalidate that relation even when no decode is needed.
            Self::check_range(entry, &hit.page)?;
            return hit.page.read_asset_at(id, relative, dst, source);
        }
        let page = self.fetch_entry(entry, page_scratch, fetch_page)?;
        page.read_asset_at(id, relative, dst, source)?;
        cache.page = Some(CachedPage { namespace: self.namespace.clone(), digest: entry.digest, page });
        Ok(())
    }

    fn entry_for(&self, id: AssetId) -> io::Result<&Entry> {
        let index = self.entries.partition_point(|entry| entry.last < id);
        self.entries
            .get(index)
            .filter(|entry| entry.first <= id)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "unknown resource asset range"))
    }

    fn fetch_entry<F>(&self, entry: &Entry, page_scratch: &mut [u8], fetch_page: F) -> io::Result<CatalogPage>
    where
        F: FnOnce(&[u8; 32], &mut [u8]) -> io::Result<usize>,
    {
        let limit = page_scratch.len().min(MAX_CATALOG_PAGE_BYTES + 1);
        let scratch = &mut page_scratch[..limit];
        let count = fetch_page(&entry.digest, scratch)?;
        let bytes = scratch
            .get(..count)
            .ok_or_else(|| bad_page("resource page fetch count exceeds its buffer"))?;
        let page = CatalogPage::open(&self.namespace, entry.digest, bytes)?;
        Self::check_range(entry, &page)?;
        Ok(page)
    }

    fn check_range(entry: &Entry, page: &CatalogPage) -> io::Result<()> {
        // The authenticated directory maps this exact ID interval.
        if page.assets.first().map(|asset| asset.id) != Some(entry.first)
            || page.assets.last().map(|asset| asset.id) != Some(entry.last)
        {
            return Err(bad_page("resource page IDs do not match the pinned range"));
        }
        Ok(())
    }
}

pub(in crate::project_shards) fn encode_pack_root(
    namespace: &str,
    rows: &[(AssetId, AssetId, [u8; 32])],
) -> io::Result<Vec<u8>> {
    let namespace_len = u8::try_from(namespace.len()).map_err(|_| bad_page("oversized resource namespace"))?;
    if rows.len() > MAX_ENTRIES {
        return Err(bad_page("invalid output resource catalog root count"));
    }
    let mut root = MAGIC.to_vec();
    root.push(namespace_len);
    root.extend_from_slice(namespace.as_bytes());
    root.extend_from_slice(&(rows.len() as u16).to_le_bytes());
    for (first, last, digest) in rows {
        root.extend_from_slice(first);
        root.extend_from_slice(last);
        root.extend_from_slice(digest);
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;
    use std::path::PathBuf;

    const NS: &str = "studio.game";
    const HI: u64 = 2 * 1024 * 1024 * 1024 * 1024;
    const A: AssetId = [1; 16];
    const B: AssetId = [4; 16];
    const C: AssetId = [6; 16];
    const GAP: AssetId = [5; 16];

    fn digest(data: &[u8]) -> [u8; 32] {
        Sha256::digest(data).into()
    }

    fn root_bytes(rows: &[(AssetId, AssetId, [u8; 32])]) -> Vec<u8> {
        root_bytes_for(NS, rows)
    }

    fn root_bytes_for(ns: &str, rows: &[(AssetId, AssetId, [u8; 32])]) -> Vec<u8> {
        let mut bytes = MAGIC.to_vec();
        bytes.push(ns.len() as u8);
        bytes.extend_from_slice(ns.as_bytes());
        bytes.extend_from_slice(&(rows.len() as u16).to_le_bytes());
        for (lo, hi, pin) in rows {
            bytes.extend_from_slice(lo);
            bytes.extend_from_slice(hi);
            bytes.extend_from_slice(pin);
        }
        bytes
    }

    fn page_bytes(ns: &str, base: u64, ordinal: u32, ids: &[AssetId]) -> Vec<u8> {
        let mut bytes = super::super::MAGIC.to_vec();
        bytes.push(ns.len() as u8);
        bytes.extend_from_slice(ns.as_bytes());
        bytes.extend_from_slice(&base.to_le_bytes());
        bytes.extend_from_slice(&ordinal.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&(ids.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&34u64.to_le_bytes());
        bytes.extend_from_slice(&2u64.to_le_bytes());
        for id in ids {
            bytes.extend_from_slice(id);
            bytes.extend_from_slice(&(base + 32).to_le_bytes());
            bytes.extend_from_slice(&4u64.to_le_bytes());
        }
        bytes
    }

    fn from_bytes(bytes: &[u8], dst: &mut [u8]) -> io::Result<usize> {
        let out = dst
            .get_mut(..bytes.len())
            .ok_or_else(|| bad_page("fixture page does not fit"))?;
        out.copy_from_slice(bytes);
        Ok(bytes.len())
    }

    #[derive(Default)]
    struct VirtualShards(Vec<(usize, u64, usize)>);
    impl ShardSource for VirtualShards {
        fn read_exact_at(&mut self, shard: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
            self.0.push((shard, offset, dst.len()));
            let part: &[u8] = match (shard, offset, dst.len()) {
                (42, 32, 2) => b"TB",
                (43, 0, 2) => b"ok",
                _ => panic!("unexpected virtual shard read"),
            };
            dst.copy_from_slice(part);
            Ok(())
        }
    }


    #[test]
    fn cached_root_reuses_only_current_metadata_and_reads_current_shards() {
        struct NewShards(Vec<(usize, u64, usize)>);
        impl ShardSource for NewShards {
            fn read_exact_at(&mut self, shard: usize, offset: u64, dst: &mut [u8]) -> io::Result<()> {
                self.0.push((shard, offset, dst.len()));
                dst.fill(if shard == 42 { b'N' } else { b'!' });
                Ok(())
            }
        }

        let page = page_bytes(NS, HI, 42, &[B, C]);
        let pin = digest(&page);
        let wire = root_bytes(&[(B, C, pin)]);
        let root = CatalogRoot::open(NS, digest(&wire), &wire).unwrap();
        let mut cache = CatalogPageCache::default();
        let mut scratch = [0; 256];
        let mut out = [0; 4];
        let mut original = VirtualShards::default();
        let mut fetches = 0;
        root.read_asset_at_cached(B, 0, &mut out, &mut cache, &mut scratch, |selected, buf| {
            fetches += 1;
            assert_eq!(*selected, pin);
            from_bytes(&page, buf)
        }, &mut original).unwrap();
        assert_eq!(out, *b"TBok");

        let next_wire = root_bytes(&[(A, A, [9; 32]), (B, C, pin)]);
        let next = CatalogRoot::open(NS, digest(&next_wire), &next_wire).unwrap();
        let mut swapped = NewShards(Vec::new());
        let mut unused_scratch = [0xFF; 1];
        next.read_asset_at_cached(C, 0, &mut out, &mut cache, &mut unused_scratch,
            |_, _| panic!("unchanged pinned metadata must not refetch"), &mut swapped).unwrap();
        assert_eq!(unused_scratch, [0xFF]);
        assert_eq!(out, *b"NN!!");
        assert_eq!(original.0, [(42, 32, 2), (43, 0, 2)]);
        assert_eq!(swapped.0, [(42, 32, 2), (43, 0, 2)]);

        let changed = page_bytes(NS, HI + 123, 42, &[B, C]);
        let changed_pin = digest(&changed);
        let changed_wire = root_bytes(&[(B, C, changed_pin)]);
        let changed_root = CatalogRoot::open(NS, digest(&changed_wire), &changed_wire).unwrap();
        changed_root.read_asset_at_cached(B, 0, &mut out, &mut cache, &mut scratch,
            |selected, buf| {
                fetches += 1;
                assert_eq!(*selected, changed_pin);
                from_bytes(&changed, buf)
            }, &mut swapped).unwrap();
        assert_eq!(fetches, 2);
        changed_root.read_asset_at_cached(B, 0, &mut out, &mut cache, &mut unused_scratch,
            |_, _| panic!("replacement page must be cached"), &mut swapped).unwrap();
        assert_eq!(out, *b"NN!!");
    }

    #[test]
    fn cached_root_refuses_bad_bindings_before_shards_and_keeps_incumbent() {
        let page = page_bytes(NS, HI, 42, &[B, C]);
        let pin = digest(&page);
        let wire = root_bytes(&[(B, C, pin)]);
        let root = CatalogRoot::open(NS, digest(&wire), &wire).unwrap();
        let mut cache = CatalogPageCache::default();
        let mut scratch = [0; 256];
        let mut out = [0; 4];
        let mut shards = VirtualShards::default();
        root.read_asset_at_cached(B, 0, &mut out, &mut cache, &mut scratch,
            |_, buf| from_bytes(&page, buf), &mut shards).unwrap();
        shards.0.clear();
        out.fill(0x5A);

        let wrong_range = root_bytes(&[(B, B, pin)]);
        let wrong_range = CatalogRoot::open(NS, digest(&wrong_range), &wrong_range).unwrap();
        assert!(wrong_range.read_asset_at_cached(B, 0, &mut out, &mut cache, &mut scratch,
            |_, _| panic!("mismatched current range with cached digest"), &mut shards).is_err());

        let other = root_bytes_for("other.game", &[(B, C, pin)]);
        let other = CatalogRoot::open("other.game", digest(&other), &other).unwrap();
        assert!(other.read_asset_at_cached(B, 0, &mut out, &mut cache, &mut scratch,
            |_, buf| from_bytes(&page, buf), &mut shards).is_err());

        let different = page_bytes(NS, HI + 93, 42, &[B, C]);
        let replacement = root_bytes(&[(B, C, digest(&different))]);
        let replacement = CatalogRoot::open(NS, digest(&replacement), &replacement).unwrap();
        assert!(replacement.read_asset_at_cached(B, 0, &mut out, &mut cache, &mut scratch,
            |_, buf| from_bytes(&page, buf), &mut shards).is_err());
        assert!(replacement.read_asset_at_cached(B, u64::MAX, &mut out, &mut cache, &mut scratch,
            |_, buf| from_bytes(&different, buf), &mut shards).is_err());

        assert_eq!(root.read_asset_at_cached(A, 0, &mut out, &mut cache, &mut scratch,
            |_, _| panic!("current root lacks this asset range"), &mut shards).unwrap_err().kind(),
            io::ErrorKind::NotFound);
        assert!(shards.0.is_empty());
        assert_eq!(out, [0x5A; 4]);
        root.read_asset_at_cached(B, 0, &mut out, &mut cache, &mut scratch,
            |_, _| panic!("bad candidates must preserve the incumbent"), &mut shards).unwrap();
        assert_eq!(out, *b"TBok");
    }

    #[test]
    fn single_shard_stream_selection_uses_pinned_page_and_checked_virtual_offset() {
        let page = crate::project_shards::catalog::encode_pack_catalog(NS, HI, 42, 10,
            [(B, HI, 4), (C, HI + 4, 6)].into_iter()).unwrap();
        let pin = digest(&page);
        let wire = root_bytes(&[(A, A, [9; 32]), (B, C, pin)]);
        let root = CatalogRoot::open(NS, digest(&wire), &wire).unwrap();
        let mut scratch = [0; 256];
        let fetched = |selected: &[u8; 32], dst: &mut [u8]| {
            assert_eq!(*selected, pin);
            from_bytes(&page, dst)
        };
        assert_eq!(root.single_shard_asset_range(C, 1, 3, &mut scratch, fetched).unwrap(), Some((42, 5)));
        assert_eq!(root.single_shard_asset_range(C, 6, 0, &mut scratch, fetched).unwrap(), None);
        assert!(root.single_shard_asset_range(C, 5, 2, &mut scratch, fetched).is_err());
        assert_eq!(root.single_shard_asset_range(GAP, 0, 1, &mut scratch, fetched).unwrap_err().kind(),
            io::ErrorKind::NotFound);

        let multiple = page_bytes(NS, HI, 42, &[B, C]);
        let multiple_pin = digest(&multiple);
        let multi_wire = root_bytes(&[(B, C, multiple_pin)]);
        let multi = CatalogRoot::open(NS, digest(&multi_wire), &multi_wire).unwrap();
        assert!(multi.single_shard_asset_range(B, 0, 4, &mut scratch,
            |_, dst| from_bytes(&multiple, dst)).is_err());
    }

    #[test]
    fn pinned_root_lazily_fetches_one_of_two_pages_and_reads_cross_shard() {
        let early = page_bytes(NS, 0, 9, &[A]);
        let late = page_bytes(NS, HI, 42, &[B, C]);
        let pin = digest(&late);
        let wire = root_bytes(&[(A, A, digest(&early)), (B, C, pin)]);
        let mut manifest = Manifest::synthetic("display-name", "main.wang");
        manifest.package.stable_id = Some(NS.to_owned());
        let project = Project {
            root: Default::default(),
            entry: Default::default(),
            manifest,
            single_file: false,
        };
        let root = CatalogRoot::open_for_project(&project, digest(&wire), &wire).unwrap();
        let mut shards = VirtualShards::default();
        let mut scratch = [0; 256];
        let mut out = [0; 4];
        let mut fetched = 0;
        root.read_asset_at(
            B,
            0,
            &mut out,
            &mut scratch,
            |selected, dst| {
                fetched += 1;
                assert_eq!(*selected, pin);
                from_bytes(&late, dst)
            },
            &mut shards,
        )
        .unwrap();
        assert_eq!(fetched, 1);
        assert_eq!(&out, b"TBok");
        assert_eq!(shards.0, [(42, 32, 2), (43, 0, 2)]);

        shards.0.clear();
        assert_eq!(
            root.read_asset_at(
                [2; 16],
                0,
                &mut out,
                &mut scratch,
                |_, _| panic!("miss outside all ranges must not fetch"),
                &mut shards
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::NotFound
        );
        assert_eq!(
            root.read_asset_at(
                GAP,
                0,
                &mut out,
                &mut scratch,
                |selected, dst| {
                    assert_eq!(*selected, pin);
                    from_bytes(&late, dst)
                },
                &mut shards
            )
            .unwrap_err()
            .kind(),
            io::ErrorKind::NotFound
        );
        assert!(shards.0.is_empty());
    }

    #[test]
    fn pinned_root_rejects_invalid_ranges_digests_and_page_binding_before_payload() {
        let good = page_bytes(NS, HI, 42, &[B, C]);
        let pin = digest(&good);
        let wire = root_bytes(&[(B, C, pin)]);
        assert!(CatalogRoot::open(NS, [0; 32], &wire).is_err());
        assert!(CatalogRoot::open("different.game", digest(&wire), &wire).is_err());
        for bytes in [
            root_bytes(&[(A, B, pin), (B, C, pin)]),
            root_bytes(&[(C, B, pin)]),
            root_bytes(&[(B, C, pin), (A, A, pin)]),
            root_bytes(&[(A, A, pin); MAX_ENTRIES + 1]),
            wire[..wire.len() - 1].to_vec(),
        ] {
            assert!(CatalogRoot::open(NS, digest(&bytes), &bytes).is_err());
        }

        let mut shards = VirtualShards::default();
        let mut scratch = [0; 256];
        let mut out = [0x55; 4];
        for (expected, actual) in [
            (pin, page_bytes(NS, HI, 42, &[B])),
            (digest(&good[..9]), good[..9].to_vec()),
            (
                digest(&page_bytes(NS, HI, 42, &[A, B, C])),
                page_bytes(NS, HI, 42, &[A, B, C]),
            ),
            (
                digest(&page_bytes("other.game", HI, 42, &[B, C])),
                page_bytes("other.game", HI, 42, &[B, C]),
            ),
        ] {
            let wire = root_bytes(&[(B, C, expected)]);
            let root = CatalogRoot::open(NS, digest(&wire), &wire).unwrap();
            assert!(root
                .read_asset_at(
                    B,
                    0,
                    &mut out,
                    &mut scratch,
                    |_, dst| from_bytes(&actual, dst),
                    &mut shards
                )
                .is_err());
        }
        let root = CatalogRoot::open(NS, digest(&wire), &wire).unwrap();
        assert!(root
            .read_asset_at(
                B,
                0,
                &mut out,
                &mut scratch,
                |_, dst| Ok(dst.len() + 1),
                &mut shards
            )
            .is_err());
        assert!(root
            .read_asset_at(
                B,
                u64::MAX,
                &mut out,
                &mut scratch,
                |_, dst| from_bytes(&good, dst),
                &mut shards
            )
            .is_err());
        root.read_asset_at(
            B,
            4,
            &mut [],
            &mut scratch,
            |_, dst| from_bytes(&good, dst),
            &mut shards,
        )
        .unwrap();
        assert_eq!(out, [0x55; 4]);
        assert!(shards.0.is_empty());
    }
}
