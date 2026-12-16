//! Session-only ordering for already authenticated publisher snapshots.
//!
//! Keep one state per protected owner, run ordinary App/ABI/capability
//! admission independently, and serialize state transitions with that
//! owner's mailbox. This module owns no locks and calls no VM or host code.
//! Recreating it on restart is *not* rollback protection across restarts.
//! The scope pins the verified publisher key and audience; key rotation
//! requires a separately trusted floor, not a fresh session counter.

use super::VerifiedPublisherSnapshot;
use sha2::{Digest, Sha256};
use std::{num::NonZeroU64, sync::Arc};

pub(super) fn scope(key: &[u8; 32], lengths: &[u8], audience: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"WANG.publisher.session-scope\0");
    hash.update(key);
    hash.update(lengths);
    hash.update(audience);
    hash.finalize().into()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReleaseStamp {
    sequence: NonZeroU64,
    image: [u8; 32],
}

impl ReleaseStamp {
    pub fn sequence(self) -> NonZeroU64 { self.sequence }
    /// Digest of the exact ordinary archive, independent of transport sealing.
    pub fn image(self) -> [u8; 32] { self.image }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ApplyMode {
    Reload,
    /// A newer authenticated sequence for the same active archive. Advance
    /// the stamp without rerunning any initializers or restarting the VM.
    MetadataOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OrderError {
    WrongScope,
    Stale,
    Replay,
    SequenceConflict,
    Busy,
    WrongAttempt,
    AlreadyApplying,
    NotApplying,
}

/// An opaque reservation, unique across owners and across retries. Dropping
/// this is not cancellation: the owner must explicitly abort its attempt.
#[must_use]
pub struct Attempt(Arc<()>);

struct Pending {
    attempt: Arc<()>,
    stamp: ReleaseStamp,
    applying: bool,
}

pub struct ReleaseOrder {
    scope: [u8; 32],
    committed: ReleaseStamp,
    pending: Option<Pending>,
}

impl ReleaseOrder {
    /// Create this only after successfully initializing the first admitted
    /// archive. Hand this primitive the same authenticated snapshot bytes
    /// that the protected owner admitted; it cannot attest VM installation.
    pub fn after_install(installed: &VerifiedPublisherSnapshot<'_>) -> Self {
        Self {
            scope: installed.session_scope,
            committed: stamp(installed),
            pending: None,
        }
    }

    pub fn committed(&self) -> ReleaseStamp { self.committed }

    /// A first valid offer reserves the slot until commit or explicit abort,
    /// including the period after it leaves the mailbox to be applied.
    pub fn reserve(&mut self, snapshot: &VerifiedPublisherSnapshot<'_>) -> Result<Attempt, OrderError> {
        if snapshot.session_scope != self.scope {
            return Err(OrderError::WrongScope);
        }
        if snapshot.release_sequence.get() < self.committed.sequence.get() {
            return Err(OrderError::Stale);
        }
        if snapshot.release_sequence.get() > self.committed.sequence.get() && self.pending.is_some() {
            return Err(OrderError::Busy);
        }
        self.reserve_stamp(stamp(snapshot))
    }

    fn reserve_stamp(&mut self, stamp: ReleaseStamp) -> Result<Attempt, OrderError> {
        use OrderError::*;
        match stamp.sequence.cmp(&self.committed.sequence) {
            std::cmp::Ordering::Less => return Err(Stale),
            std::cmp::Ordering::Equal => return Err(if stamp.image == self.committed.image {
                Replay
            } else {
                SequenceConflict
            }),
            std::cmp::Ordering::Greater => {}
        }
        if self.pending.is_some() {
            return Err(Busy);
        }
        let attempt = Arc::new(());
        self.pending = Some(Pending { attempt: Arc::clone(&attempt), stamp, applying: false });
        Ok(Attempt(attempt))
    }

    /// Take the first reservation into its applying phase. Keep the token
    /// through the effect, but hold no enclosing mailbox lock over that work.
    pub fn begin(&mut self, attempt: &Attempt) -> Result<ApplyMode, OrderError> {
        let committed = self.committed;
        let pending = self.pending_for(attempt)?;
        if pending.applying {
            return Err(OrderError::AlreadyApplying);
        }
        pending.applying = true;
        Ok(if pending.stamp.image == committed.image {
            ApplyMode::MetadataOnly
        } else {
            ApplyMode::Reload
        })
    }

    /// Advance only after the exact attempt succeeded (or the checked
    /// MetadataOnly update was accepted). Never call after queueing/failure.
    pub fn commit_applied(&mut self, attempt: &Attempt) -> Result<ReleaseStamp, OrderError> {
        let pending = self.pending_for(attempt)?;
        if !pending.applying {
            return Err(OrderError::NotApplying);
        }
        self.committed = pending.stamp;
        self.pending = None;
        Ok(self.committed)
    }

    /// Cancel a reserved offer or report an exact failed/rolled-back apply.
    /// Cannot touch a newer reservation or another owner's state.
    pub fn abort(&mut self, attempt: &Attempt) -> Result<(), OrderError> {
        self.pending_for(attempt)?;
        self.pending = None;
        Ok(())
    }

    fn pending_for(&mut self, attempt: &Attempt) -> Result<&mut Pending, OrderError> {
        self.pending.as_mut().filter(|p| Arc::ptr_eq(&p.attempt, &attempt.0))
            .ok_or(OrderError::WrongAttempt)
    }
}

fn stamp(snapshot: &VerifiedPublisherSnapshot<'_>) -> ReleaseStamp {
    ReleaseStamp {
        sequence: snapshot.release_sequence,
        image: Sha256::digest(snapshot.payload).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wanglib::{publisher::{verify_publisher_snapshot, PublisherPolicy}, ArchiveTarget};
    use ring::signature::{Ed25519KeyPair, KeyPair};

    fn wire(sign: &Ed25519KeyPair, channel: &str, seq: u64, img: u8) -> Vec<u8> {
        let payload = [b'W', b'A', b'N', b'G', b'L', b'I', b'B', 1, img];
        let mut bytes = b"WANG.publisher.snapshot\0".to_vec();
        bytes.extend_from_slice(&[1, 4, channel.len() as u8, 3]);
        bytes.extend_from_slice(&seq.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(b"game");
        bytes.extend_from_slice(channel.as_bytes());
        bytes.extend_from_slice(b"app");
        bytes.extend_from_slice(&payload);
        let sig = sign.sign(&bytes);
        bytes.extend_from_slice(sig.as_ref());
        bytes
    }

    fn use_stream() -> (Ed25519KeyPair, PublisherPolicy<'static>, ReleaseOrder) {
        let key = Ed25519KeyPair::from_seed_unchecked(&[37; 32]).unwrap();
        let public = key.public_key().as_ref().try_into().unwrap();
        let policy = PublisherPolicy::new(public, "game", "stable", ArchiveTarget::App).unwrap();
        let initial = wire(&key, "stable", 8, b'a');
        let order = ReleaseOrder::after_install(&verify_publisher_snapshot(&initial, &policy).unwrap());
        (key, policy, order)
    }

    #[test]
    fn release_order_rejects_stale_equal_and_foreign_audiences() {
        let (key, policy, mut order) = use_stream();
        for (seq, image, error) in [
            (7, b'a', OrderError::Stale),
            (8, b'a', OrderError::Replay),
            (8, b'b', OrderError::SequenceConflict),
        ] {
            let bytes = wire(&key, "stable", seq, image);
            assert_eq!(order.reserve(&verify_publisher_snapshot(&bytes, &policy).unwrap()).err(), Some(error));
        }
        let public = key.public_key().as_ref().try_into().unwrap();
        let beta = PublisherPolicy::new(public, "game", "beta", ArchiveTarget::App).unwrap();
        let bytes = wire(&key, "beta", 9, b'b');
        assert_eq!(order.reserve(&verify_publisher_snapshot(&bytes, &beta).unwrap()).err(), Some(OrderError::WrongScope));
        assert_eq!(order.committed().sequence().get(), 8);
    }

    #[test]
    fn release_order_reserves_through_apply_and_allows_exact_failure_retry() {
        let (key, policy, mut order) = use_stream();
        let candidate = wire(&key, "stable", 9, b'b');
        let next = wire(&key, "stable", 10, b'c');
        let candidate = verify_publisher_snapshot(&candidate, &policy).unwrap();
        let next = verify_publisher_snapshot(&next, &policy).unwrap();
        let first = order.reserve(&candidate).unwrap();
        assert_eq!(order.commit_applied(&first), Err(OrderError::NotApplying));
        assert_eq!(order.reserve(&next).err(), Some(OrderError::Busy));
        assert_eq!(order.begin(&first), Ok(ApplyMode::Reload));
        assert_eq!(order.begin(&first), Err(OrderError::AlreadyApplying));
        assert_eq!(order.reserve(&next).err(), Some(OrderError::Busy));
        order.abort(&first).unwrap();
        let retry = order.reserve(&candidate).unwrap();
        assert_eq!(order.abort(&first), Err(OrderError::WrongAttempt));
        assert_eq!(order.commit_applied(&first), Err(OrderError::WrongAttempt));
        assert_eq!(order.committed().sequence().get(), 8);
        assert_eq!(order.begin(&retry), Ok(ApplyMode::Reload));
        assert_eq!(order.commit_applied(&retry).unwrap().sequence().get(), 9);
        assert_eq!(order.abort(&retry), Err(OrderError::WrongAttempt));
    }

    #[test]
    fn release_order_accepts_signed_reissue_and_does_not_wrap_at_max() {
        let (key, policy, mut order) = use_stream();
        let original = order.committed().image();
        for (seq, image, mode) in [
            (9, b'b', ApplyMode::Reload),
            (10, b'a', ApplyMode::Reload),
            (u64::MAX, b'a', ApplyMode::MetadataOnly),
        ] {
            let bytes = wire(&key, "stable", seq, image);
            let attempt = order.reserve(&verify_publisher_snapshot(&bytes, &policy).unwrap()).unwrap();
            assert_eq!(order.begin(&attempt), Ok(mode));
            assert_eq!(order.commit_applied(&attempt).unwrap().sequence().get(), seq);
        }
        assert_eq!(order.committed().image(), original);
        for (seq, image, error) in [
            (10, b'a', OrderError::Stale),
            (u64::MAX, b'a', OrderError::Replay),
            (u64::MAX, b'b', OrderError::SequenceConflict),
        ] {
            let bytes = wire(&key, "stable", seq, image);
            assert_eq!(order.reserve(&verify_publisher_snapshot(&bytes, &policy).unwrap()).err(), Some(error));
        }
    }
}
