//! Read-side policy for explicitly approved exact Git releases. The
//! canonical row format and matching rules grant nothing on their own.
//! Policy reads must eventually be issued only by the independent account
//! boundary, not from a store, bundle, project, environment variable or lock.

use super::{ApprovedGitRelease, GitModuleRoute, GitReleaseClaims, IndependentReleasePin,
    PortableHttpsOrigin, Refusal};
use std::{cell::Cell, collections::BTreeMap};

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
mod windows;

const HEADER: &str = "wang-module-approved-git-releases/1\n";
const MAX_POLICY_BYTES: usize = 128 * 1024;
const MAX_ROWS: usize = 256;

struct PolicyRows(BTreeMap<GitModuleRoute, [u8; 32]>);

impl PolicyRows {
    fn parse(raw: &[u8]) -> Result<Self, Refusal> {
        if raw.len() > MAX_POLICY_BYTES || !raw.is_ascii() {
            return Err(Refusal::Approval);
        }
        let body = std::str::from_utf8(raw).map_err(|_| Refusal::Approval)?
            .strip_prefix(HEADER).ok_or(Refusal::Approval)?;
        // An empty body is the intentional deny-all policy. A nonempty
        // body must be entirely LF-terminated, without blank/comment rows.
        let mut rows = BTreeMap::new();
        for line in body.split_inclusive('\n') {
            if rows.len() == MAX_ROWS {
                return Err(Refusal::Approval);
            }
            let line = line.strip_suffix('\n').ok_or(Refusal::Approval)?;
            let mut fields = line.split('\t');
            let (Some(origin), Some(subdir), Some(module), Some(version), Some(digest)) =
                (fields.next(), fields.next(), fields.next(), fields.next(), fields.next())
            else { return Err(Refusal::Approval); };
            if fields.next().is_some() || digest.len() != 64
                || !digest.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            {
                return Err(Refusal::Approval);
            }
            let origin = PortableHttpsOrigin::parse(origin).map_err(|_| Refusal::Approval)?;
            let route = GitModuleRoute::new(origin, subdir, module, version).map_err(|_| Refusal::Approval)?;
            if rows.last_key_value().is_some_and(|(prev, _)| prev >= &route) {
                return Err(Refusal::Approval);
            }
            let mut sha = [0; 32];
            hex::decode_to_slice(digest, &mut sha).map_err(|_| Refusal::Approval)?;
            if sha == [0; 32] { return Err(Refusal::Approval); }
            rows.insert(route, sha);
        }
        Ok(Self(rows))
    }

    fn get(&self, route: &GitModuleRoute) -> Result<[u8; 32], Refusal> {
        self.0.get(route).copied().ok_or(Refusal::Approval)
    }
}

/// Existing-only account-policy session. Win64 may issue it only from
/// held, independently provisioned operator custody; other hosts remain
/// unissued. No route, input bytes or store setting substitutes for it.
pub(crate) struct AccountPolicyLease {
    // Invalidate old observations even if the next native read is refused.
    // None permanently denies further observations after exhaustion.
    latest_observation: Cell<Option<u64>>,
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    held: windows::HeldPolicySlot,
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
impl AccountPolicyLease {
    pub(crate) fn open_current_route(route: &GitModuleRoute) -> Result<Self, Refusal> {
        let held = windows::HeldPolicySlot::open(route)?;
        Ok(Self { latest_observation: Cell::new(Some(0)), held })
    }

    pub(crate) fn observe(&self) -> Result<VerifiedAccountPolicyRead<'_>, Refusal> {
        use sha2::{Digest, Sha256};
        let next = self.latest_observation.get().and_then(|n| n.checked_add(1));
        self.latest_observation.set(next);
        let observation = next.ok_or(Refusal::Approval)?;
        let raw = self.held.read()?;
        let rows = PolicyRows::parse(&raw)?;
        if rows.0.len() != 1 { return Err(Refusal::Approval); }
        rows.get(self.held.route())?;
        Ok(VerifiedAccountPolicyRead {
            lease: self, observation, used_for_recheck: Cell::new(false),
            fingerprint: Sha256::digest(&raw).into(), rows,
        })
    }
}

/// A bounded snapshot from the held account-policy session. Neither this
/// value nor its lease has a raw production constructor. Keeping the read
/// private also prevents interpreting arbitrary parsed rows as a capability.
pub(crate) struct VerifiedAccountPolicyRead<'lease> {
    lease: &'lease AccountPolicyLease,
    observation: u64,
    used_for_recheck: Cell<bool>,
    fingerprint: [u8; 32],
    rows: PolicyRows,
}

impl<'lease> VerifiedAccountPolicyRead<'lease> {
    fn usable(&self) -> bool {
        self.lease.latest_observation.get() == Some(self.observation)
            && !self.used_for_recheck.get()
    }

    pub(crate) fn check_claims(
        &self,
        claims: GitReleaseClaims,
    ) -> Result<PendingAccountRelease<'lease>, Refusal> {
        if !self.usable() { return Err(Refusal::Approval); }
        let route = claims.route.clone();
        let release_sha256 = self.rows.get(&route)?;
        let release = claims.admit(&IndependentReleasePin { route, release_sha256 })?;
        Ok(PendingAccountRelease { lease: self.lease, initial_observation: self.observation,
            fingerprint: self.fingerprint, release })
    }
}

/// A policy match retained for local staging. Obtaining the approved pin
/// for use requires a strictly newer, latest, unused observation of the
/// exact held policy in the same session. This is reader-side issuance
/// only; ordering does not establish live revocation or prove the held
/// tree, project/source, permissions or lock.
pub(crate) struct PendingAccountRelease<'lease> {
    lease: &'lease AccountPolicyLease,
    initial_observation: u64,
    fingerprint: [u8; 32],
    release: ApprovedGitRelease,
}

impl PendingAccountRelease<'_> {
    pub(crate) fn recheck<'read>(
        &'read self, current: &'read VerifiedAccountPolicyRead<'_>,
    ) -> Result<&'read ApprovedGitRelease, Refusal> {
        if !std::ptr::eq(self.lease, current.lease)
            || current.observation <= self.initial_observation
            || !current.usable()
            || self.fingerprint != current.fingerprint
            || current.rows.get(self.release.pin().route())? != *self.release.pin().release_sha256()
        {
            return Err(Refusal::Approval);
        }
        current.used_for_recheck.set(true);
        Ok(&self.release)
    }
}
