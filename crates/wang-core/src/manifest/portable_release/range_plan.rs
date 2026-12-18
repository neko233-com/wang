//! Private, non-activating stable-range planning for a finite approved offline
//! snapshot. No catalog discovery, checkout, network, hook, loading, execution
//! or dependency/lock/policy writes. Root requirements are a private request;
//! release metadata is explicitly versioned inside the indexed wang.toml.
use super::{portable_name, stable_exact_version, GitModuleRoute, PortableHttpsOrigin, ReleasePin};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

pub(crate) mod preview;
mod solver;
pub(crate) use solver::{ModuleKey, Pin};
use solver::{Candidate, CandidateCatalog, Edge, ExistingPins, Version};
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use solver::MAX_CANDIDATES;

pub(crate) const MAX_PLANNING_MANIFEST_BYTES: usize = 16 * 1024;
const RANGE_CAP: usize = 8 * 1024;
const MAX_DOCUMENT_EDGES: usize = 64;

// Ordinary local workspaces use the same stable grammar without receiving
// catalog, policy, acquisition or lock authority.
pub(crate) fn valid_local_requirement(requirement: &str) -> bool {
    requirement.parse::<solver::Requirement>().is_ok()
}

pub(crate) fn local_requirement_matches(requirement: &str, version: &str) -> Option<bool> {
    Some(requirement.parse::<solver::Requirement>().ok()?.matches(version.parse::<Version>().ok()?))
}

/// A pure result, not a writer or an authority for a future operation. No
/// serialized prior-plan input is admitted by this slice.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct OfflineRangePlan {
    request_sha256: [u8; 32],
    requirements_sha256: [u8; 32],
    admitted_snapshot_sha256: [u8; 32],
    selected: ExistingPins,
}

impl OfflineRangePlan {
    pub(crate) fn request_sha256(&self) -> &[u8; 32] { &self.request_sha256 }
    pub(crate) fn selections(&self) -> impl Iterator<Item = (&ModuleKey, &Pin)> { self.selected.iter() }
}

/// A v1 range input is strict bounded TOML: version = 1 and an optional
/// [dependencies.<alias>] table with origin, [subdir], module, requirement.
/// A release must explicitly include v1 under package.metadata.wang_resolve
/// in its authenticated raw wang.toml, even for an empty leaf graph.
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
    metadata: Option<PackagePlanningMetadata>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PackagePlanningMetadata {
    wang_resolve: RangeDocument,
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
    convert_ranges(document)
}

fn convert_ranges(document: RangeDocument) -> Result<BTreeMap<String, Edge>, String> {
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

fn read_authored_range_manifest(
    manifest_bytes: &[u8],
) -> Result<(String, String, BTreeMap<String, Edge>), String> {
    let manifest: ManifestBinding = toml::from_str(bounded_text(manifest_bytes, MAX_PLANNING_MANIFEST_BYTES)?)
        .map_err(|_| "offline release manifest lacks exact package coordinates")?;
    if !portable_name(&manifest.package.name, true) || !stable_exact_version(&manifest.package.version)
        || !manifest.dependencies.is_empty() || manifest.build.is_some()
    {
        return Err("offline release manifest has invalid coordinates or declares unsupported ordinary edges/hooks".into());
    }
    let metadata = manifest.package.metadata.ok_or("offline release has no explicit v1 planning metadata")?;
    let dependencies = convert_ranges(metadata.wang_resolve)?;
    Ok((manifest.package.name, manifest.package.version, dependencies))
}

/// Syntax only. The held exporter checks source separately and packs the
/// original bytes. This never issues or imports a release or binds an origin.
pub(crate) fn validate_authored_range_manifest(manifest_bytes: &[u8]) -> Result<(), String> {
    read_authored_range_manifest(manifest_bytes).map(|_| ())
}

/// Activation refuses the exact reserved marker, even if malformed or
/// empty, rather than treating it as an absent ordinary dependency graph.
/// Parse TOML key identity, not substring spelling or marker validity.
pub(crate) fn require_ordinary_leaf_without_range_metadata(manifest_bytes: &[u8]) -> Result<(), &'static str> {
    let raw = std::str::from_utf8(manifest_bytes).map_err(|_| "selected manifest is not UTF-8")?;
    let manifest: toml::Value = toml::from_str(raw).map_err(|_| "selected manifest is invalid")?;
    if manifest.get("package").and_then(|package| package.get("metadata"))
        .and_then(|metadata| metadata.get("wang_resolve")).is_some()
    {
        return Err("range-planning metadata is not an ordinary portable leaf or activation grant");
    }
    Ok(())
}

// Installed content still needs an independent typed account proof. Neither
// this parser nor a successful authored/exported frame can issue that proof.
fn admit_member(
    release: &ReleasePin, actual_tree: &[u8; 32], manifest_bytes: &[u8],
) -> Result<(ModuleKey, Candidate), String> {
    if release.content_digest() != actual_tree {
        return Err("approved offline release does not match the held tree".into());
    }
    let (name, authored_version, dependencies) = read_authored_range_manifest(manifest_bytes)?;
    let route = release.route();
    if name != route.module() || authored_version != route.version() {
        return Err("offline release manifest does not match its approved coordinates".into());
    }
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
    let admitted_snapshot_sha256 = preview::snapshot_digest(inputs.values().flatten()
        .map(|candidate| *candidate.release.release_sha256()).collect());
    Ok(OfflineRangePlan { request_sha256: Sha256::digest(request).into(),
        requirements_sha256: preview::requirements_digest(root), admitted_snapshot_sha256, selected })
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use super::account_policy::{PendingAccountRelease, VerifiedAccountPolicyRead};
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use crate::manifest::store::HeldRangeInputs;

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct ApprovedInstalledRange<'a, 'lease, 'store> {
    pub(crate) pending: &'a PendingAccountRelease<'lease>,
    pub(crate) fresh: &'a VerifiedAccountPolicyRead<'lease>,
    pub(crate) metadata: &'a HeldRangeInputs<'store>,
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
#[derive(Debug)]
pub(crate) enum InstalledPreviewError { Approval, Store, Resolve(String) }

/// No path or metadata can become release authority here. Each candidate
/// consumes a fresh verified same-session account observation. Exact index
/// and manifest custody survive the successful callback; no source payload
/// is validated/read and no caller may use this plan to authorize loading.
/// The supplied snapshot is finite; it makes no claim over all upstream tags.
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn plan_approved_installed<T>(
    request: &[u8], scope: &preview::PreviewScope, sources: &[ApprovedInstalledRange<'_, '_, '_>],
    emit: impl FnOnce(&[u8]) -> T,
) -> Result<T, InstalledPreviewError> {
    use InstalledPreviewError as Error;
    if sources.is_empty() || sources.len() > MAX_CANDIDATES || scope.roots.is_empty() {
        return Err(Error::Resolve("approved offline release or root count out of range".into()));
    }
    let mut catalog = CandidateCatalog::new();
    for source in sources {
        source.fresh.require_separate_range_inputs(source.metadata).map_err(|_| Error::Approval)?;
        let approved = source.pending.recheck(source.fresh).map_err(|_| Error::Approval)?;
        let actual = source.metadata.content_id();
        let (key, candidate) = admit_member(approved.pin(), actual.as_bytes(), source.metadata.manifest_bytes())
            .map_err(Error::Resolve)?;
        catalog.entry(key).or_default().push(candidate);
    }
    let plan = solve_parsed(request, &scope.roots, &catalog, None, false).map_err(Error::Resolve)?;
    let bytes = scope.encode_response(&plan).map_err(Error::Resolve)?;
    for source in sources {
        source.metadata.check().map_err(|_| Error::Store)?;
    }
    Ok(emit(&bytes))
}

#[cfg(test)]
mod tests;
