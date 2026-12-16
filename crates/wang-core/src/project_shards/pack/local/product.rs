//! Explicit product-facing resource-plan entry. This is not ordinary project
//! discovery or code packing. Source/store are trusted, private local trees;
//! no claim against a hostile process changing their ancestors.
use super::{
    file_options, identify, invalid, HeldDir, LocalPackStore, LocalReuseReceipt, LocalSnapshot,
    verify, FILE_SHARE_READ,
};
use crate::project_shards::pack::{
    encode_resource_partition_index, validate_pack_with_total, AssetFingerprint, EncodedResourcePartitionIndex,
    GroupId, PackDescriptor, PackGroup, ResourcePartition, ResourcePartitionId, ResourcePartitionIndex,
    ShardObject, MAX_PACK_GROUPS, MAX_PACK_GROUP_ASSETS,
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::{self, Read},
    num::NonZeroU64,
    path::{Path, PathBuf},
};

/// Maximum UTF-8 TOML bytes read from the explicit input-plan file.
pub const MAX_RESOURCE_PLAN_BYTES: usize = 4 * 1024 * 1024;
const MAX_SOURCE_KEY_BYTES: usize = 240;
const MAX_SOURCE_DEPTH: usize = 16;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlanWire {
    version: u16,
    namespace: String,
    groups: Vec<GroupWire>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GroupWire {
    id: String,
    assets: Vec<AssetWire>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AssetWire {
    id: String,
    source: String,
    len: String,
    sha256: String,
}

struct PlanGroup {
    id: GroupId,
    assets: Vec<AssetFingerprint>,
}

struct ResourcePlan {
    namespace: String,
    groups: Vec<PlanGroup>,
    sources: BTreeMap<(GroupId, [u8; 16]), (String, u64)>,
}

impl ResourcePlan {
    fn borrow_groups(&self) -> Vec<PackGroup<'_>> {
        self.groups.iter().map(|group| PackGroup { id: group.id, assets: &group.assets }).collect()
    }

    fn parse(bytes: &[u8], plan_leaf: &str) -> io::Result<Self> {
        Self::parse_with_limit(bytes, plan_leaf, None)
    }

    fn parse_with_limit(
        bytes: &[u8], plan_leaf: &str, max_shard_bytes: Option<NonZeroU64>,
    ) -> io::Result<Self> {
        Self::parse_with_limits(bytes, plan_leaf, ResourcePackLimits {
            max_shard_bytes, max_pack_bytes: None,
        })
    }

    fn parse_with_limits(bytes: &[u8], plan_leaf: &str, limits: ResourcePackLimits) -> io::Result<Self> {
        if bytes.len() > MAX_RESOURCE_PLAN_BYTES {
            return Err(invalid("resource plan above byte limit"));
        }
        source_key(plan_leaf, true)?;
        let text = std::str::from_utf8(bytes).map_err(|_| invalid("resource plan must be UTF-8"))?;
        let wire: PlanWire = toml::from_str(text).map_err(|_| invalid("invalid resource plan TOML or unknown field"))?;
        if wire.version != 1 || wire.groups.len() > MAX_PACK_GROUPS {
            return Err(invalid("unsupported resource plan version or too many groups"));
        }
        let mut groups = Vec::with_capacity(wire.groups.len());
        let mut sources = BTreeMap::new();
        let mut paths = BTreeSet::from([plan_leaf.to_ascii_lowercase()]);
        for group in wire.groups {
            if group.assets.is_empty() || group.assets.len() > MAX_PACK_GROUP_ASSETS {
                return Err(invalid("invalid resource group asset count"));
            }
            let id = exact_hex(&group.id)?;
            let mut assets = Vec::with_capacity(group.assets.len());
            for asset in group.assets {
                let key = exact_hex(&asset.id)?;
                let len = exact_len(&asset.len)?;
                let digest = exact_hex(&asset.sha256)?;
                source_key(&asset.source, false)?;
                if !paths.insert(asset.source.to_ascii_lowercase()) {
                    return Err(invalid("duplicate/case-aliased resource source or plan collision"));
                }
                if sources.insert((id, key), (asset.source, len)).is_some() {
                    return Err(invalid("duplicate group/asset source"));
                }
                assets.push(AssetFingerprint { id: key, len, digest });
            }
            groups.push(PlanGroup { id, assets });
        }
        for path in &paths {
            for (index, _) in path.match_indices('/') {
                if paths.contains(&path[..index]) {
                    return Err(invalid("resource file keys cannot also name source directories"));
                }
            }
        }
        let plan = Self { namespace: wire.namespace, groups, sources };
        // Same authoritative order, namespace and u64 extent checks as the
        // actual writer. No source payload or destination is touched here.
        let (spans, total) = validate_pack_with_total(&plan.namespace, &plan.borrow_groups(), None)?;
        if let Some(limit) = limits.max_shard_bytes {
            for (group, bytes) in plan.groups.iter().zip(spans) {
                if bytes > limit.get() {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, format!(
                        "resource shard group {} requires {bytes} bytes, above max-shard-bytes {limit}",
                        hex::encode(group.id),
                    )));
                }
            }
        }
        if let Some(limit) = limits.max_pack_bytes {
            if total > limit.get() {
                return Err(io::Error::new(io::ErrorKind::InvalidData, format!(
                    "resource pack requires {total} bytes, above max-pack-bytes {limit}",
                )));
            }
        }
        Ok(plan)
    }
}

pub(super) fn exact_hex<const N: usize>(text: &str) -> io::Result<[u8; N]> {
    if text.len() != N * 2 || !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return Err(invalid("resource IDs and SHA-256 pins require exact lowercase hex"));
    }
    let mut out = [0; N];
    hex::decode_to_slice(text, &mut out).map_err(|_| invalid("invalid resource hex"))?;
    Ok(out)
}

pub(super) fn exact_len(text: &str) -> io::Result<u64> {
    if text.is_empty() || text.len() > 20 || (text.len() > 1 && text.starts_with('0'))
        || !text.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(invalid("resource size must be a canonical decimal u64 string"));
    }
    text.parse().map_err(|_| invalid("resource size does not fit u64"))
}

fn reserved(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or_default().to_ascii_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.as_bytes()[3].is_ascii_digit())
}

pub(super) fn source_key(key: &str, direct: bool) -> io::Result<()> {
    if key.is_empty() || key.len() > MAX_SOURCE_KEY_BYTES
        || (direct && key.contains('/')) || key.split('/').count() > MAX_SOURCE_DEPTH
        || key.split('/').any(|part| part.is_empty() || part.ends_with('.') || reserved(part)
            || !part.bytes().all(|value| matches!(value, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.')))
    {
        return Err(invalid("resource source requires bounded plain relative ASCII components"));
    }
    Ok(())
}

pub(super) fn canonical_root_argument(path: &Path) -> io::Result<PathBuf> {
    let text = path.to_str().ok_or_else(|| invalid("resource root path must be Unicode"))?;
    let value = text.strip_prefix(r"\\?\").unwrap_or(text);
    if value.len() > 4096 || value.split('\\').count() > 65 {
        return Err(invalid("resource root exceeds path or component limit"));
    }
    let prefix = value.as_bytes().get(..3).ok_or_else(|| invalid("absolute local resource root required"))?;
    if !prefix[0].is_ascii_alphabetic() || prefix[1..] != *b":\\"
        || value[3..].split('\\').any(|part| {
            part.is_empty() || part.ends_with(['.', ' ']) || reserved(part)
                || part.chars().any(|c| matches!(c, '/' | ':' | '?' | '*' | '"' | '<' | '>' | '|') || c.is_control())
        })
    {
        return Err(invalid("resource root must be a dedicated absolute ordinary local directory"));
    }
    // No ambient directory, lexical traversal or search. HeldDir admits
    // only an exact, canonical local fixed-drive path with no reparse chain.
    Ok(PathBuf::from(format!(r"\\?\{value}")))
}

pub(super) fn contains_physical(root: &HeldDir, child: &HeldDir) -> io::Result<bool> {
    if root.id.volume != child.id.volume { return Ok(false); }
    if root.id == child.id { return Ok(true); }
    // Exact canonical spellings are already required. Compare held IDs as
    // well rather than assuming lexical case rules establish disjointness.
    for parent in child.path.ancestors().skip(1)
        .filter(|ancestor| matches!(ancestor.components().nth(1), Some(std::path::Component::RootDir)))
    {
        if HeldDir::open(parent.to_owned())?.id == root.id { return Ok(true); }
    }
    Ok(false)
}

pub(super) struct HeldSource {
    file: File,
    _parents: Vec<HeldDir>,
}

impl Read for HeldSource {
    fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> { self.file.read(dst) }
}

pub(super) fn open_source(root: &HeldDir, key: &str) -> io::Result<(HeldSource, u64)> {
    source_key(key, false)?;
    root.check()?;
    let mut parent_path = root.path.clone();
    let mut parents = Vec::new();
    let mut pieces = key.split('/').peekable();
    while let Some(piece) = pieces.next() {
        parent_path.push(piece);
        if pieces.peek().is_some() {
            let dir = HeldDir::open(parent_path.clone())?;
            if dir.id.volume != root.id.volume {
                return Err(invalid("resource source parent moved off the source volume"));
            }
            parents.push(dir);
        }
    }
    let file = file_options(FILE_SHARE_READ).read(true).open(&parent_path)?;
    if identify(&file, false)?.volume != root.id.volume || parent_path.canonicalize()? != parent_path {
        return Err(invalid("resource source is not an exact canonical file on the source volume"));
    }
    let len = file.metadata()?.len();
    Ok((HeldSource { file, _parents: parents }, len))
}

fn read_plan(root: &HeldDir, key: &str, limit: Option<NonZeroU64>) -> io::Result<ResourcePlan> {
    read_plan_with_limits(root, key, ResourcePackLimits { max_shard_bytes: limit, max_pack_bytes: None })
}

fn read_plan_with_limits(root: &HeldDir, key: &str, limits: ResourcePackLimits) -> io::Result<ResourcePlan> {
    source_key(key, true)?;
    let (mut reader, len) = open_source(root, key)?;
    if len > MAX_RESOURCE_PLAN_BYTES as u64 {
        return Err(invalid("resource plan above byte limit"));
    }
    let mut bytes = vec![0; len as usize];
    reader.read_exact(&mut bytes)?;
    let mut sentinel = [0];
    loop {
        match reader.read(&mut sentinel) {
            Ok(0) => break,
            Ok(_) => return Err(invalid("resource plan changed length")),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    match (limits.max_shard_bytes, limits.max_pack_bytes) {
        (_, Some(_)) => ResourcePlan::parse_with_limits(&bytes, key, limits),
        (Some(limit), None) => ResourcePlan::parse_with_limit(&bytes, key, Some(limit)),
        (None, None) => ResourcePlan::parse(&bytes, key),
    }
}

/// Admission limits for declared logical payload, not reservations or disk-space estimates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourcePackLimits {
    /// Independent cap for each stable group (one shard).
    pub max_shard_bytes: Option<NonZeroU64>,
    /// Cap for all declared shards in this pack, including reused shards.
    pub max_pack_bytes: Option<NonZeroU64>,
}

pub struct ResourcePackResult {
    pub snapshot: LocalSnapshot,
    pub reuse: LocalReuseReceipt,
}

/// Read an explicit direct plan leaf under a dedicated source root. Both root
/// arguments are exact absolute paths. The store must be separately
/// provisioned. No source walk, active pointer, repair or project build.
/// Only this explicit V2 SHA may select a previous resource snapshot.
pub fn prepare_local_resource_pack(
    source_root: &Path, store_root: &Path, plan_leaf: &str, independently_pinned_prior: Option<&str>,
) -> io::Result<ResourcePackResult> {
    prepare_local_resource_pack_with_limits(
        source_root, store_root, plan_leaf, independently_pinned_prior, ResourcePackLimits::default(),
    )
}

/// Like the default producer, but reject a declared shard larger than this
/// exact positive byte limit before opening the store or any source asset.
/// Stable groups, prior verification, receipts and output formats are not changed.
pub fn prepare_local_resource_pack_with_max_shard_bytes(
    source_root: &Path, store_root: &Path, plan_leaf: &str,
    independently_pinned_prior: Option<&str>, max_shard_bytes: NonZeroU64,
) -> io::Result<ResourcePackResult> {
    prepare_local_resource_pack_with_limits(source_root, store_root, plan_leaf, independently_pinned_prior,
        ResourcePackLimits { max_shard_bytes: Some(max_shard_bytes), max_pack_bytes: None })
}

/// Admit the bounded plan and any explicit byte limits before store, retained
/// receipt, or source payload access. With neither limit, preserve default order.
pub fn prepare_local_resource_pack_with_limits(
    source_root: &Path, store_root: &Path, plan_leaf: &str,
    independently_pinned_prior: Option<&str>, limits: ResourcePackLimits,
) -> io::Result<ResourcePackResult> {
    let pin = independently_pinned_prior.map(exact_hex::<32>).transpose()?;
    let source = HeldDir::open(canonical_root_argument(source_root)?)?;
    // The opt-in gate consumes only the bounded plan and its source-root
    // custody. Keep the original default path and error order unchanged.
    let limited_plan = if limits.max_shard_bytes.is_some() || limits.max_pack_bytes.is_some() {
        Some(read_plan_with_limits(&source, plan_leaf, limits)?)
    } else {
        None
    };
    let store_path = canonical_root_argument(store_root)?;
    let held_store = HeldDir::open(store_path)?;
    if contains_physical(&source, &held_store)? || contains_physical(&held_store, &source)? {
        return Err(invalid("resource source and store roots must be disjoint"));
    }
    let plan = match limited_plan {
        Some(plan) => plan,
        None => read_plan(&source, plan_leaf, None)?,
    };
    let mut store = LocalPackStore::open(&held_store.path)?;
    let prior = pin.map(|sha| store.read_reuse_receipt(&plan.namespace, sha)).transpose()?;
    prepare_admitted_plan(&mut store, &source, &plan, prior.as_ref())
}

fn prepare_admitted_plan(
    store: &mut LocalPackStore, source: &HeldDir, plan: &ResourcePlan, prior: Option<&PackDescriptor>,
) -> io::Result<ResourcePackResult> {
    let groups = plan.borrow_groups();
    let snapshot = store.prepare(&plan.namespace, &groups, prior, |group, asset| {
        let (key, declared) = plan.sources.get(&(group, asset)).ok_or_else(|| invalid("unbound resource input"))?;
        let (held, len) = open_source(source, key)?;
        if len != *declared { return Err(invalid("source length differs from the resource plan")); }
        // Existing prepare_pack verifies SHA and exact EOF from this same
        // held read. No unchanged source is inspected or opened here.
        Ok(held)
    })?;
    let reuse = store.write_reuse_receipt(&snapshot.descriptor)?;
    Ok(ResourcePackResult { snapshot, reuse })
}

/// An immutable handoff after one selected child was prepared. The returned
/// top index is in memory only; this API never publishes active selection.
pub struct ResourcePartitionUpdate {
    pub selected: ResourcePackResult,
    pub index: EncodedResourcePartitionIndex,
}

/// Update exactly one stable partition in a caller-admitted, digest-pinned
/// index. The index cannot be inferred from the store and is never mutated.
/// Validate the held plan before opening the store. Reopen only the selected
/// prior child under the ordinary local writer lease; no sibling is opened.
pub fn prepare_local_resource_partition_update(
    source_root: &Path, store_root: &Path, plan_leaf: &str, prior_index: &ResourcePartitionIndex,
    selected_id: ResourcePartitionId, max_shard_bytes: NonZeroU64,
) -> io::Result<ResourcePartitionUpdate> {
    let (slot, row) = select_partition(prior_index, selected_id)?;
    let source = HeldDir::open(canonical_root_argument(source_root)?)?;
    let plan = read_plan(&source, plan_leaf, Some(max_shard_bytes))?;
    check_partition_plan(prior_index, row, &plan)?;

    let store_path = canonical_root_argument(store_root)?;
    let held_store = HeldDir::open(store_path)?;
    if contains_physical(&source, &held_store)? || contains_physical(&held_store, &source)? {
        return Err(invalid("resource source and store roots must be disjoint"));
    }
    let mut store = LocalPackStore::open(&held_store.path)?;
    let prior_child = store.read_reuse_receipt(prior_index.namespace(), row.receipt_sha256)?;
    prior_index.check_child(row, &prior_child)?;
    verify_persisted_child_root(&store, &prior_child)?;

    let selected = prepare_admitted_plan(&mut store, &source, &plan, Some(&prior_child))?;
    let replacement = ResourcePartition { root_sha256: selected.snapshot.descriptor.root().digest(),
        receipt_sha256: selected.reuse.sha256, ..*row };
    let published = store.read_reuse_receipt(prior_index.namespace(), replacement.receipt_sha256)?;
    prior_index.check_child(&replacement, &published)?;
    if published.digest() != selected.snapshot.descriptor.digest() {
        return Err(invalid("prepared resource partition readback descriptor differs"));
    }
    verify_persisted_child_root(&store, &published)?;

    // This changes exactly the two pin fields of one row. No .parts file
    // or pointer is written; a failure can leave unreachable child leaves.
    let mut rows = prior_index.rows().to_vec();
    rows[slot] = replacement;
    let index = encode_resource_partition_index(prior_index.namespace(), &rows)?;
    Ok(ResourcePartitionUpdate { selected, index })
}

fn select_partition(
    index: &ResourcePartitionIndex, selected_id: ResourcePartitionId,
) -> io::Result<(usize, &ResourcePartition)> {
    index.rows().iter().enumerate().find(|(_, row)| row.id == selected_id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "unknown stable resource partition ID"))
}

fn check_partition_plan(
    index: &ResourcePartitionIndex, row: &ResourcePartition, plan: &ResourcePlan,
) -> io::Result<()> {
    if plan.namespace != index.namespace() {
        return Err(invalid("resource partition plan namespace mismatch"));
    }
    let first = plan.groups.first().and_then(|group| group.assets.first());
    let last = plan.groups.last().and_then(|group| group.assets.last());
    // read_plan has already rejected nonascending asset order, an invalid
    // namespace, and overflowing or oversized per-group declared lengths.
    if !matches!((first, last), (Some(first), Some(last)) if row.first <= first.id && last.id <= row.last) {
        return Err(invalid("resource partition plan escapes its assigned interval or is empty"));
    }
    Ok(())
}

pub(super) fn verify_persisted_child_root(store: &LocalPackStore, child: &PackDescriptor) -> io::Result<()> {
    verify_persisted_child_root_in_catalog(&store.files.catalog, child)
}

pub(super) fn verify_persisted_child_root_in_catalog(catalog: &HeldDir, child: &PackDescriptor) -> io::Result<()> {
    catalog.check()?;
    let root = child.root();
    let path = catalog.path.join(format!("{}.root", hex::encode(root.digest())));
    verify(&path, catalog.id.volume, ShardObject { digest: root.digest(), len: root.bytes().len() as u64 })?;
    Ok(())
}

#[cfg(test)]
mod tests;
