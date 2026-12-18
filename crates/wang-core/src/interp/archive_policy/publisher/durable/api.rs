//! Opt-in Win64 Rust host SDK for authenticated protected archive preparation.
//! A provider implementation is part of the trusted computing base. Wang
//! offers no default provider, persistence, rollback or worker/run guarantee.

use super::*;
use std::io::{self, Write};

/// Externally provisioned profile; never populate these fields from a wire.
pub struct Config<'a> {
    pub profile: [u8; 32],
    pub verifier: Verifier<'a>,
    pub max_capabilities: BTreeSet<String>,
}

pub enum Verifier<'a> {
    Signed(PublisherPolicy<'a>),
    Encrypted {
        policy: EncryptedPublisherPolicy<'a>,
        /// A trusted nonsecret credential identifier, not a key or verifier.
        credential_id: [u8; 32],
    },
}

/// A nonsecret digest of all fixed deployment selectors. The provider
/// authenticates its own principal and allows only its provisioned bindings.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DeploymentBinding([u8; 32]);

impl DeploymentBinding {
    pub fn digest(&self) -> [u8; 32] { self.0 }

    /// Compute the nonsecret lookup identity of the capability-free finite
    /// signed App. This does not provision or authenticate a deployment.
    pub fn for_finite_signed_app(
        profile: [u8; 32], publisher: &PublisherPolicy<'_>,
    ) -> Result<Self, Error> {
        if !publisher.activation_is_app() { return Err(Error::InvalidConfig); }
        deployment_digest(profile, publisher.activation_scope(), BindingTransport::Signed, &BTreeSet::new())
    }

    /// Independently provision the signed-frame owner; the existing finite
    /// and ordinary activation bindings cannot select this deployment.
    pub fn for_signed_frame_app(
        profile: [u8; 32], publisher: &PublisherPolicy<'_>,
    ) -> Result<Self, Error> {
        if !publisher.activation_is_app() { return Err(Error::InvalidConfig); }
        let mut identity = Sha256::new();
        identity.update(b"WANG.activation.sdk.signed-frame-app\0\x01");
        identity.update(profile);
        identity.update(publisher.activation_scope());
        Ok(Self(identity.finalize().into()))
    }

    /// The corresponding encrypted App lookup identity. No root key is
    /// needed: only the externally provisioned recipient, epoch and
    /// nonsecret credential identifier participate in the deployment ID.
    pub fn for_finite_encrypted_app(
        profile: [u8; 32], publisher: &PublisherPolicy<'_>, recipient: [u8; 16], epoch: u32,
        credential_id: [u8; 32],
    ) -> Result<Self, Error> {
        if !publisher.activation_is_app() || recipient == [0; 16] || epoch == 0
            || credential_id == [0; 32]
        {
            return Err(Error::InvalidConfig);
        }
        deployment_digest(profile, publisher.activation_scope(),
            BindingTransport::Encrypted { recipient, epoch, credential_id }, &BTreeSet::new())
    }
}

/// Fixed-width opaque storage carrier, not an authenticated assertion.
/// Persist exact bytes. Wang authenticates them again against exact wire.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredRecord([u8; crate::wanglib::publisher::activation_record::RECORD_BYTES]);

impl StoredRecord {
    pub fn from_storage(bytes: &[u8]) -> Option<Self> { Some(Self(bytes.try_into().ok()?)) }
    pub fn bytes(&self) -> &[u8] { &self.0 }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthoritativeSlot {
    Fresh { bootstrap_wire_sha256: [u8; 32] },
    Enrolled(StoredRecord),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProviderUnavailable;

/// This safe trait is a security contract, not a memory-safety contract.
/// Only implement it over a deployment authority and sole-owner fence whose
/// identity and retention are independent of untrusted archive inputs.
pub trait TrustedActivationProvider {
    fn acquire<'p>(
        &'p mut self, binding: DeploymentBinding,
    ) -> Result<Box<dyn ActivationOwner + 'p>, ProviderUnavailable>;
}

pub trait ActivationOwner {
    /// Keep the sole-owner fence alive for the lifetime of this object,
    /// not just its individual transaction. No TTL-only overlapping owner.
    fn transaction(&mut self) -> Result<Box<dyn ActivationTransaction + '_>, ProviderUnavailable>;
}

pub trait ActivationTransaction {
    /// Always-present authoritative slot. Missing/corrupt/unavailable is
    /// not Fresh. The underlying lease must pin the same row and scope.
    fn slot(&mut self) -> Result<AuthoritativeSlot, ProviderUnavailable>;
    /// Read the exact immutable object, never more than the stated maximum.
    /// Propagate failures; do not return success after a truncated write.
    fn read_wire(&mut self, digest: &[u8; 32], maximum: usize, sink: &mut dyn Write)
        -> Result<(), ProviderUnavailable>;
    /// Install exact immutable bytes or confirm identical content. Never
    /// overwrite conflicting bytes and never touch the authoritative slot.
    fn stage_wire(&mut self, digest: &[u8; 32], wire: &[u8]) -> Result<(), ProviderUnavailable>;
    /// One conditional replacement of the WHOLE slot, including Fresh pin
    /// and transaction fence identity. Ack is advisory; SDK re-observes.
    /// No reset, replay adoption or further replacement after uncertainty.
    fn replace(&mut self, expected: &AuthoritativeSlot, candidate: &StoredRecord)
        -> Result<(), ProviderUnavailable>;
}

#[derive(Debug)]
pub enum Error {
    InvalidConfig,
    InvalidStart,
    InvalidOffer(ProtectedArchiveError),
    ReleaseOrder,
    Unavailable,
    Identity,
    Initialization(LoadFailure),
    /// Do not continue or retry on this owner; reconcile via the authority.
    Quarantined,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Activation { Reloaded, MetadataOnly }

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReleaseStamp {
    pub sequence: std::num::NonZeroU64,
    pub inner_sha256: [u8; 32],
}

struct ProviderFence<'p> {
    owner: Box<dyn ActivationOwner + 'p>,
    wire_cap: Option<usize>,
}
struct ProviderLease<'t> {
    inner: Box<dyn ActivationTransaction + 't>,
    initial: Option<AuthoritativeSlot>,
    wire_cap: Option<usize>,
}

impl OwnerFence for ProviderFence<'_> {
    type Transaction<'t> = ProviderLease<'t> where Self: 't;
    fn begin(&mut self) -> Result<Self::Transaction<'_>, Unavailable> {
        let inner = self.owner.transaction().map_err(|_| Unavailable)?;
        Ok(ProviderLease { inner, initial: None, wire_cap: self.wire_cap })
    }
}

impl ProviderLease<'_> {
    fn observed(&mut self) -> Result<AuthoritativeSlot, Unavailable> {
        let read = self.inner.slot().map_err(|_| Unavailable)?;
        if self.initial.is_none() { self.initial = Some(read.clone()); }
        // Preserve the exact Fresh pin even though internal Slot::Fresh is
        // just a tag. A different Fresh is not a successful observation.
        if matches!(&read, AuthoritativeSlot::Fresh { .. }) && self.initial.as_ref() != Some(&read) {
            return Err(Unavailable);
        }
        Ok(read)
    }
}

fn internal_slot(slot: &AuthoritativeSlot) -> store::Slot {
    match slot {
        AuthoritativeSlot::Fresh { .. } => store::Slot::Fresh,
        AuthoritativeSlot::Enrolled(record) => store::Slot::Enrolled(record.0),
    }
}

struct Bounded { contents: Vec<u8>, max: usize, rejected: bool }

impl Write for Bounded {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let required = self.contents.len().saturating_add(bytes.len());
        if required > self.max {
            self.rejected = true;
            return Err(io::Error::other("bounded activation wire refused"));
        }
        if required > self.contents.capacity() {
            // Geometric bounded growth even when a provider has tiny reads.
            let target = self.contents.capacity().saturating_mul(2).max(8192)
                .max(required).min(self.max);
            if self.contents.try_reserve_exact(target - self.contents.len()).is_err() {
                self.rejected = true;
                return Err(io::Error::other("bounded activation wire allocation refused"));
            }
        }
        self.contents.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}

impl Lease for ProviderLease<'_> {
    fn slot(&mut self) -> Result<store::Slot, Unavailable> { self.observed().map(|slot| internal_slot(&slot)) }
    fn wire(&mut self, digest: &[u8; 32], max: usize) -> Result<Vec<u8>, Unavailable> {
        let max = self.wire_cap.map_or(max, |fixed| fixed.min(max));
        let mut sink = Bounded { contents: Vec::new(), max, rejected: false };
        self.inner.read_wire(digest, max, &mut sink).map_err(|_| Unavailable)?;
        if sink.rejected { Err(Unavailable) } else { Ok(sink.contents) }
    }
    fn stage(&mut self, digest: &[u8; 32], wire: &[u8]) -> Result<(), Unavailable> {
        self.inner.stage_wire(digest, wire).map_err(|_| Unavailable)
    }
    fn replace(&mut self, expected: &store::Slot, next: &store::Slot) -> Result<(), Unavailable> {
        let initial = self.initial.as_ref().ok_or(Unavailable)?;
        if &internal_slot(initial) != expected { return Err(Unavailable); }
        let store::Slot::Enrolled(record) = next else { return Err(Unavailable) };
        self.inner.replace(initial, &StoredRecord(*record)).map_err(|_| Unavailable)
    }
}

enum BindingTransport {
    Signed,
    Encrypted { recipient: [u8; 16], epoch: u32, credential_id: [u8; 32] },
}

fn deployment_digest(
    profile: [u8; 32], scope: [u8; 32], transport: BindingTransport,
    capabilities: &BTreeSet<String>,
) -> Result<DeploymentBinding, Error> {
    if capabilities.len() > 256 || capabilities.iter().any(|cap| cap.len() > 255) {
        return Err(Error::InvalidConfig);
    }
    let mut identity = Sha256::new();
    identity.update(b"WANG.activation.sdk.deployment\0\x01");
    identity.update(profile);
    match transport {
        BindingTransport::Signed => {
            identity.update([0]);
            identity.update(scope);
        }
        BindingTransport::Encrypted { recipient, epoch, credential_id } => {
            identity.update([1]);
            identity.update(scope);
            identity.update(recipient);
            identity.update(epoch.to_le_bytes());
            identity.update(credential_id);
        }
    }
    identity.update((capabilities.len() as u16).to_le_bytes());
    for capability in capabilities {
        identity.update([capability.len() as u8]);
        identity.update(capability.as_bytes());
    }
    Ok(DeploymentBinding(identity.finalize().into()))
}

impl Config<'_> {
    /// Nonsecret identity for out-of-band provisioning. Computing a binding
    /// does not provision a deployment or authenticate a provider.
    pub fn deployment_binding(&self) -> Result<DeploymentBinding, Error> {
        let (scope, transport) = match &self.verifier {
            Verifier::Signed(policy) => {
                if !policy.activation_is_app() { return Err(Error::InvalidConfig); }
                (policy.activation_scope(), BindingTransport::Signed)
            }
            Verifier::Encrypted { policy, credential_id } => {
                if !policy.activation_is_app() { return Err(Error::InvalidConfig); }
                let (scope, recipient, epoch) = policy.activation_binding();
                (scope, BindingTransport::Encrypted { recipient, epoch, credential_id: *credential_id })
            }
        };
        deployment_digest(self.profile, scope, transport, &self.max_capabilities)
    }
}

/// Scoped, idle-only authenticated archive owner. No raw VM, watcher,
/// asynchronous offers, foreground hot reload, or execution entry is
/// exposed here. Execution requires a proven worker/owner fence boundary.
pub struct ProtectedApp<'config, 'provider, H: Host>(DurableIdle<'config, H, ProviderFence<'provider>>);

impl<'config, 'provider, H: Host> ProtectedApp<'config, 'provider, H> {
    /// Supply an exact bootstrap wire only when the provider explicitly
    /// says Fresh. Enrolled open takes its immutable wire only from store.
    pub fn open(
        host: H, config: Config<'config>, provider: &'provider mut impl TrustedActivationProvider,
        bootstrap: Option<&[u8]>,
    ) -> Result<Self, Error> {
        let (protection, mut fence) = acquire(config, provider, None)?;
        let mut transaction = fence.begin().map_err(|_| Error::Unavailable)?;
        let trusted = trusted_start(&mut transaction, bootstrap)?;
        let (vm, active) = DurableIdle::<'config, H, ProviderFence<'provider>>::start_under(
            host, &protection, &mut transaction, trusted,
        ).map_err(failure)?;
        drop(transaction);
        Ok(Self(DurableIdle { vm, protection, active, fence }))
    }

    pub fn committed_stamp(&self) -> Result<ReleaseStamp, Error> {
        if self.0.vm.activation_quarantined() { return Err(Error::Quarantined); }
        Ok(ReleaseStamp { sequence: self.0.active.sequence(), inner_sha256: self.0.active.inner() })
    }

    pub fn activate_idle(&mut self, exact_wire: &[u8]) -> Result<Activation, Error> {
        let result = self.0.activate(exact_wire);
        if self.0.vm.activation_quarantined() { return Err(Error::Quarantined); }
        result.map(|applied| match applied {
            Applied::Reloaded => Activation::Reloaded,
            Applied::MetadataOnly => Activation::MetadataOnly,
        }).map_err(failure)
    }
}


fn acquire<'config, 'provider>(
    config: Config<'config>, provider: &'provider mut impl TrustedActivationProvider,
    wire_cap: Option<usize>,
) -> Result<(Protection<'config>, ProviderFence<'provider>), Error> {
    let binding = config.deployment_binding()?;
    let transport = match config.verifier {
        Verifier::Signed(policy) => SnapshotTransport::Signed(policy),
        Verifier::Encrypted { policy, .. } => SnapshotTransport::Encrypted(policy),
    };
    let owner = provider.acquire(binding).map_err(|_| Error::Unavailable)?;
    let protection = Protection { transport, host_capabilities: config.max_capabilities };
    Ok((protection, ProviderFence { owner, wire_cap }))
}

fn trusted_start<'a>(transaction: &mut ProviderLease<'_>, bootstrap: Option<&'a [u8]>)
    -> Result<TrustedStart<'a>, Error>
{
    match (transaction.observed().map_err(|_| Error::Unavailable)?, bootstrap) {
        (AuthoritativeSlot::Fresh { bootstrap_wire_sha256 }, Some(wire)) =>
            Ok(TrustedStart::Fresh { wire, expected_wire_sha256: bootstrap_wire_sha256 }),
        (AuthoritativeSlot::Enrolled(record), None) =>
            Ok(TrustedStart::Enrolled { expected_record_sha256: Sha256::digest(record.bytes()).into() }),
        _ => Err(Error::InvalidStart),
    }
}

/// Ingress and pinned immutable store-read cap for the finite entry pilot.
pub const FINITE_WIRE_LIMIT: usize = finite::MAX_WIRE;
pub const FINITE_RECORD_BYTES: usize = crate::wanglib::publisher::activation_record::RECORD_BYTES;

/// Exact caller-selected protection for a finite App release. The encrypted
/// policy also includes the signed audience; no other policy can be mixed in.
pub enum FiniteReleaseProtection<'a> {
    Signed(&'a PublisherPolicy<'a>),
    Encrypted(&'a EncryptedPublisherPolicy<'a>),
}

#[derive(Debug)]
pub enum PrepareFiniteReleaseError {
    NotApp,
    Size,
    Archive(ProtectedArchiveError),
    Ineligible,
    SignerUnavailable,
    Signature(PublisherError),
    Encryption(EncryptedPublisherError),
}

/// Prepare one exact wire accepted by the finite App format. This reads no
/// credentials, starts no runtime/provider and publishes nothing. The
/// caller, not the input archive, explicitly supplies the trusted audience,
/// release sequence and signing service. The callback sees the canonical V1
/// Ed25519 message only after the archive and its finite entry are checked.
/// No private signing key crosses this API. A signed-only result is returned
/// only when requested; an encryption failure never returns plaintext.
/// Retain an encrypted result as-is for bootstrap pinning; sealer retries
/// intentionally use fresh OS entropy. Release order/authorization remains
/// the responsibility of the independently provisioned activation provider.
pub fn prepare_finite_app_release(
    archive: &[u8],
    sequence: std::num::NonZeroU64,
    protection: FiniteReleaseProtection<'_>,
    detached_sign: impl FnOnce(&[u8]) -> Option<[u8; 64]>,
) -> Result<Vec<u8>, PrepareFiniteReleaseError> {
    prepare_checked_finite_release(archive, sequence, protection, finite::check_release_candidate, detached_sign)
}

/// Sign one capability-free ordinary App with an exact boot and frame.
/// The explicit signer does not cross the receiver API and gets no bytes
/// until this same frame contract and the bounded App are checked.
pub fn prepare_signed_frame_app_release(
    archive: &[u8],
    sequence: std::num::NonZeroU64,
    publisher: &PublisherPolicy<'_>,
    detached_sign: impl FnOnce(&[u8]) -> Option<[u8; 64]>,
) -> Result<Vec<u8>, PrepareFiniteReleaseError> {
    prepare_checked_finite_release(archive, sequence, FiniteReleaseProtection::Signed(publisher),
        finite::check_signed_frame_release, detached_sign)
}

fn prepare_checked_finite_release(
    archive: &[u8],
    sequence: std::num::NonZeroU64,
    protection: FiniteReleaseProtection<'_>,
    eligible: impl FnOnce(&CheckedApp) -> bool,
    detached_sign: impl FnOnce(&[u8]) -> Option<[u8; 64]>,
) -> Result<Vec<u8>, PrepareFiniteReleaseError> {
    use crate::wanglib::publisher::encrypted::{encrypted_wire_len, seal_publisher_snapshot};
    use PrepareFiniteReleaseError::*;
    let (signed, encryption) = match protection {
        FiniteReleaseProtection::Signed(signed) => (signed, None),
        FiniteReleaseProtection::Encrypted(encrypted) => (encrypted.publisher_policy(), Some(encrypted)),
    };
    if !signed.activation_is_app() { return Err(NotApp); }
    let signed_len = signed.signed_wire_len(archive.len()).ok_or(Size)?;
    let selected_len = if encryption.is_some() {
        encrypted_wire_len(signed_len).ok_or(Size)?
    } else { signed_len };
    if selected_len > FINITE_WIRE_LIMIT { return Err(Size); }
    let checked = Protection::check_app_payload(archive, ArchiveTarget::App, sequence.get(),
        &BTreeSet::new()).map_err(Archive)?;
    if !eligible(&checked) { return Err(Ineligible); }

    let mut wire = signed.signing_transcript(sequence, archive).map_err(Signature)?;
    let signature = detached_sign(&wire).ok_or(SignerUnavailable)?;
    wire.extend_from_slice(&signature);
    if let Some(encryption) = encryption {
        // The sealer independently verifies the detached signature against
        // the exact preselected public key before acquiring entropy.
        seal_publisher_snapshot(&wire, encryption).map_err(Encryption)
    } else {
        verify_publisher_snapshot(&wire, signed).map_err(Signature)?;
        Ok(wire)
    }
}

/// Opt-in finite App execution for trusted hosts. No VM/host exposure,
/// workers, callbacks from Wang, durable execution counter, or retained
/// runtime state across owners. An enrolled open starts a fresh VM of the
/// exact installed image from the provider; it does not restore its state.
pub struct FiniteProtectedSession<'config, 'provider>(
    finite::FiniteApp<'config, ProviderFence<'provider>>,
);

impl<'config, 'provider> FiniteProtectedSession<'config, 'provider> {
    pub fn open(
        config: Config<'config>, provider: &'provider mut impl TrustedActivationProvider,
        bootstrap: Option<&[u8]>,
    ) -> Result<Self, Error> {
        if !config.max_capabilities.is_empty() { return Err(Error::InvalidConfig); }
        if bootstrap.is_some_and(|wire| wire.is_empty() || wire.len() > FINITE_WIRE_LIMIT) {
            return Err(Error::InvalidStart);
        }
        let (protection, mut fence) = acquire(config, provider, Some(FINITE_WIRE_LIMIT))?;
        let mut transaction = fence.begin().map_err(|_| Error::Unavailable)?;
        let trusted = trusted_start(&mut transaction, bootstrap)?;
        let parts = finite::FiniteApp::<'config, ProviderFence<'provider>>::prepare_start(
            &protection, &mut transaction, trusted,
        ).map_err(failure)?;
        drop(transaction);
        finite::FiniteApp::from_started(protection, fence, parts).map(Self).map_err(failure)
    }

    pub fn committed_stamp(&self) -> Result<ReleaseStamp, Error> {
        let binding = self.0.binding().map_err(|_| Error::Quarantined)?;
        Ok(ReleaseStamp { sequence: binding.sequence(), inner_sha256: binding.inner() })
    }

    pub fn activate_idle(&mut self, wire: &[u8]) -> Result<Activation, Error> {
        let result = self.0.activate(wire);
        if self.0.quarantined() { return Err(Error::Quarantined); }
        result.map(|applied| match applied {
            Applied::Reloaded => Activation::Reloaded,
            Applied::MetadataOnly => Activation::MetadataOnly,
        }).map_err(failure)
    }

    pub fn run_committed(&mut self) -> Result<i32, Error> {
        let result = self.0.run_committed();
        if self.0.quarantined() { return Err(Error::Quarantined); }
        result.map_err(failure)
    }
}

/// Bounded, signed-only Win64 App session for an independently provisioned
/// host. No stock CLI, C ABI, implicit store, raw VM, external inputs from
/// Wang, pending offers or background workers. The provider must exclude
/// all other writers while this owner holds the checked slot transaction,
/// including during each bounded pure boot/frame. An Enrolled open is a
/// cold start of the authenticated image, not application state restore.
pub struct SignedFrameSession<'config, 'provider> {
    app: finite::FiniteApp<'config, ProviderFence<'provider>>,
    booted: bool,
}

impl<'config, 'provider> SignedFrameSession<'config, 'provider> {
    pub fn open(
        profile: [u8; 32], publisher: PublisherPolicy<'config>,
        provider: &'provider mut impl TrustedActivationProvider, bootstrap: Option<&[u8]>,
    ) -> Result<Self, Error> {
        if bootstrap.is_some_and(|wire| wire.is_empty() || wire.len() > FINITE_WIRE_LIMIT) {
            return Err(Error::InvalidStart);
        }
        let binding = DeploymentBinding::for_signed_frame_app(profile, &publisher)?;
        let owner = provider.acquire(binding).map_err(|_| Error::Unavailable)?;
        let protection = Protection {
            transport: SnapshotTransport::Signed(publisher), host_capabilities: BTreeSet::new(),
        };
        let mut fence = ProviderFence { owner, wire_cap: Some(FINITE_WIRE_LIMIT) };
        let mut transaction = fence.begin().map_err(|_| Error::Unavailable)?;
        let trusted = trusted_start(&mut transaction, bootstrap)?;
        let parts = finite::FiniteApp::<ProviderFence<'provider>>::prepare_signed_frames(
            &protection, &mut transaction, trusted,
        ).map_err(failure)?;
        drop(transaction);
        let app = finite::FiniteApp::from_started(protection, fence, parts).map_err(failure)?;
        Ok(Self { app, booted: false })
    }

    pub fn committed_stamp(&self) -> Result<ReleaseStamp, Error> {
        let binding = self.app.binding().map_err(|_| Error::Quarantined)?;
        Ok(ReleaseStamp { sequence: binding.sequence(), inner_sha256: binding.inner() })
    }

    /// Boot exactly once per in-memory owner, including cold Enrolled open.
    /// A subsequent live update retains the slot and does not rerun main.
    pub fn run_main(&mut self) -> Result<i32, Error> {
        self.committed_stamp()?;
        if self.booted { return Err(Error::ReleaseOrder); }
        let result = self.app.run_signed_frame(finite::FrameCall::Boot);
        if self.app.quarantined() { return Err(Error::Quarantined); }
        let value = result.map_err(failure)?;
        self.booted = true;
        Ok(value)
    }

    /// Execute one explicit host-driven frame. The stamp binds the installed
    /// release, not a frame counter; calls for the current release can repeat.
    /// No earlier release can be used after an update or a metadata reissue.
    pub fn frame(&mut self, expected: ReleaseStamp) -> Result<i32, Error> {
        self.require_booted_stamp(expected)?;
        let result = self.app.run_signed_frame(finite::FrameCall::Frame);
        if self.app.quarantined() { return Err(Error::Quarantined); }
        result.map_err(failure)
    }

    /// Offer one exact immutable signed wire between frames. No scheduling,
    /// fallback, lower release activation, or automatic restart.
    pub fn activate_idle(&mut self, expected: ReleaseStamp, wire: &[u8]) -> Result<Activation, Error> {
        self.require_booted_stamp(expected)?;
        let result = self.app.activate(wire);
        if self.app.quarantined() { return Err(Error::Quarantined); }
        result.map(|applied| match applied {
            Applied::Reloaded => Activation::Reloaded,
            Applied::MetadataOnly => Activation::MetadataOnly,
        }).map_err(failure)
    }

    fn require_booted_stamp(&self, expected: ReleaseStamp) -> Result<(), Error> {
        let current = self.committed_stamp()?;
        if !self.booted { return Err(Error::InvalidStart); }
        if current != expected { return Err(Error::ReleaseOrder); }
        Ok(())
    }
}

fn failure(error: Failure) -> Error {
    match error {
        Failure::Offer(error) => Error::InvalidOffer(error),
        Failure::Order => Error::ReleaseOrder,
        Failure::Unavailable => Error::Unavailable,
        Failure::Identity => Error::Identity,
        Failure::Vm(error) => {
            let quarantined = matches!(&error, LoadFailure::Initialization(diags) |
                LoadFailure::Preflight(diags) if diags.iter()
                    .any(|diag| diag.code.as_deref() == Some("E_PROTECTED_ACTIVATION_UNKNOWN")));
            if quarantined { Error::Quarantined } else { Error::Initialization(error) }
        },
    }
}
