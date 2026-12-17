//! Private pinning and activation planning for a portable Git-origin module
//! release. Content identity, origin approval and actual installed source
//! custody are separate. This module never opens a path, fetches, extracts,
//! runs a checker, writes a lock, or enables a module. A future writer must
//! hold the actual project and tree, check the complete ordinary source
//! graph and policy, then recheck the readset at atomic lock publication.

use sha2::{Digest, Sha256};

const MANIFEST_BYTES: usize = 64 * 1024;
const PREVIOUS_LOCK_BYTES: usize = 1024 * 1024;
const ORIGIN_BYTES: usize = 512;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Refusal {
    Origin,
    Route,
    GitIdentity,
    Tree,
    Approval,
    Alias,
    Snapshot,
    StaleProject,
}

/// Lexical HTTPS Git-origin identity with a lowercase, dotted DNS-style
/// host and a letter-led final label. It does not resolve DNS or authorize
/// network access. It names the source even for an offline copy, not where
/// the copy was found. Non-Git origins need separate typed authority.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct PortableHttpsOrigin(String);

impl PortableHttpsOrigin {
    pub(crate) fn parse(source: &str) -> Result<Self, Refusal> {
        if source.len() > ORIGIN_BYTES {
            return Err(Refusal::Origin);
        }
        let (host, repo) = source.strip_prefix("https://")
            .and_then(|rest| rest.split_once('/')).ok_or(Refusal::Origin)?;
        if host.len() > 253 || !host.contains('.') || !host.split('.').all(canonical_host_label)
            || !host.rsplit('.').next()
                .is_some_and(|label| label.as_bytes().first().is_some_and(u8::is_ascii_lowercase))
            || !super::valid_member_subdir(repo)
            || repo.rsplit('/').next().is_some_and(|leaf| leaf.to_ascii_lowercase().ends_with(".git"))
        {
            return Err(Refusal::Origin);
        }
        // No rewrite or equivalence relation: no credentials, query,
        // explicit ports, escapes, arbitrary protocols or local path aliases.
        Ok(Self(source.to_owned()))
    }

    pub(crate) fn as_str(&self) -> &str { &self.0 }
}

fn canonical_host_label(label: &str) -> bool {
    let endpoint = |b: &u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    label.len() <= 63 && label.as_bytes().first().is_some_and(endpoint)
        && label.as_bytes().last().is_some_and(endpoint)
        && label.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub(in crate::manifest) fn stable_exact_version(text: &str) -> bool {
    // First slice matches stable X.Y.Z tags only. This is not a version
    // range, precedence or resolver implementation.
    if text.len() > 62 {
        return false;
    }
    let mut parts = text.split('.');
    (0..3).all(|_| parts.next().is_some_and(|part| {
        !part.is_empty() && part.len() <= 20 && (part.len() == 1 || !part.starts_with('0'))
            && part.bytes().all(|b| b.is_ascii_digit()) && part.parse::<u64>().is_ok()
    })) && parts.next().is_none()
}

pub(in crate::manifest) fn portable_name(name: &str, hyphen: bool) -> bool {
    name.len() <= 64 && name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()
            || b == b'_' || (hyphen && b == b'-'))
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct GitModuleRoute {
    origin: PortableHttpsOrigin,
    subdir: String,
    module: String,
    version: String,
}

impl GitModuleRoute {
    pub(crate) fn new(
        origin: PortableHttpsOrigin, subdir: &str, module: &str, version: &str,
    ) -> Result<Self, Refusal> {
        if (!subdir.is_empty() && !super::valid_member_subdir(subdir))
            || !portable_name(module, true) || !stable_exact_version(version)
        {
            return Err(Refusal::Route);
        }
        Ok(Self { origin, subdir: subdir.to_owned(), module: module.to_owned(), version: version.to_owned() })
    }

    pub(crate) fn origin(&self) -> &PortableHttpsOrigin { &self.origin }
    pub(crate) fn subdir(&self) -> &str { &self.subdir }
    pub(crate) fn module(&self) -> &str { &self.module }
    pub(crate) fn version(&self) -> &str { &self.version }

    fn stable_ref(&self) -> String {
        if self.subdir.is_empty() {
            format!("refs/tags/v{}", self.version)
        } else {
            format!("refs/tags/{}/v{}", self.subdir, self.version)
        }
    }
}

fn exact_git_object(object: &str) -> bool {
    matches!(object.len(), 40 | 64)
        && object.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        && object.bytes().any(|b| b != b'0')
}

/// Untrusted logical metadata. The normalized tree ID is not a signature,
/// a disk owner, an approved route, or proof Git validated the pack.
pub(crate) struct GitReleaseClaims {
    route: GitModuleRoute,
    full_ref: String,
    raw_tag: String,
    commit: String,
    tree: [u8; 32],
}

impl GitReleaseClaims {
    pub(crate) fn new(
        route: GitModuleRoute, full_ref: &str, raw_tag: &str, commit: &str, tree: [u8; 32],
    ) -> Result<Self, Refusal> {
        if full_ref != route.stable_ref().as_str()
            || !full_ref.strip_prefix("refs/tags/").is_some_and(super::valid_lock_ref_name)
            || raw_tag.len() != commit.len() || !exact_git_object(raw_tag) || !exact_git_object(commit)
        {
            return Err(Refusal::GitIdentity);
        }
        if tree == [0; 32] {
            return Err(Refusal::Tree);
        }
        Ok(Self { route, full_ref: full_ref.to_owned(), raw_tag: raw_tag.to_owned(), commit: commit.to_owned(), tree })
    }

    fn transcript_sha256(&self) -> [u8; 32] {
        // Fixed digest transcript, not a manifest, lockfile or archive wire
        // format. Bounded NBO lengths make field separation unambiguous.
        let mut digest = Sha256::new();
        digest.update(b"wang-portable-git-release/1\0");
        for field in [self.route.origin.as_str(), self.route.subdir.as_str(), self.route.module.as_str(),
            self.route.version.as_str(), self.full_ref.as_str(), self.raw_tag.as_str(), self.commit.as_str()]
        {
            digest.update((field.len() as u32).to_be_bytes());
            digest.update(field.as_bytes());
        }
        digest.update(self.tree);
        digest.finalize().into()
    }

    pub(crate) fn admit(self, expected: &IndependentReleasePin) -> Result<ApprovedGitRelease, Refusal> {
        if self.route != expected.route || self.transcript_sha256() != expected.release_sha256 {
            return Err(Refusal::Approval);
        }
        Ok(ApprovedGitRelease {
            row: ReleasePin {
                route: self.route, full_ref: self.full_ref, raw_tag: self.raw_tag, commit: self.commit,
                content_digest: self.tree, release_sha256: expected.release_sha256,
            },
        })
    }
}

/// Reserved for a separately authenticated policy capability. There is
/// deliberately no production issuer yet. A bundle, sidecar, file path,
/// content hash or app publisher key cannot construct this pin.
pub(crate) struct IndependentReleasePin {
    route: GitModuleRoute,
    release_sha256: [u8; 32],
}

#[cfg(test)]
impl IndependentReleasePin {
    fn from_fixture(
        route: GitModuleRoute, release_sha256: [u8; 32],
    ) -> Result<Self, Refusal> {
        if release_sha256 == [0; 32] { return Err(Refusal::Approval); }
        Ok(Self { route, release_sha256 })
    }
}

/// Approval covers these logical bytes only; deliberately no conversion to
/// installed authority, checked archive, project module grant or writer.
pub(crate) struct ApprovedGitRelease {
    row: ReleasePin,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReleasePin {
    route: GitModuleRoute,
    full_ref: String,
    raw_tag: String,
    commit: String,
    content_digest: [u8; 32],
    release_sha256: [u8; 32],
}

impl ReleasePin {
    pub(crate) fn route(&self) -> &GitModuleRoute { &self.route }
    pub(crate) fn full_ref(&self) -> &str { &self.full_ref }
    pub(crate) fn raw_tag(&self) -> &str { &self.raw_tag }
    pub(crate) fn commit(&self) -> &str { &self.commit }
    /// Expected normalized tree digest. Compare it with the ContentId of
    /// an actually held module tree, never with another supplied label.
    /// Equality binds content only; it does not establish origin, project
    /// authorization or permission to load it.
    pub(crate) fn content_digest(&self) -> &[u8; 32] { &self.content_digest }
    pub(crate) fn release_sha256(&self) -> &[u8; 32] { &self.release_sha256 }
}

impl ApprovedGitRelease {
    pub(crate) fn pin(&self) -> &ReleasePin { &self.row }
}

#[derive(Eq, PartialEq)]
struct Stamp {
    count: usize,
    sha256: [u8; 32],
}

impl Stamp {
    fn new(bytes: &[u8]) -> Self {
        Self { count: bytes.len(), sha256: Sha256::digest(bytes).into() }
    }
}

/// Logical freshness for the exact app manifest and observed lock bytes,
/// captured before preparation. Absence is not an empty file. The later
/// writer must also authenticate the physical root, existing lock format,
/// and actual checked source/permission readset; this is not a disk CAS.
pub(crate) struct ProjectLockSnapshot {
    app: Stamp,
    existing_lock: Option<Stamp>,
}

impl ProjectLockSnapshot {
    pub(crate) fn capture(manifest: &[u8], existing_lock: Option<&[u8]>) -> Result<Self, Refusal> {
        if manifest.is_empty() || manifest.len() > MANIFEST_BYTES
            || existing_lock.is_some_and(|bytes| bytes.len() > PREVIOUS_LOCK_BYTES)
        {
            return Err(Refusal::Snapshot);
        }
        Ok(Self { app: Stamp::new(manifest), existing_lock: existing_lock.map(Stamp::new) })
    }
}

/// Explicit invocation is a separate step from import/admission. Only the
/// caller that resolved this exact dependency in the target project supplies
/// it. It is an intention, not implicit authorization from project text.
pub(crate) struct ExplicitProjectEnable<'a> {
    pub(crate) alias: &'a str,
    pub(crate) exact_route: &'a GitModuleRoute,
    pub(crate) exact_release_sha256: &'a [u8; 32],
}

/// Logical row only: no paths, credentials, environment, scope inferred
/// from a filename, lockfile format, owner mutation, or execution endpoint.
pub(crate) struct ProjectBindingPlan {
    alias: String,
    pin: ReleasePin,
    snapshot: ProjectLockSnapshot,
}

impl ProjectBindingPlan {
    pub(crate) fn prepare(
        snapshot: ProjectLockSnapshot, request: ExplicitProjectEnable<'_>, admitted: &ApprovedGitRelease,
    ) -> Result<Self, Refusal> {
        if !portable_name(request.alias, false) || crate::builtin_packages::lookup(request.alias).is_some() {
            return Err(Refusal::Alias);
        }
        let pin = admitted.pin();
        if request.exact_route != pin.route() || request.exact_release_sha256 != pin.release_sha256() {
            return Err(Refusal::Approval);
        }
        Ok(Self { alias: request.alias.to_owned(), pin: pin.clone(), snapshot })
    }

    pub(crate) fn alias(&self) -> &str { &self.alias }
    pub(crate) fn pin(&self) -> &ReleasePin { &self.pin }

    pub(crate) fn verify_current(&self, manifest: &[u8], existing_lock: Option<&[u8]>) -> Result<(), Refusal> {
        let now = ProjectLockSnapshot::capture(manifest, existing_lock).map_err(|_| Refusal::StaleProject)?;
        if self.snapshot.app != now.app || self.snapshot.existing_lock != now.existing_lock {
            return Err(Refusal::StaleProject);
        }
        Ok(())
    }
}

pub(crate) mod account_policy;
pub(crate) mod range_plan;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) mod activation_lock;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) mod offline_input;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) mod offline_store;

#[cfg(test)]
mod tests;
