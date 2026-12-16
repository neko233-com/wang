//! Host-transaction contract, not a filesystem implementation. No guest
//! privileges, authority provisioning, power-loss guarantee, or VM effects.
#![allow(dead_code)] // A real isolated Win64 host must supply the lease/store.

#[cfg(test)]
pub(crate) mod file_fixture;

use super::{Authority, Enrollment, Record, Refusal, RECORD_BYTES};
use sha2::{Digest, Sha256};

/// The independently protected, always-present authority slot. Fresh must
/// have been explicitly provisioned; NotFound/corruption is a read failure.
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Slot {
    Fresh,
    Enrolled([u8; RECORD_BYTES]),
}

pub(crate) struct Unavailable;

/// One live exclusive owner lease from prepare through observation.
/// A real adapter must protect the slot from external writers, pin stable
/// directory/lock identity, reject ambiguous reads, and not reacquire by
/// pathname between operations. A Rust borrow alone provides none of this.
pub(crate) trait Lease {
    fn slot(&mut self) -> Result<Slot, Unavailable>;
    /// One held plain local object, bounded at the transport limit plus one.
    fn wire(&mut self, digest: &[u8; 32], max_bytes: usize) -> Result<Vec<u8>, Unavailable>;
    /// Verify/stage exact immutable bytes without overwriting existing content
    /// or changing the slot. Success means the bounded exact wire is visible
    /// under this digest before slot publication can be attempted.
    fn stage(&mut self, digest: &[u8; 32], exact_wire: &[u8]) -> Result<(), Unavailable>;
    /// Exactly one conditional replacement of the authority slot. The result
    /// is advisory; check the observed slot and wire while still holding the
    /// same lease. Never repair with a second write on an uncertain result.
    fn replace(&mut self, expected: &Slot, next: &Slot) -> Result<(), Unavailable>;
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum PrepareError {
    StalePrior,
    Unavailable,
    Refused(Refusal),
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Committed,
    NotCommitted,
    /// Stop the owner; don't publish or continue executing the incumbent on
    /// the assumption that it is authoritative. Recover under a fresh lease.
    Indeterminate,
}

fn max_wire(authority: Authority<'_>) -> usize {
    match authority {
        Authority::Signed(_) => super::super::MAX_PUBLISHER_SNAPSHOT_BYTES,
        Authority::Encrypted(_) => super::super::encrypted::MAX_ENCRYPTED_SNAPSHOT_BYTES,
    }
}

fn recover<'a>(
    lease: &mut impl Lease,
    authority: Authority<'a>,
    trusted: &Slot,
) -> Result<super::Prior<'a>, PrepareError> {
    match trusted {
        Slot::Fresh => authority.recover(Enrollment::Fresh, None, None),
        Slot::Enrolled(bytes) => {
            // This is only an object selector; pointed-to bytes still must
            // match the whole trusted record after transport authentication.
            let wire_digest = bytes[80..].try_into().expect("fixed-width record");
            let wire = lease.wire(wire_digest, max_wire(authority))
                .map_err(|_| PrepareError::Unavailable)?;
            let enrollment = Enrollment::Enrolled {
                expected_record_sha256: Sha256::digest(bytes).into(),
            };
            authority.recover(enrollment, Some(bytes), Some(&wire))
        }
    }.map_err(PrepareError::Refused)
}

/// Private record correlation witness, only from recovered or verified records.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Binding {
    slot: Slot,
    inner: [u8; 32],
    sequence: std::num::NonZeroU64,
}

impl Binding {
    fn from_record(record: &Record) -> Self {
        Self {
            slot: Slot::Enrolled(record.encode()),
            inner: record.inner,
            sequence: std::num::NonZeroU64::new(record.sequence).expect("authenticated release sequence"),
        }
    }

    pub(crate) fn slot(&self) -> Slot { self.slot.clone() }
    pub(crate) fn inner(&self) -> [u8; 32] { self.inner }
    pub(crate) fn sequence(&self) -> std::num::NonZeroU64 { self.sequence }
}

/// The expected pin is explicitly retained by the provisioned host, never
/// inferred from an absent slot, a default path or user-provided archives.
pub(crate) fn reopen(
    lease: &mut impl Lease,
    authority: Authority<'_>,
    expected_record_sha256: [u8; 32],
) -> Result<(Binding, Vec<u8>), PrepareError> {
    let Slot::Enrolled(bytes) = lease.slot().map_err(|_| PrepareError::Unavailable)? else {
        return Err(PrepareError::StalePrior);
    };
    let actual: [u8; 32] = Sha256::digest(bytes).into();
    if actual != expected_record_sha256 { return Err(PrepareError::StalePrior); }
    let selector = bytes[80..].try_into().expect("fixed-width record");
    let wire = lease.wire(selector, max_wire(authority)).map_err(|_| PrepareError::Unavailable)?;
    let prior = authority.recover(
        Enrollment::Enrolled { expected_record_sha256 }, Some(&bytes), Some(&wire),
    ).map_err(PrepareError::Refused)?;
    let binding = prior.active.as_ref().map(Binding::from_record).ok_or(PrepareError::StalePrior)?;
    Ok((binding, wire))
}

#[must_use]
pub(crate) struct Prepared<'lease, 'policy, 'wire, L: Lease> {
    lease: &'lease mut L,
    authority: Authority<'policy>,
    old: Slot,
    incumbent: Option<Binding>,
    candidate: Record,
    wire: &'wire [u8],
}

/// The caller supplies its exact last trusted prior, never one parsed from
/// an offer. This only authenticates and orders an offer: ordinary target,
/// ABI, host ceilings and initialization are the owner's separate checks.
pub(crate) fn prepare<'lease, 'policy, 'wire, L: Lease>(
    lease: &'lease mut L,
    authority: Authority<'policy>,
    expected: &Slot,
    offered_wire: &'wire [u8],
) -> Result<Prepared<'lease, 'policy, 'wire, L>, PrepareError> {
    let old = lease.slot().map_err(|_| PrepareError::Unavailable)?;
    if &old != expected {
        return Err(PrepareError::StalePrior);
    }
    let prior = recover(lease, authority, &old)?;
    let candidate = prior.propose(offered_wire).map_err(PrepareError::Refused)?;
    let incumbent = prior.active.as_ref().map(Binding::from_record);
    Ok(Prepared { lease, authority, old, incumbent, candidate, wire: offered_wire })
}

impl<L: Lease> Prepared<'_, '_, '_, L> {
    pub(crate) fn prior_binding(&self) -> Option<&Binding> { self.incumbent.as_ref() }
    pub(crate) fn candidate_binding(&self) -> Binding { Binding::from_record(&self.candidate) }

    /// Only after successful provisional initialization, before VM image or
    /// any buffered effects publish. Dropping an uncommitted proposal does
    /// not change the store.
    pub(crate) fn commit(self) -> Outcome {
        let new = Slot::Enrolled(self.candidate.encode());
        let staged = self.lease.stage(&self.candidate.wire, self.wire).is_ok();
        if staged {
            let _reported = self.lease.replace(&self.old, &new);
        }
        let Ok(observed) = self.lease.slot() else {
            return Outcome::Indeterminate;
        };
        if observed != self.old && (!staged || observed != new) {
            return Outcome::Indeterminate;
        }
        if recover(self.lease, self.authority, &observed).is_err() {
            return Outcome::Indeterminate;
        }
        if observed == new { Outcome::Committed } else { Outcome::NotCommitted }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wanglib::{publisher::PublisherPolicy, ArchiveTarget};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::collections::BTreeMap;

    #[derive(Default)]
    enum Interrupt {
        #[default]
        Never,
        BeforeSlot,
        AfterSlot,
        Unreadable,
    }

    struct Model {
        slot: Option<Slot>,
        objects: BTreeMap<[u8; 32], Vec<u8>>,
        interrupt: Interrupt,
    }

    impl Lease for Model {
        fn slot(&mut self) -> Result<Slot, Unavailable> {
            self.slot.clone().ok_or(Unavailable)
        }

        fn wire(&mut self, digest: &[u8; 32], max: usize) -> Result<Vec<u8>, Unavailable> {
            self.objects.get(digest).filter(|wire| wire.len() <= max)
                .cloned().ok_or(Unavailable)
        }

        fn stage(&mut self, digest: &[u8; 32], wire: &[u8]) -> Result<(), Unavailable> {
            let object = self.objects.entry(*digest).or_insert_with(|| wire.to_vec());
            if object.as_slice() != wire { return Err(Unavailable); }
            Ok(())
        }

        fn replace(&mut self, expected: &Slot, next: &Slot) -> Result<(), Unavailable> {
            if self.slot.as_ref() != Some(expected) { return Err(Unavailable); }
            match std::mem::take(&mut self.interrupt) {
                Interrupt::Never => { self.slot = Some(next.clone()); Ok(()) }
                Interrupt::BeforeSlot => Err(Unavailable),
                Interrupt::AfterSlot => { self.slot = Some(next.clone()); Err(Unavailable) }
                Interrupt::Unreadable => { self.slot = None; Err(Unavailable) }
            }
        }
    }

    fn signed(key: &Ed25519KeyPair, seq: u64, image: u8) -> Vec<u8> {
        let mut bytes = super::super::super::DOMAIN.to_vec();
        bytes.extend_from_slice(&[1, 4, 6, 3]);
        bytes.extend_from_slice(&seq.to_le_bytes());
        bytes.extend_from_slice(&9u32.to_le_bytes());
        bytes.extend_from_slice(b"gamestableappWANGLIB\x01");
        bytes.push(image);
        let signature = key.sign(&bytes);
        bytes.extend_from_slice(signature.as_ref());
        bytes
    }

    #[test]
    fn observes_prior_or_new_instead_of_trusting_replace_report() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[57; 32]).unwrap();
        let public = key.public_key().as_ref().try_into().unwrap();
        let policy = PublisherPolicy::new(public, "game", "stable", ArchiveTarget::App).unwrap();
        let auth = Authority::Signed(&policy);
        let a = signed(&key, 41, b'A');
        let b = signed(&key, 42, b'B');
        let c = signed(&key, 43, b'C');
        let mut store = Model { slot: None, objects: BTreeMap::new(), interrupt: Interrupt::Never };
        assert_eq!(prepare(&mut store, auth, &Slot::Fresh, &a).err(), Some(PrepareError::Unavailable));
        store.slot = Some(Slot::Fresh); // trusted explicit provisioning
        assert_eq!(prepare(&mut store, auth, &Slot::Fresh, &a).unwrap().commit(), Outcome::Committed);
        let old = store.slot().ok().unwrap();
        assert_eq!(prepare(&mut store, auth, &Slot::Fresh, &b).err(), Some(PrepareError::StalePrior));
        store.interrupt = Interrupt::BeforeSlot;
        assert_eq!(prepare(&mut store, auth, &old, &b).unwrap().commit(), Outcome::NotCommitted);
        assert!(store.slot().ok().as_ref() == Some(&old));
        store.interrupt = Interrupt::AfterSlot;
        assert_eq!(prepare(&mut store, auth, &old, &b).unwrap().commit(), Outcome::Committed);
        let new = store.slot().ok().unwrap();
        assert!(new != old);
        assert_eq!(prepare(&mut store, auth, &new, &a).err(), Some(PrepareError::Refused(Refusal::NotNewer)));

        let digest = Sha256::digest(&c).into();
        store.objects.insert(digest, vec![7]);
        assert_eq!(prepare(&mut store, auth, &new, &c).unwrap().commit(), Outcome::NotCommitted);
        assert_eq!(store.objects.get(&digest).unwrap().as_slice(), &[7]);
        store.objects.remove(&digest);
        store.interrupt = Interrupt::Unreadable;
        assert_eq!(prepare(&mut store, auth, &new, &c).unwrap().commit(), Outcome::Indeterminate);
        assert_eq!(prepare(&mut store, auth, &Slot::Fresh, &a).err(), Some(PrepareError::Unavailable));
    }
}
