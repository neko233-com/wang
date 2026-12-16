//! Private activation policy, not a store, VM admission or a durability claim.
//! The host must independently protect enrollment and serialize a compare-and-
//! swap from the SAME trusted prior after ordinary archive checks and successful
//! initialization. Neither a record nor its SHA-256 is self-authenticating.
//! Never infer Fresh from absence, read errors, or a restored directory.
#![allow(dead_code)] // Not wired to a durable host transaction yet.

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) mod store;

use super::{
    encrypted::{with_open_publisher_snapshot, EncryptedPublisherPolicy},
    verify_publisher_snapshot, PublisherPolicy, VerifiedPublisherSnapshot,
};
use sha2::{Digest, Sha256};

// Exact v1 bytes: magic/version, scope, nonzero LE sequence, inner and wire
// SHA-256. The wire digest is the sole immutable object pointer, not a path.
const MAGIC: &[u8; 8] = b"WANGACT\x01";
pub(crate) const RECORD_BYTES: usize = 112;

#[derive(Clone, Copy)]
pub(crate) enum Authority<'a> {
    Signed(&'a PublisherPolicy<'a>),
    Encrypted(&'a EncryptedPublisherPolicy<'a>),
}

/// Provided only by independent trusted host state, never the offered files.
/// Unavailable authority is a hard failure, not another enrollment variant.
pub(crate) enum Enrollment {
    Fresh,
    Enrolled { expected_record_sha256: [u8; 32] },
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    InconsistentPrior,
    Authentication,
    NotNewer,
}

/// A proposal, never evidence that an install committed.
pub(crate) struct Record {
    scope: [u8; 32],
    sequence: u64,
    inner: [u8; 32],
    wire: [u8; 32],
}

impl Record {
    pub(crate) fn encode(&self) -> [u8; RECORD_BYTES] {
        let mut bytes = [0; RECORD_BYTES];
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..40].copy_from_slice(&self.scope);
        bytes[40..48].copy_from_slice(&self.sequence.to_le_bytes());
        bytes[48..80].copy_from_slice(&self.inner);
        bytes[80..].copy_from_slice(&self.wire);
        bytes
    }

    pub(crate) fn digest(&self) -> [u8; 32] {
        Sha256::digest(self.encode()).into()
    }
}

impl<'a> Authority<'a> {
    fn authenticate(self, wire: &[u8]) -> Result<Record, Refusal> {
        // Both paths verify framing and size before hashing. The caller cannot
        // pair a verified snapshot with a different storage object.
        let bind = |snapshot: VerifiedPublisherSnapshot<'_>| Record {
            scope: snapshot.session_scope, // verified key + product/channel/target
            sequence: snapshot.release_sequence(),
            inner: Sha256::digest(snapshot.payload()).into(),
            wire: Sha256::digest(wire).into(),
        };
        match self {
            Self::Signed(policy) => verify_publisher_snapshot(wire, policy)
                .map(bind)
                .map_err(|_| Refusal::Authentication),
            Self::Encrypted(policy) => with_open_publisher_snapshot(wire, policy, bind)
                .map_err(|_| Refusal::Authentication),
        }
    }

    /// Cap record ingress at RECORD_BYTES + 1 and object ingress at the
    /// configured transport's bound + 1. Decode by exact canonical comparison
    /// to independently verified data; no persisted field selects authority.
    pub(crate) fn recover(
        self,
        enrollment: Enrollment,
        record: Option<&[u8]>,
        active_wire: Option<&[u8]>,
    ) -> Result<Prior<'a>, Refusal> {
        let active = match (enrollment, record, active_wire) {
            (Enrollment::Fresh, None, None) => None,
            (Enrollment::Enrolled { expected_record_sha256 }, Some(bytes), Some(wire))
                if bytes.len() == RECORD_BYTES =>
            {
                let current = self.authenticate(wire)?;
                if bytes != current.encode().as_slice() || current.digest() != expected_record_sha256 {
                    return Err(Refusal::InconsistentPrior);
                }
                Some(current)
            }
            _ => return Err(Refusal::InconsistentPrior),
        };
        Ok(Prior { authority: self, active })
    }
}

pub(crate) struct Prior<'a> {
    authority: Authority<'a>,
    active: Option<Record>,
}

impl Prior<'_> {
    /// Re-opening is exclusively recover's job. External offers, even the
    /// identical wire, must advance. A higher reissue may reuse old content.
    pub(crate) fn propose(&self, wire: &[u8]) -> Result<Record, Refusal> {
        let next = self.authority.authenticate(wire)?;
        if let Some(old) = &self.active {
            if next.scope != old.scope {
                return Err(Refusal::InconsistentPrior);
            }
            if next.sequence <= old.sequence {
                return Err(Refusal::NotNewer);
            }
        }
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wanglib::{publisher::encrypted::seal_publisher_snapshot, ArchiveTarget};
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn signed(key: &Ed25519KeyPair, seq: u64, image: u8) -> Vec<u8> {
        let mut bytes = super::super::DOMAIN.to_vec();
        bytes.extend_from_slice(&[1, 4, 6, 3]);
        bytes.extend_from_slice(&seq.to_le_bytes());
        bytes.extend_from_slice(&9u32.to_le_bytes());
        bytes.extend_from_slice(b"gamestableappWANGLIB\x01");
        bytes.push(image);
        let signature = key.sign(&bytes);
        bytes.extend_from_slice(signature.as_ref());
        bytes
    }

    fn policy(key: &Ed25519KeyPair, channel: &'static str) -> PublisherPolicy<'static> {
        let public = key.public_key().as_ref().try_into().unwrap();
        PublisherPolicy::new(public, "game", channel, ArchiveTarget::App).unwrap()
    }

    fn enrolled(record: &Record) -> Enrollment {
        Enrollment::Enrolled { expected_record_sha256: record.digest() }
    }

    #[test]
    fn exact_restart_is_not_a_second_offer() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[53; 32]).unwrap();
        let policy = policy(&key, "stable");
        let auth = Authority::Signed(&policy);
        let a = signed(&key, 41, b'A');
        let b = signed(&key, 42, b'B');
        let first = auth.recover(Enrollment::Fresh, None, None).unwrap();
        let ra = first.propose(&a).unwrap();
        let prior = auth.recover(enrolled(&ra), Some(&ra.encode()), Some(&a)).unwrap();
        let rb = prior.propose(&b).unwrap();
        let boot = auth.recover(enrolled(&rb), Some(&rb.encode()), Some(&b)).unwrap();
        for replay in [&a, &b, &signed(&key, 42, b'A')] {
            assert_eq!(boot.propose(replay).err(), Some(Refusal::NotNewer));
        }
        let reissue = boot.propose(&signed(&key, 43, b'A')).unwrap();
        assert_eq!(reissue.inner, ra.inner);
        assert_ne!(reissue.wire, ra.wire);
        assert!(auth.recover(enrolled(&rb), Some(&ra.encode()), Some(&a)).is_err());
        assert!(auth.recover(enrolled(&rb), Some(&rb.encode()), Some(&a)).is_err());
    }

    #[test]
    fn enrolled_never_falls_back_to_first_install() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[54; 32]).unwrap();
        let stable = policy(&key, "stable");
        let auth = Authority::Signed(&stable);
        let wire = signed(&key, 41, b'A');
        let r = auth.recover(Enrollment::Fresh, None, None).unwrap().propose(&wire).unwrap();
        let bytes = r.encode();
        assert!(auth.recover(Enrollment::Fresh, Some(&bytes), Some(&wire)).is_err());
        assert!(auth.recover(enrolled(&r), None, None).is_err());
        assert!(auth.recover(enrolled(&r), None, Some(&wire)).is_err());
        assert!(auth.recover(enrolled(&r), Some(&bytes), None).is_err());
        assert!(auth.recover(enrolled(&r), Some(&bytes[..111]), Some(&wire)).is_err());
        for index in [7, 8, 40, 48, 80] {
            let mut bad = bytes;
            bad[index] ^= 1;
            // Even an internally inconsistent trusted digest cannot make
            // the altered record correspond to the authenticated object.
            let pin = Enrollment::Enrolled { expected_record_sha256: Sha256::digest(bad).into() };
            assert!(auth.recover(pin, Some(&bad), Some(&wire)).is_err());
        }
        let beta = policy(&key, "beta");
        assert!(Authority::Signed(&beta).recover(enrolled(&r), Some(&bytes), Some(&wire)).is_err());
    }

    #[test]
    fn resealed_identical_inner_is_not_the_stored_object() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[55; 32]).unwrap();
        let stable = policy(&key, "stable");
        let encrypted = EncryptedPublisherPolicy::new(&stable, &[9; 32], [2; 16], 1).unwrap();
        let auth = Authority::Encrypted(&encrypted);
        let plain = signed(&key, 42, b'B');
        let wire = seal_publisher_snapshot(&plain, &encrypted).unwrap();
        let other = seal_publisher_snapshot(&plain, &encrypted).unwrap();
        let first = auth.recover(Enrollment::Fresh, None, None).unwrap();
        assert!(first.propose(&plain).is_err());
        let r = first.propose(&wire).unwrap();
        let boot = auth.recover(enrolled(&r), Some(&r.encode()), Some(&wire)).unwrap();
        assert!(auth.recover(enrolled(&r), Some(&r.encode()), Some(&other)).is_err());
        assert_eq!(boot.propose(&other).err(), Some(Refusal::NotNewer));
    }
}
