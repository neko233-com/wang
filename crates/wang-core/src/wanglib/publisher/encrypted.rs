//! Optional encrypted transport for an existing publisher-authenticated archive.
//! V1: domain, version u8, recipient [16], key epoch u32 LE, random salt [32],
//! sealed length u32 LE, ciphertext, then the 16-byte Poly1305 tag (included
//! in sealed length). The plaintext is the exact signed snapshot, not a new
//! archive format. The header and externally pinned audience are bound both
//! to the HKDF key and to the AEAD. No callback receives unauthenticated data.
//!
//! A fresh OS salt gives a single-use derived key; reuse of a salt under the
//! same key/context is not safe. This is bounded in-memory transport, not
//! rollback, DRM, trusted-client, protected memory or reliable zeroization.

use super::{
    verify_publisher_snapshot, PublisherError, PublisherPolicy, VerifiedPublisherSnapshot,
    HEADER_BYTES as SIGNED_HEADER_BYTES, MAX_PUBLISHER_SNAPSHOT_BYTES, SIGNATURE_BYTES,
};
use ring::{
    aead::{self, BoundKey},
    digest, hkdf,
    rand::{SecureRandom, SystemRandom},
};

const DOMAIN: &[u8] = b"WANG.publisher.encrypted\0";
const KEY_DOMAIN: &[u8] = b"WANG.publisher.encrypted.key.v1\0";
const VERSION: u8 = 1;
const RECIPIENT_START: usize = DOMAIN.len() + 1;
const EPOCH_START: usize = RECIPIENT_START + 16;
const SALT_START: usize = EPOCH_START + 4;
const SEAL_LEN_START: usize = SALT_START + 32;
const HEADER_BYTES: usize = SEAL_LEN_START + 4;
const TAG_BYTES: usize = 16;

/// Upper bound before copying ciphertext or calling an authenticator. A
/// caller reading from a stream must independently cap ingress at this +1.
pub const MAX_ENCRYPTED_SNAPSHOT_BYTES: usize =
    HEADER_BYTES + MAX_PUBLISHER_SNAPSHOT_BYTES + TAG_BYTES;

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn encrypted_wire_len(signed: usize) -> Option<usize> {
    (signed <= MAX_PUBLISHER_SNAPSHOT_BYTES).then(|| HEADER_BYTES + signed + TAG_BYTES)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EncryptedPublisherError {
    InvalidPolicy,
    Size,
    Framing,
    UnsupportedVersion,
    WrongRecipient,
    EntropyUnavailable,
    Authentication,
    Publisher(PublisherError),
}

/// One exact externally provisioned recipient, key epoch and signed audience.
/// Root keys must be independently generated, kept out of artifacts and
/// supplied by the trusted caller. The encrypted header never selects a key.
pub struct EncryptedPublisherPolicy<'a> {
    signed: &'a PublisherPolicy<'a>,
    root_key: &'a [u8; 32],
    recipient: [u8; 16],
    epoch: u32,
}

impl<'a> EncryptedPublisherPolicy<'a> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn activation_binding(&self) -> ([u8; 32], [u8; 16], u32) {
        (self.signed.activation_scope(), self.recipient, self.epoch)
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn activation_is_app(&self) -> bool { self.signed.activation_is_app() }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn publisher_policy(&self) -> &PublisherPolicy<'_> { self.signed }
    pub fn new(
        signed: &'a PublisherPolicy<'a>,
        root_key: &'a [u8; 32],
        recipient: [u8; 16],
        epoch: u32,
    ) -> Result<Self, EncryptedPublisherError> {
        if recipient == [0; 16] || epoch == 0 {
            return Err(EncryptedPublisherError::InvalidPolicy);
        }
        Ok(Self { signed, root_key, recipient, epoch })
    }

    fn aad(&self, header: &[u8]) -> Vec<u8> {
        let mut aad = Vec::with_capacity(HEADER_BYTES + 32 + 3 + 2 * super::LABEL_LIMIT + super::TARGET_LIMIT);
        aad.extend_from_slice(header);
        aad.extend_from_slice(digest::digest(&digest::SHA256, &self.signed.key).as_ref());
        for field in [self.signed.product, self.signed.channel, self.signed.target.tag()] {
            // PublisherPolicy validates labels and the target enum fixes its tag.
            aad.push(field.len() as u8);
            aad.extend_from_slice(field.as_bytes());
        }
        aad
    }
}

struct KeyBytes;
impl hkdf::KeyType for KeyBytes {
    fn len(&self) -> usize { 32 }
}

struct OneUseNonce(bool);
impl aead::NonceSequence for OneUseNonce {
    fn advance(&mut self) -> Result<aead::Nonce, ring::error::Unspecified> {
        if !std::mem::replace(&mut self.0, false) {
            return Err(ring::error::Unspecified);
        }
        Ok(aead::Nonce::assume_unique_for_key([0; aead::NONCE_LEN]))
    }
}

fn derive(
    policy: &EncryptedPublisherPolicy<'_>,
    salt: &[u8; 32],
    aad: &[u8],
) -> Result<aead::UnboundKey, EncryptedPublisherError> {
    let secret = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(policy.root_key);
    let info = [KEY_DOMAIN, aad];
    let mut key = [0; 32];
    secret.expand(&info, KeyBytes)
        .and_then(|okm| okm.fill(&mut key))
        .map_err(|_| EncryptedPublisherError::Authentication)?;
    aead::UnboundKey::new(&aead::CHACHA20_POLY1305, &key)
        .map_err(|_| EncryptedPublisherError::Authentication)
}

/// Seal exact bytes only after the existing publisher verifier accepts them.
/// The signing key is not required here. Retrying generates a new salt; to
/// distribute reproducibly, retain/reuse the exact already sealed artifact.
pub fn seal_publisher_snapshot(
    signed: &[u8],
    policy: &EncryptedPublisherPolicy<'_>,
) -> Result<Vec<u8>, EncryptedPublisherError> {
    seal_with_entropy(signed, policy, |salt| SystemRandom::new().fill(salt))
}

// Injection is private: public callers cannot select or reuse a salt.
fn seal_with_entropy(
    signed: &[u8],
    policy: &EncryptedPublisherPolicy<'_>,
    entropy: impl FnOnce(&mut [u8; 32]) -> Result<(), ring::error::Unspecified>,
) -> Result<Vec<u8>, EncryptedPublisherError> {
    verify_publisher_snapshot(signed, policy.signed).map_err(EncryptedPublisherError::Publisher)?;
    let mut salt = [0; 32];
    entropy(&mut salt).map_err(|_| EncryptedPublisherError::EntropyUnavailable)?;
    seal_bytes(signed, policy, salt)
}

// Caller has authenticated the signed image and obtained a fresh OS salt.
fn seal_bytes(
    signed: &[u8],
    policy: &EncryptedPublisherPolicy<'_>,
    salt: [u8; 32],
) -> Result<Vec<u8>, EncryptedPublisherError> {
    use EncryptedPublisherError::*;
    if signed.len() > MAX_PUBLISHER_SNAPSHOT_BYTES {
        return Err(Size);
    }
    let sealed_len = signed.len() + TAG_BYTES;
    let mut wire = Vec::with_capacity(HEADER_BYTES + sealed_len);
    wire.extend_from_slice(DOMAIN);
    wire.push(VERSION);
    wire.extend_from_slice(&policy.recipient);
    wire.extend_from_slice(&policy.epoch.to_le_bytes());
    wire.extend_from_slice(&salt);
    wire.extend_from_slice(&(sealed_len as u32).to_le_bytes());
    let aad = policy.aad(&wire);
    let mut key = aead::SealingKey::new(derive(policy, &salt, &aad)?, OneUseNonce(true));
    wire.extend_from_slice(signed);
    let tag = key.seal_in_place_separate_tag(aead::Aad::from(aad), &mut wire[HEADER_BYTES..])
        .map_err(|_| Authentication)?;
    wire.extend_from_slice(tag.as_ref());
    Ok(wire)
}

/// Decrypt into one bounded in-memory scratch buffer, authenticate the exact
/// signed snapshot, then lend its verified payload to the supplied consumer.
/// The callback still owns target/ABI/capability admission and durable version
/// policy; this function never parses, installs or falls back to another mode.
pub fn with_open_publisher_snapshot<R>(
    wire: &[u8],
    policy: &EncryptedPublisherPolicy<'_>,
    consumer: impl for<'plain> FnOnce(VerifiedPublisherSnapshot<'plain>) -> R,
) -> Result<R, EncryptedPublisherError> {
    use EncryptedPublisherError::*;
    if wire.len() > MAX_ENCRYPTED_SNAPSHOT_BYTES {
        return Err(Size);
    }
    if wire.len() < HEADER_BYTES || !wire.starts_with(DOMAIN) {
        return Err(Framing);
    }
    let (header, ciphertext) = wire.split_at(HEADER_BYTES);
    if header[DOMAIN.len()] != VERSION {
        return Err(UnsupportedVersion);
    }
    let sealed_len = u32::from_le_bytes(header[SEAL_LEN_START..].try_into().map_err(|_| Framing)?) as usize;
    if sealed_len > MAX_PUBLISHER_SNAPSHOT_BYTES + TAG_BYTES {
        return Err(Size);
    }
    if sealed_len < SIGNED_HEADER_BYTES + SIGNATURE_BYTES + TAG_BYTES || ciphertext.len() != sealed_len {
        return Err(Framing);
    }
    if header[RECIPIENT_START..EPOCH_START] != policy.recipient ||
        header[EPOCH_START..SALT_START] != policy.epoch.to_le_bytes()
    {
        return Err(WrongRecipient);
    }
    let salt = header[SALT_START..SEAL_LEN_START].try_into().map_err(|_| Framing)?;
    let aad = policy.aad(header);
    let mut scratch = ciphertext.to_vec();
    let plaintext = aead::OpeningKey::new(derive(policy, salt, &aad)?, OneUseNonce(true))
        .open_in_place(aead::Aad::from(aad), &mut scratch)
        .map_err(|_| Authentication)?;
    let verified = verify_publisher_snapshot(plaintext, policy.signed).map_err(Publisher)?;
    Ok(consumer(verified))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wanglib::{encode_header, open_bytes, ArchiveTarget, LibFile, LibHeader, ABI_VERSION};
    use ring::signature::{Ed25519KeyPair, KeyPair};
    use std::cell::Cell;

    const ROOT_KEY: [u8; 32] = [29; 32];
    const RECIPIENT: [u8; 16] = [41; 16];
    const EPOCH: u32 = 7;

    fn archive() -> Vec<u8> {
        let image = encode_header(&LibHeader {
            format: "wanglib/1".into(),
            abi: ABI_VERSION,
            name: "game-1".into(),
            version: "0.1.0".into(),
            package_version: None,
            entry: "entry.wang".into(),
            target: ArchiveTarget::Server.tag().into(),
            files: vec![LibFile { name: "entry.wang".into(), source: "fn main() {}".into() }],
            links: vec![],
            required: vec![],
            policy: Default::default(),
        }).unwrap();
        assert!(image.len() < 4096);
        image
    }

    fn signed(key: &Ed25519KeyPair, payload: &[u8]) -> Vec<u8> {
        signed_for(key, "stable", payload)
    }

    fn signed_for(key: &Ed25519KeyPair, channel: &str, payload: &[u8]) -> Vec<u8> {
        use super::super::{DOMAIN as SIGNED_DOMAIN, VERSION as SIGNED_VERSION};
        let (product, target) = ("game-1", ArchiveTarget::Server.tag());
        let mut bytes = SIGNED_DOMAIN.to_vec();
        bytes.extend_from_slice(&[SIGNED_VERSION, product.len() as u8, channel.len() as u8, target.len() as u8]);
        bytes.extend_from_slice(&9u64.to_le_bytes());
        bytes.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        for field in [product, channel, target] { bytes.extend_from_slice(field.as_bytes()); }
        bytes.extend_from_slice(payload);
        let signature = key.sign(&bytes);
        bytes.extend_from_slice(signature.as_ref());
        bytes
    }

    fn policy(key: &Ed25519KeyPair, product: &'static str, channel: &'static str, target: ArchiveTarget)
        -> PublisherPolicy<'static>
    {
        PublisherPolicy::new(key.public_key().as_ref().try_into().unwrap(), product, channel, target).unwrap()
    }

    #[test]
    fn authenticated_encrypted_transport_yields_exact_ordinary_archive() {
        let key = Ed25519KeyPair::from_seed_unchecked(&[31; 32]).unwrap();
        let trusted = policy(&key, "game-1", "stable", ArchiveTarget::Server);
        let policy = EncryptedPublisherPolicy::new(&trusted, &ROOT_KEY, RECIPIENT, EPOCH).unwrap();
        let ordinary = archive();
        let exact = signed(&key, &ordinary);
        let first = seal_publisher_snapshot(&exact, &policy).unwrap();
        let second = seal_publisher_snapshot(&exact, &policy).unwrap();
        assert_ne!(&first[SALT_START..SEAL_LEN_START], &second[SALT_START..SEAL_LEN_START]);
        assert_ne!(&first[HEADER_BYTES..], &second[HEADER_BYTES..]);
        for wire in [first, second] {
            assert!(verify_publisher_snapshot(&wire, &trusted).is_err());
            assert!(open_bytes(&wire).is_err());
            with_open_publisher_snapshot(&wire, &policy, |verified| {
                assert_eq!(verified.release_sequence(), 9);
                assert_eq!(verified.target(), ArchiveTarget::Server);
                assert_eq!(verified.payload(), ordinary.as_slice());
                assert!(open_bytes(verified.payload()).is_ok());
            }).unwrap();
        }
    }

    #[test]
    fn encrypted_transport_refuses_tampering_wrong_context_and_unsigned_payloads() {
        use EncryptedPublisherError::*;
        let key = Ed25519KeyPair::from_seed_unchecked(&[31; 32]).unwrap();
        let other = Ed25519KeyPair::from_seed_unchecked(&[32; 32]).unwrap();
        let trusted = policy(&key, "game-1", "stable", ArchiveTarget::Server);
        let correct = EncryptedPublisherPolicy::new(&trusted, &ROOT_KEY, RECIPIENT, EPOCH).unwrap();
        let ordinary = archive();
        let exact = signed(&key, &ordinary);
        let wire = seal_publisher_snapshot(&exact, &correct).unwrap();
        let calls = Cell::new(0);
        let check = |bytes: &[u8], policy: &EncryptedPublisherPolicy<'_>| {
            with_open_publisher_snapshot(bytes, policy, |_| calls.set(calls.get() + 1)).err()
        };
        let wrong_key = EncryptedPublisherPolicy::new(&trusted, &[11; 32], RECIPIENT, EPOCH).unwrap();
        assert_eq!(check(&wire, &wrong_key), Some(Authentication));
        for (recipient, epoch) in [([21; 16], EPOCH), (RECIPIENT, EPOCH + 1)] {
            let different = EncryptedPublisherPolicy::new(&trusted, &ROOT_KEY, recipient, epoch).unwrap();
            assert_eq!(check(&wire, &different), Some(WrongRecipient));
        }
        for (signer, product, channel, target) in [
            (&other, "game-1", "stable", ArchiveTarget::Server),
            (&key, "game-2", "stable", ArchiveTarget::Server),
            (&key, "game-1", "beta", ArchiveTarget::Server),
            (&key, "game-1", "stable", ArchiveTarget::Android),
        ] {
            let audience = policy(signer, product, channel, target);
            let different = EncryptedPublisherPolicy::new(&audience, &ROOT_KEY, RECIPIENT, EPOCH).unwrap();
            assert_eq!(check(&wire, &different), Some(Authentication));
        }
        for offset in [SALT_START, HEADER_BYTES, wire.len() - 1] {
            let mut changed = wire.clone();
            changed[offset] ^= 1;
            assert_eq!(check(&changed, &correct), Some(Authentication));
        }
        let wrong_signer = seal_bytes(&signed(&other, &ordinary), &correct, [1; 32]).unwrap();
        assert_eq!(check(&wrong_signer, &correct), Some(Publisher(PublisherError::BadSignature)));
        let wrong_audience = seal_bytes(&signed_for(&key, "beta", &ordinary), &correct, [2; 32]).unwrap();
        assert_eq!(check(&wrong_audience, &correct), Some(Publisher(PublisherError::WrongAudience)));
        let forged_wrapper = seal_bytes(&wire, &correct, [3; 32]).unwrap();
        assert_eq!(check(&forged_wrapper, &correct), Some(Publisher(PublisherError::Framing)));
        assert_eq!(check(&ordinary, &correct), Some(Framing));
        assert_eq!(check(&exact, &correct), Some(Framing));
        assert_eq!(seal_publisher_snapshot(&ordinary, &correct).err(), Some(Publisher(PublisherError::Framing)));
        assert_eq!(calls.get(), 0);
    }

    #[test]
    fn encrypted_transport_bounds_framing_entropy_and_one_use_nonce() {
        use aead::NonceSequence;
        use EncryptedPublisherError::*;
        let key = Ed25519KeyPair::from_seed_unchecked(&[31; 32]).unwrap();
        let trusted = policy(&key, "game-1", "stable", ArchiveTarget::Server);
        let policy = EncryptedPublisherPolicy::new(&trusted, &ROOT_KEY, RECIPIENT, EPOCH).unwrap();
        let signed = signed(&key, &archive());
        assert_eq!(seal_with_entropy(&signed, &policy, |_| Err(ring::error::Unspecified)).err(), Some(EntropyUnavailable));
        assert_eq!(seal_with_entropy(&[], &policy, |_| panic!("invalid source requested salt")).err(),
            Some(Publisher(PublisherError::Framing)));
        let mut nonce = OneUseNonce(true);
        assert!(nonce.advance().is_ok());
        assert!(nonce.advance().is_err());
        assert!(nonce.advance().is_err());

        let mut wire = seal_publisher_snapshot(&signed, &policy).unwrap();
        let check = |bytes: &[u8]| with_open_publisher_snapshot(bytes, &policy, |_| panic!("consumer called")).err();
        assert_eq!(check(&wire[..wire.len() - 1]), Some(Framing));
        wire.push(0);
        assert_eq!(check(&wire), Some(Framing));
        wire.pop();
        wire[DOMAIN.len()] = VERSION + 1;
        assert_eq!(check(&wire), Some(UnsupportedVersion));
        wire[DOMAIN.len()] = VERSION;
        wire[SEAL_LEN_START..HEADER_BYTES].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(check(&wire), Some(Size));
        assert_eq!(check(&vec![0; MAX_ENCRYPTED_SNAPSHOT_BYTES + 1]), Some(Size));
    }
}
