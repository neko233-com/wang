//! Read-side policy for explicitly approved exact Git releases. The
//! canonical row format and matching rules grant nothing on their own.
//! Policy reads must eventually be issued only by the independent account
//! boundary, not from a store, bundle, project, environment variable or lock.

use super::{ApprovedGitRelease, GitModuleRoute, GitReleaseClaims, IndependentReleasePin,
    PortableHttpsOrigin, Refusal};
use std::{cell::Cell, collections::BTreeMap};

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

/// Opaque account-policy session, deliberately unissued by production code.
/// A real issuer must hold the account-approved policy root and ordinary
/// policy file, verify owner and write/delete authority on the held lineage,
/// and supply bounded fresh reads from the same authorized session. A
/// configured directory, lexical path, platform identity string or parsed
/// policy is not a substitute. The private seal is not an ACL verifier.
pub(crate) struct AccountPolicyLease {
    // An eventual issuer must also own actual filesystem custody. Each
    // read attempt advances this sequence before inspecting the held file.
    // None permanently denies further observations after exhaustion.
    latest_observation: Cell<Option<u64>>,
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
/// exact policy in the same session. This source admits no operator-policy
/// issuer yet. Ordering does not imply live revocation or a
/// guarantee about the held tree, project/source, permissions or lock.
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
