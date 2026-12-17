//! Optional authentication for an ordinary archive snapshot. This module does
//! not load archives, grant capabilities, or track release/rollback state.
//!
//! V1 signs these exact bytes (no decoding or canonical reserialization):
//! domain ["WANG.publisher.snapshot\0"], version [u8=1], product/channel/target
//! byte lengths [u8 each], release sequence [u64 LE], payload length [u32 LE],
//! product, channel, exact ArchiveTarget tag, and complete ordinary WANGLIB
//! image. A 64-byte Ed25519 signature follows the signed bytes. No key,
//! algorithm selection, or unsigned alternative comes from the envelope.

pub(crate) mod activation_record;
pub mod encrypted;
pub mod session_order;

use super::{ArchiveTarget, MAGIC};
use ring::signature::{UnparsedPublicKey, ED25519};
use std::num::NonZeroU64;

const DOMAIN: &[u8] = b"WANG.publisher.snapshot\0";
const VERSION: u8 = 1;
const HEADER_BYTES: usize = DOMAIN.len() + 4 + 8 + 4;
const SIGNATURE_BYTES: usize = 64;
const LABEL_LIMIT: usize = 63;
const TARGET_LIMIT: usize = 7;
pub const MAX_PUBLISHER_PAYLOAD_BYTES: usize = 8 * 1024 * 1024;
/// A loader should limit an external read to this value plus one byte, then
/// reject excess. Verification itself borrows and never copies the payload.
pub const MAX_PUBLISHER_SNAPSHOT_BYTES: usize =
    HEADER_BYTES + 2 * LABEL_LIMIT + TARGET_LIMIT + MAX_PUBLISHER_PAYLOAD_BYTES + SIGNATURE_BYTES;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PublisherError {
    InvalidPolicy,
    Size,
    Framing,
    UnsupportedVersion,
    BadSignature,
    WrongAudience,
    NotOrdinaryArchive,
}

/// Exactly one independently provisioned publisher key and audience.
/// This is caller authority: never construct it from the offered snapshot.
/// Provision only a trusted, normally generated Ed25519 public key; this
/// container does not certify key generation or trust.
pub struct PublisherPolicy<'a> {
    key: [u8; 32],
    product: &'a str,
    channel: &'a str,
    target: ArchiveTarget,
}

impl<'a> PublisherPolicy<'a> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn activation_scope(&self) -> [u8; 32] {
        let fields = [self.product.as_bytes(), self.channel.as_bytes(), self.target.tag().as_bytes()];
        let lengths = fields.map(|field| field.len() as u8);
        session_order::scope(&self.key, &lengths, &fields.concat())
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn activation_is_app(&self) -> bool { self.target == ArchiveTarget::App }
    pub fn new(
        key: [u8; 32],
        product: &'a str,
        channel: &'a str,
        target: ArchiveTarget,
    ) -> Result<Self, PublisherError> {
        if !valid_label(product.as_bytes()) || !valid_label(channel.as_bytes()) {
            return Err(PublisherError::InvalidPolicy);
        }
        Ok(Self { key, product, channel, target })
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl PublisherPolicy<'_> {
    pub(crate) fn signed_wire_len(&self, payload_len: usize) -> Option<usize> {
        if payload_len == 0 || payload_len > MAX_PUBLISHER_PAYLOAD_BYTES { return None; }
        Some(HEADER_BYTES + self.product.len() + self.channel.len()
            + self.target.tag().len() + payload_len + SIGNATURE_BYTES)
    }

    // The only writer of the V1 transcript for deployment. The deployment
    // producer checks the App before lending this immutable input to a signer.
    pub(crate) fn signing_transcript(&self, sequence: NonZeroU64, payload: &[u8])
        -> Result<Vec<u8>, PublisherError>
    {
        let len = self.signed_wire_len(payload.len()).ok_or(PublisherError::Size)?;
        if !payload.starts_with(MAGIC) { return Err(PublisherError::NotOrdinaryArchive); }
        let fields = [self.product.as_bytes(), self.channel.as_bytes(), self.target.tag().as_bytes()];
        let mut bytes = Vec::with_capacity(len);
        bytes.extend_from_slice(DOMAIN);
        bytes.push(VERSION);
        bytes.extend(fields.map(|field| field.len() as u8));
        bytes.extend_from_slice(&sequence.get().to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        for field in fields { bytes.extend_from_slice(field); }
        bytes.extend_from_slice(payload);
        Ok(bytes)
    }
}

fn valid_label(bytes: &[u8]) -> bool {
    let alnum = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    bytes.len() <= LABEL_LIMIT
        && bytes.first().copied().is_some_and(alnum)
        && bytes.iter().copied().all(|b| alnum(b) || matches!(b, b'.' | b'_' | b'-'))
}

/// Authentication of one exact borrowed snapshot and its intended audience.
/// This does not certify the enclosed ABI, sources, deployment, policy, or
/// release freshness. The caller must still run ordinary archive admission
/// with the exact target, the baked policy, and its own capability ceiling.
pub struct VerifiedPublisherSnapshot<'a> {
    payload: &'a [u8],
    release_sequence: NonZeroU64,
    session_scope: [u8; 32],
    target: ArchiveTarget,
}

impl<'a> VerifiedPublisherSnapshot<'a> {
    pub fn payload(&self) -> &'a [u8] { self.payload }
    pub fn release_sequence(&self) -> u64 { self.release_sequence.get() }
    pub fn target(&self) -> ArchiveTarget { self.target }
}

/// Authenticate an immutable byte snapshot without parsing enclosed code,
/// mutating VM/loader state, or accepting a bare archive on failure.
pub fn verify_publisher_snapshot<'a>(
    bytes: &'a [u8],
    policy: &PublisherPolicy<'_>,
) -> Result<VerifiedPublisherSnapshot<'a>, PublisherError> {
    use PublisherError::*;
    if bytes.len() > MAX_PUBLISHER_SNAPSHOT_BYTES {
        return Err(Size);
    }
    if bytes.len() < HEADER_BYTES + SIGNATURE_BYTES || !bytes.starts_with(DOMAIN) {
        return Err(Framing);
    }
    let (signed, signature) = bytes.split_at(bytes.len() - SIGNATURE_BYTES);
    let header = &signed[DOMAIN.len()..HEADER_BYTES];
    if header[0] != VERSION {
        return Err(UnsupportedVersion);
    }
    let product_len = usize::from(header[1]);
    let channel_len = usize::from(header[2]);
    let target_len = usize::from(header[3]);
    if !(1..=LABEL_LIMIT).contains(&product_len)
        || !(1..=LABEL_LIMIT).contains(&channel_len)
        || !(1..=TARGET_LIMIT).contains(&target_len)
    {
        return Err(Framing);
    }
    let sequence = NonZeroU64::new(u64::from_le_bytes(header[4..12].try_into().map_err(|_| Framing)?))
        .ok_or(Framing)?;
    let payload_len = u32::from_le_bytes(header[12..16].try_into().map_err(|_| Framing)?) as usize;
    if payload_len > MAX_PUBLISHER_PAYLOAD_BYTES {
        return Err(Size);
    }
    let start = HEADER_BYTES + product_len + channel_len + target_len;
    if payload_len == 0 || signed.len() != start + payload_len {
        return Err(Framing);
    }
    let (product, rest) = signed[HEADER_BYTES..start].split_at(product_len);
    let (channel, target) = rest.split_at(channel_len);
    // No audience or archive product state is accepted until authenticity.
    UnparsedPublicKey::new(&ED25519, &policy.key).verify(signed, signature).map_err(|_| BadSignature)?;
    if product != policy.product.as_bytes()
        || channel != policy.channel.as_bytes()
        || target != policy.target.tag().as_bytes()
    {
        return Err(WrongAudience);
    }
    let payload = &signed[start..];
    if !payload.starts_with(MAGIC) {
        return Err(NotOrdinaryArchive);
    }
    let session_scope = session_order::scope(&policy.key, &header[1..4], &signed[HEADER_BYTES..start]);
    Ok(VerifiedPublisherSnapshot { payload, release_sequence: sequence, session_scope, target: policy.target })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{Ed25519KeyPair, KeyPair};

    const IMAGE: &[u8] = b"WANGLIB\x01{\"abi\":2}";
    fn signed(key: &Ed25519KeyPair, product: &str, channel: &str, target: ArchiveTarget, payload: &[u8]) -> Vec<u8> {
        let target = target.tag();
        let mut bytes = DOMAIN.to_vec();
        bytes.extend_from_slice(&[VERSION, product.len() as u8, channel.len() as u8, target.len() as u8]);
        bytes.extend_from_slice(&15u64.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        bytes.extend_from_slice(product.as_bytes());
        bytes.extend_from_slice(channel.as_bytes());
        bytes.extend_from_slice(target.as_bytes());
        bytes.extend_from_slice(payload);
        let signature = key.sign(&bytes);
        bytes.extend_from_slice(signature.as_ref());
        bytes
    }

    fn policy(key: &Ed25519KeyPair) -> PublisherPolicy<'static> {
        PublisherPolicy::new(key.public_key().as_ref().try_into().unwrap(), "game-1", "stable", ArchiveTarget::Server).unwrap()
    }

    #[test]
    fn publisher_authenticates_exact_snapshot_and_sequence() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[19; 32]).unwrap();
        let image = signed(&key, "game-1", "stable", ArchiveTarget::Server, IMAGE);
        let verified = verify_publisher_snapshot(&image, &policy(&key)).unwrap();
        assert_eq!(verified.target(), ArchiveTarget::Server);
        assert_eq!(verified.release_sequence(), 15);
        assert_eq!(verified.payload(), IMAGE);
        assert_eq!(verified.payload().as_ptr(), image[image.len() - SIGNATURE_BYTES - IMAGE.len()..].as_ptr());
    }

    #[test]
    fn publisher_rejects_tampering_wrong_key_and_valid_wrong_audience() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[19; 32]).unwrap();
        let other = Ed25519KeyPair::from_seed_unchecked(&[20; 32]).unwrap();
        for (product, channel, target) in [
            ("game-2", "stable", ArchiveTarget::Server),
            ("game-1", "beta", ArchiveTarget::Server),
            ("game-1", "stable", ArchiveTarget::Android),
        ] {
            let image = signed(&key, product, channel, target, IMAGE);
            assert_eq!(verify_publisher_snapshot(&image, &policy(&key)).err(), Some(PublisherError::WrongAudience));
        }
        let image = signed(&other, "game-1", "stable", ArchiveTarget::Server, IMAGE);
        assert_eq!(verify_publisher_snapshot(&image, &policy(&key)).err(), Some(PublisherError::BadSignature));
        let image = signed(&key, "game-1", "stable", ArchiveTarget::Server, IMAGE);
        for offset in [DOMAIN.len() + 4, image.len() - SIGNATURE_BYTES - 1, image.len() - 1] {
            let mut changed = image.clone();
            changed[offset] ^= 1;
            assert_eq!(verify_publisher_snapshot(&changed, &policy(&key)).err(), Some(PublisherError::BadSignature));
        }
    }

    #[test]
    fn publisher_rejects_unbounded_ambiguous_or_nonordinary_images() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[19; 32]).unwrap();
        let policy = policy(&key);
        let check = |image: &[u8]| verify_publisher_snapshot(image, &policy).err();
        let image = signed(&key, "game-1", "stable", ArchiveTarget::Server, IMAGE);
        assert_eq!(check(IMAGE), Some(PublisherError::Framing));
        assert_eq!(check(&image[..image.len() - 1]), Some(PublisherError::Framing));
        for (offset, value, error) in [
            (DOMAIN.len(), 2, PublisherError::UnsupportedVersion),
            (DOMAIN.len() + 1, 64, PublisherError::Framing),
            (DOMAIN.len() + 4, 0, PublisherError::Framing),
            (DOMAIN.len() + 15, 255, PublisherError::Size),
        ] {
            let mut changed = image.clone();
            changed[offset] = value;
            assert_eq!(check(&changed), Some(error));
        }
        let mut trailing = image.clone();
        trailing.push(0);
        assert_eq!(check(&trailing), Some(PublisherError::Framing));
        let typed = signed(&key, "game-1", "stable", ArchiveTarget::Server, b"WANGLIB\x02{}");
        assert_eq!(check(&typed), Some(PublisherError::NotOrdinaryArchive));
        assert!(PublisherPolicy::new([0; 32], "game-1", "Beta", ArchiveTarget::Server).is_err());
    }
}
