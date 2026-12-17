//! Pure versioned capsule intent and plan preview schema. Parsing does
//! not open a path, acquire a store handle, or produce approved release
//! evidence. A response requires the solver's independently admitted plan.
use super::{bounded_text, convert_ranges, Edge, GitModuleRoute, OfflineRangePlan, PortableHttpsOrigin,
    RangeDependency, RangeDocument};
use crate::manifest::{portable_release::GitReleaseClaims, store::ContentId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const MAX_RESOLVE_CAPSULE_BYTES: usize = 24 * 1024;
const MAX_CANDIDATES: usize = 8;
const MAX_RESPONSE_BYTES: usize = 16 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCapsule {
    version: u8,
    dependencies: BTreeMap<String, RangeDependency>,
    candidates: Vec<WireCandidate>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireCandidate {
    origin: String,
    #[serde(default)]
    subdir: String,
    module: String,
    version: String,
    raw_tag: String,
    peeled_commit: String,
    content_id: String,
    release_sha256: String,
}

/// All three fields are claims. In particular a self-consistent transcript
/// digest does not bypass the native per-route account approval.
pub(crate) struct CandidateIntent {
    pub(crate) route: GitModuleRoute,
    pub(crate) content_id: ContentId,
    pub(crate) claims: GitReleaseClaims,
}

pub(crate) struct PreviewIntent {
    scope: PreviewScope,
    candidates: Vec<CandidateIntent>,
}

/// Only a typed parsed selection request, not account/store authority.
/// Keep these roots and exact expected snapshot together through admission.
pub(crate) struct PreviewScope {
    pub(super) roots: BTreeMap<String, Edge>,
    requirements_sha256: [u8; 32],
    declared_snapshot_sha256: [u8; 32],
    candidate_count: usize,
}

impl PreviewIntent {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, String> {
        let wire: WireCapsule = toml::from_str(bounded_text(bytes, MAX_RESOLVE_CAPSULE_BYTES)?)
            .map_err(|_| "invalid offline range capsule")?;
        if wire.version != 1 || wire.dependencies.is_empty()
            || !(1..=MAX_CANDIDATES).contains(&wire.candidates.len())
        {
            return Err("unsupported offline range capsule version or request count".into());
        }
        let roots = convert_ranges(RangeDocument { version: wire.version, dependencies: wire.dependencies })?;
        let mut seen = BTreeSet::new();
        let mut candidates = Vec::with_capacity(wire.candidates.len());
        let mut transcripts = Vec::with_capacity(wire.candidates.len());
        for row in wire.candidates {
            let origin = PortableHttpsOrigin::parse(&row.origin).map_err(|_| "invalid candidate origin")?;
            let route = GitModuleRoute::new(origin, &row.subdir, &row.module, &row.version)
                .map_err(|_| "invalid exact candidate route")?;
            if !seen.insert(route.clone()) { return Err("duplicate candidate route and version".into()); }
            let content_id = ContentId::parse(&row.content_id).map_err(|_| "invalid candidate content identity")?;
            let claims = GitReleaseClaims::new(route.clone(), &route.stable_ref(), &row.raw_tag,
                &row.peeled_commit, *content_id.as_bytes()).map_err(|_| "invalid candidate Git identity")?;
            let expected = parse_transcript(&row.release_sha256)?;
            if claims.transcript_sha256() != expected {
                return Err("candidate transcript does not match the exact declared release".into());
            }
            candidates.push(CandidateIntent { route, content_id, claims });
            transcripts.push(expected);
        }
        // Stable independent of untrusted array order. The solver's version
        // preference is still the existing SemVer algorithm, not this order.
        candidates.sort_unstable_by(|left, right| left.route.cmp(&right.route));
        let scope = PreviewScope { requirements_sha256: requirements_digest(&roots),
            declared_snapshot_sha256: snapshot_digest(transcripts), candidate_count: candidates.len(), roots };
        Ok(Self { scope, candidates })
    }

    pub(crate) fn into_parts(self) -> (PreviewScope, Vec<CandidateIntent>) {
        (self.scope, self.candidates)
    }
}

fn parse_transcript(text: &str) -> Result<[u8; 32], String> {
    let mut expected = [0; 32];
    if text.len() != 64 || !text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        || hex::decode_to_slice(text, &mut expected).is_err() || expected == [0; 32]
    {
        return Err("invalid exact expected release transcript SHA-256".into());
    }
    Ok(expected)
}

pub(super) fn requirements_digest(roots: &BTreeMap<String, Edge>) -> [u8; 32] {
    fn field(hash: &mut Sha256, text: &str) {
        hash.update((text.len() as u32).to_be_bytes());
        hash.update(text.as_bytes());
    }
    let mut hash = Sha256::new();
    hash.update(b"wang-offline-range-requirements/1\0");
    hash.update((roots.len() as u32).to_be_bytes());
    for (alias, edge) in roots {
        let (origin, subdir, module) = edge.target.coordinates();
        for text in [alias.as_str(), origin, subdir, module] { field(&mut hash, text); }
        field(&mut hash, &edge.requirement.to_string());
    }
    hash.finalize().into()
}

pub(super) fn snapshot_digest(mut transcripts: Vec<[u8; 32]>) -> [u8; 32] {
    transcripts.sort_unstable();
    let mut hash = Sha256::new();
    hash.update(b"wang-offline-range-release-snapshot/1\0");
    hash.update((transcripts.len() as u32).to_be_bytes());
    for digest in transcripts { hash.update(digest); }
    hash.finalize().into()
}

#[derive(Serialize)]
struct PreviewResult {
    format: &'static str,
    scope: &'static str,
    applied: bool,
    writes: bool,
    requirements_sha256: String,
    snapshot_sha256: String,
    admitted_candidates: usize,
    selections: Vec<PreviewPin>,
}

#[derive(Serialize)]
struct PreviewPin {
    origin: String,
    subdir: String,
    module: String,
    version: String,
    full_ref: String,
    raw_tag: String,
    peeled_commit: String,
    content_id: String,
    release_sha256: String,
    package_manifest_sha256: String,
}

impl PreviewScope {
    /// Reconcile a solved plan with the full caller-declared snapshot, not
    /// only its winning releases. Parsing alone cannot produce a response.
    /// Result bytes are staged in memory; the native caller owns held
    /// handles through actual stdout. No wire input can be a lock or grant.
    pub(crate) fn encode_response(&self, plan: &OfflineRangePlan) -> Result<Vec<u8>, String> {
        if self.requirements_sha256 != plan.requirements_sha256
            || self.declared_snapshot_sha256 != plan.admitted_snapshot_sha256
            || plan.selected.is_empty() || plan.selected.len() > self.candidate_count
        {
            return Err("solved data does not match the exact offline preview scope".into());
        }
        let selections = plan.selections().map(|(_, pin)| {
            let release = pin.release();
            let route = release.route();
            PreviewPin { origin: route.origin().as_str().into(), subdir: route.subdir().into(),
                module: route.module().into(), version: route.version().into(),
                full_ref: release.full_ref().into(), raw_tag: release.raw_tag().into(),
                peeled_commit: release.commit().into(), content_id: hex::encode(release.content_digest()),
                release_sha256: hex::encode(release.release_sha256()),
                package_manifest_sha256: hex::encode(pin.manifest_sha256()) }
        }).collect();
        let result = PreviewResult { format: "wang-offline-range-preview/1",
            scope: "explicit-approved-installed-snapshot", applied: false, writes: false,
            requirements_sha256: hex::encode(plan.requirements_sha256),
            snapshot_sha256: hex::encode(plan.admitted_snapshot_sha256),
            admitted_candidates: self.candidate_count, selections };
        let mut bytes = serde_json::to_vec(&result).map_err(|_| "cannot encode offline range preview")?;
        if bytes.len() >= MAX_RESPONSE_BYTES { return Err("offline range preview exceeds response bound".into()); }
        bytes.push(b'\n');
        Ok(bytes)
    }
}
