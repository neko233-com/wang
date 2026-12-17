//! Private, non-activating stable-range planning for a finite approved offline
//! snapshot. No catalog discovery, checkout, network, hook, loading, execution
//! or dependency/lock/policy writes. This private input is not wang.toml syntax.
use super::{portable_name, GitModuleRoute, PortableHttpsOrigin, ReleasePin};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

mod solver;
pub(crate) use solver::{ModuleKey, Pin};
use solver::{Candidate, CandidateCatalog, Edge, ExistingPins, Version};
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use solver::MAX_CANDIDATES;

const MANIFEST_CAP: usize = 16 * 1024;
const RANGE_CAP: usize = 8 * 1024;
const MAX_DOCUMENT_EDGES: usize = 64;

/// A pure result, not a writer or an authority for a future operation. No
/// serialized prior-plan input is admitted by this slice.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct OfflineRangePlan {
    request_sha256: [u8; 32],
    selected: ExistingPins,
}

impl OfflineRangePlan {
    pub(crate) fn request_sha256(&self) -> &[u8; 32] { &self.request_sha256 }
    pub(crate) fn selections(&self) -> impl Iterator<Item = (&ModuleKey, &Pin)> { self.selected.iter() }
}

/// A v1 range input is strict bounded TOML: version = 1 and an optional
/// [dependencies.<alias>] table with origin, [subdir], module, requirement.
/// Each release's copy comes from the same authenticated immutable tree as
/// wang.toml. Even leaf releases must include the explicit v1 document.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RangeDocument {
    version: u8,
    #[serde(default)]
    dependencies: BTreeMap<String, RangeDependency>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RangeDependency {
    origin: String,
    #[serde(default)]
    subdir: String,
    module: String,
    requirement: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ManifestBinding {
    package: PackageBinding,
    // Refuse any unmodelled ordinary dependency or build-hook authority
    // rather than silently publishing an incomplete graph.
    #[serde(default)]
    dependencies: BTreeMap<String, toml::Value>,
    #[serde(default)]
    build: Option<toml::Value>,
    #[serde(default, rename = "modules")]
    _modules: Option<toml::Value>,
}

#[derive(Deserialize)]
struct PackageBinding {
    name: String,
    version: String,
}

fn bounded_text(bytes: &[u8], limit: usize) -> Result<&str, String> {
    if bytes.is_empty() || bytes.len() > limit {
        return Err("empty or oversized offline range metadata".into());
    }
    std::str::from_utf8(bytes).map_err(|_| "invalid UTF-8 in offline range metadata".into())
}

fn parse_ranges(bytes: &[u8]) -> Result<BTreeMap<String, Edge>, String> {
    let document: RangeDocument = toml::from_str(bounded_text(bytes, RANGE_CAP)?)
        .map_err(|_| "invalid offline range document")?;
    if document.version != 1 || document.dependencies.len() > MAX_DOCUMENT_EDGES {
        return Err("unsupported offline range format or edge count".into());
    }
    document.dependencies.into_iter().map(|(alias, row)| {
        if !portable_name(&alias, false) || crate::builtin_packages::lookup(&alias).is_some() {
            return Err("invalid offline range import alias".into());
        }
        let target = ModuleKey::new(&row.origin, &row.subdir, &row.module)?;
        let requirement = row.requirement.parse()?;
        Ok((alias, Edge { target, requirement }))
    }).collect()
}

// This common bytes-level verification is private. In production only
// plan_approved_installed can supply these values, after an independent
// account witness and exact physical held tree. Tests use a fixture-only
// policy mint, never a production constructor for release claims.
fn admit_member(
    release: &ReleasePin, actual_tree: &[u8; 32], manifest_bytes: &[u8], range_bytes: &[u8],
) -> Result<(ModuleKey, Candidate), String> {
    if release.content_digest() != actual_tree {
        return Err("approved offline release does not match the held tree".into());
    }
    let manifest: ManifestBinding = toml::from_str(bounded_text(manifest_bytes, MANIFEST_CAP)?)
        .map_err(|_| "offline release manifest lacks exact package coordinates")?;
    let route = release.route();
    if manifest.package.name != route.module() || manifest.package.version != route.version()
        || !manifest.dependencies.is_empty() || manifest.build.is_some()
    {
        return Err("offline release manifest does not match its approved coordinates or declares unsupported edges/hooks".into());
    }
    let dependencies = parse_ranges(range_bytes)?;
    let version: Version = route.version().parse()?;
    Ok((ModuleKey::from_route(route), Candidate { version, release: release.clone(),
        manifest_sha256: Sha256::digest(manifest_bytes).into(), dependencies }))
}

#[cfg(test)]
fn solve(
    request: &[u8], inputs: &CandidateCatalog, previous: Option<&OfflineRangePlan>, update: bool,
) -> Result<OfflineRangePlan, String> {
    let root = parse_ranges(request)?;
    if root.is_empty() { return Err("offline range request declares no dependencies".into()); }
    solve_parsed(request, &root, inputs, previous, update)
}

fn solve_parsed(
    request: &[u8], root: &BTreeMap<String, Edge>, inputs: &CandidateCatalog,
    previous: Option<&OfflineRangePlan>, update: bool,
) -> Result<OfflineRangePlan, String> {
    let empty = ExistingPins::new();
    let previous = previous.map_or(&empty, |prior| &prior.selected);
    let selected = solver::resolve(root, inputs, previous, update)?;
    Ok(OfflineRangePlan { request_sha256: Sha256::digest(request).into(), selected })
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use super::account_policy::{PendingAccountRelease, VerifiedAccountPolicyRead};
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use crate::manifest::store::HeldModuleTree;

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct ApprovedInstalledRange<'a, 'lease, 'store> {
    pub(crate) pending: &'a PendingAccountRelease<'lease>,
    pub(crate) fresh: &'a VerifiedAccountPolicyRead<'lease>,
    pub(crate) tree: &'a HeldModuleTree<'store>,
}

/// No path or metadata can become release authority here. Each candidate
/// consumes a fresh verified same-session account observation, and both
/// manifest file handles stay held until the bounded pure solve finishes.
/// The supplied snapshot is finite; it makes no claim over all upstream tags.
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn plan_approved_installed(
    request: &[u8], sources: &[ApprovedInstalledRange<'_, '_, '_>],
    previous: Option<&OfflineRangePlan>, update: bool,
) -> Result<OfflineRangePlan, String> {
    if sources.is_empty() || sources.len() > MAX_CANDIDATES {
        return Err("approved offline release count out of range".into());
    }
    // Reject malformed caller constraints before accessing any store member.
    let root = parse_ranges(request)?;
    if root.is_empty() { return Err("offline range request declares no dependencies".into()); }
    let mut catalog = CandidateCatalog::new();
    let mut holds = Vec::with_capacity(sources.len());
    for source in sources {
        source.fresh.require_separate_tree(source.tree)
            .map_err(|_| "approved release authority and held store are not separate")?;
        let approved = source.pending.recheck(source.fresh)
            .map_err(|_| "approved release was not freshly verified")?;
        let actual = source.tree.content_id();
        // Reject a mismatched authenticated route before reading members.
        if approved.pin().content_digest() != actual.as_bytes() {
            return Err("approved offline release does not match the held tree".into());
        }
        let (manifest_file, manifest) = source.tree.read_member_held("wang.toml", MANIFEST_CAP as u64)
            .map_err(|_| "cannot retain exact indexed offline module manifest")?;
        let (range_file, range) = source.tree.read_member_held("wang.range.toml", RANGE_CAP as u64)
            .map_err(|_| "cannot retain exact indexed offline range metadata")?;
        let (key, candidate) = admit_member(approved.pin(), actual.as_bytes(), &manifest, &range)?;
        catalog.entry(key).or_default().push(candidate);
        holds.push((manifest_file, range_file));
    }
    let result = solve_parsed(request, &root, &catalog, previous, update);
    drop(holds);
    result
}

#[cfg(test)]
mod tests;
