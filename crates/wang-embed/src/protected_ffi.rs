//! Versioned synchronous C adaptor for the explicit finite protected App.
//! The provider is trusted by the embedding application, not by this FFI.

use std::{
    cell::Cell, collections::BTreeSet, ffi::c_void, io::Write, mem::size_of, ptr, slice, str,
    panic::{catch_unwind, AssertUnwindSafe},
};
use wang_core::{
    interp::trusted_activation::{
        Activation, ActivationOwner, ActivationTransaction, AuthoritativeSlot, Config,
        DeploymentBinding, Error, FINITE_RECORD_BYTES, FINITE_WIRE_LIMIT, FiniteProtectedSession, ProviderUnavailable,
        StoredRecord, TrustedActivationProvider, Verifier,
    },
    wanglib::{ArchiveTarget, publisher::{PublisherPolicy, encrypted::EncryptedPublisherPolicy}},
};

const ABI: u32 = 1;
const RECORD: usize = 112;
const BINDING_BYTES: usize = 32;
const SIGNED: u32 = 1;
const ENCRYPTED: u32 = 2;
const FRESH: u32 = 1;
const ENROLLED: u32 = 2;
const RUN: u32 = 1;
const OFFER: u32 = 2;
const END: u32 = 3;
const OPEN_EVENT: u32 = 1;
const RUN_EVENT: u32 = 2;
const RELOAD_EVENT: u32 = 3;
const METADATA_EVENT: u32 = 4;
const REFUSAL_EVENT: u32 = 5;

const OK: i32 = 0;
const BAD_ABI: i32 = 1;
const INVALID: i32 = 2;
const UNAVAILABLE: i32 = 3;
const OFFER_REFUSED: i32 = 4;
const ORDER_REFUSED: i32 = 5;
const INELIGIBLE: i32 = 6;
const QUARANTINED: i32 = 7;
const REENTRANT: i32 = 8;
const DRIVER_STOPPED: i32 = 9;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WangProtectedConfigV1 {
    pub transport: u32,
    pub epoch: u32,
    pub profile_sha256: [u8; 32],
    pub publisher_ed25519: [u8; 32],
    pub credential_id: [u8; 32],
    pub recipient: [u8; 16],
    pub product_len: u32,
    pub channel_len: u32,
    pub product: [u8; 63],
    pub channel: [u8; 63],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WangProtectedSlotV1 {
    pub kind: u32,
    pub reserved: u32,
    pub data: [u8; RECORD],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WangProtectedActionV1 {
    pub kind: u32,
    pub reserved: u32,
    pub wire_len: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WangProtectedEventV1 {
    pub kind: u32,
    pub status: i32,
    pub entry: i32,
    pub reserved: u32,
    pub sequence: u64,
    pub inner_sha256: [u8; 32],
}

type Acquire = unsafe extern "C" fn(*mut c_void, *const u8, *mut *mut c_void) -> i32;
type Release = unsafe extern "C" fn(*mut c_void);
type Begin = unsafe extern "C" fn(*mut c_void, *mut *mut c_void) -> i32;
type Slot = unsafe extern "C" fn(*mut c_void, *mut WangProtectedSlotV1) -> i32;
type Read = unsafe extern "C" fn(*mut c_void, *const u8, *mut u8, usize, *mut usize) -> i32;
type Stage = unsafe extern "C" fn(*mut c_void, *const u8, *const u8, usize) -> i32;
type Replace = unsafe extern "C" fn(*mut c_void, *const WangProtectedSlotV1, *const WangProtectedSlotV1) -> i32;
type Drive = unsafe extern "C" fn(*mut c_void, *const WangProtectedEventV1,
    *mut WangProtectedActionV1, *mut u8, usize) -> i32;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WangProtectedProviderV1 {
    pub user: *mut c_void,
    pub acquire: Option<Acquire>,
    pub release: Option<Release>,
    pub begin: Option<Begin>,
    pub end: Option<Release>,
    pub slot: Option<Slot>,
    pub read_wire: Option<Read>,
    pub stage_wire: Option<Stage>,
    pub replace: Option<Replace>,
}

const _: () = {
    assert!(FINITE_WIRE_LIMIT == 16_384 && FINITE_RECORD_BYTES == RECORD);
    assert!(size_of::<WangProtectedConfigV1>() == 256);
    assert!(size_of::<WangProtectedProviderV1>() == 72);
    assert!(size_of::<WangProtectedSlotV1>() == 120);
    assert!(size_of::<WangProtectedActionV1>() == 16);
    assert!(size_of::<WangProtectedEventV1>() == 56);
};

#[derive(Clone, Copy)]
struct Callbacks {
    acquire: Acquire,
    release: Release,
    begin: Begin,
    end: Release,
    slot: Slot,
    read_wire: Read,
    stage_wire: Stage,
    replace: Replace,
}

struct Provider { user: *mut c_void, callbacks: Callbacks }
struct Owner { token: *mut c_void, callbacks: Callbacks }
struct Transaction<'a> { token: *mut c_void, owner: &'a mut Owner }

impl Provider {
    fn new(table: WangProtectedProviderV1) -> Option<Self> {
        Some(Self { user: table.user, callbacks: Callbacks {
            acquire: table.acquire?, release: table.release?, begin: table.begin?, end: table.end?,
            slot: table.slot?, read_wire: table.read_wire?, stage_wire: table.stage_wire?,
            replace: table.replace?,
        } })
    }
}

impl TrustedActivationProvider for Provider {
    fn acquire(&mut self, binding: DeploymentBinding)
        -> Result<Box<dyn ActivationOwner + '_>, ProviderUnavailable>
    {
        let digest = binding.digest();
        let mut token = ptr::null_mut();
        let rc = unsafe { (self.callbacks.acquire)(self.user, digest.as_ptr(), &mut token) };
        if rc != 0 || token.is_null() { return Err(ProviderUnavailable); }
        Ok(Box::new(Owner { token, callbacks: self.callbacks }))
    }
}

impl Drop for Owner {
    fn drop(&mut self) { unsafe { (self.callbacks.release)(self.token) }; }
}

impl ActivationOwner for Owner {
    fn transaction(&mut self) -> Result<Box<dyn ActivationTransaction + '_>, ProviderUnavailable> {
        let mut token = ptr::null_mut();
        let rc = unsafe { (self.callbacks.begin)(self.token, &mut token) };
        if rc != 0 || token.is_null() { return Err(ProviderUnavailable); }
        Ok(Box::new(Transaction { token, owner: self }))
    }
}

impl Drop for Transaction<'_> {
    fn drop(&mut self) { unsafe { (self.owner.callbacks.end)(self.token) }; }
}

impl WangProtectedSlotV1 {
    fn decode(self) -> Result<AuthoritativeSlot, ProviderUnavailable> {
        if self.reserved != 0 { return Err(ProviderUnavailable); }
        match self.kind {
            FRESH if self.data[32..].iter().all(|b| *b == 0) => {
                let bootstrap_wire_sha256 = self.data[..32].try_into().map_err(|_| ProviderUnavailable)?;
                Ok(AuthoritativeSlot::Fresh { bootstrap_wire_sha256 })
            }
            ENROLLED => StoredRecord::from_storage(&self.data).map(AuthoritativeSlot::Enrolled)
                .ok_or(ProviderUnavailable),
            _ => Err(ProviderUnavailable),
        }
    }

    fn encode(slot: &AuthoritativeSlot) -> Self {
        let mut data = [0; RECORD];
        let kind = match slot {
            AuthoritativeSlot::Fresh { bootstrap_wire_sha256 } => {
                data[..32].copy_from_slice(bootstrap_wire_sha256);
                FRESH
            }
            AuthoritativeSlot::Enrolled(record) => {
                data.copy_from_slice(record.bytes());
                ENROLLED
            }
        };
        Self { kind, reserved: 0, data }
    }
}

impl ActivationTransaction for Transaction<'_> {
    fn slot(&mut self) -> Result<AuthoritativeSlot, ProviderUnavailable> {
        let mut out = WangProtectedSlotV1 { kind: 0, reserved: 0, data: [0; RECORD] };
        let rc = unsafe { (self.owner.callbacks.slot)(self.token, &mut out) };
        if rc != 0 { return Err(ProviderUnavailable); }
        out.decode()
    }

    fn read_wire(&mut self, digest: &[u8; 32], maximum: usize, sink: &mut dyn Write)
        -> Result<(), ProviderUnavailable>
    {
        if maximum == 0 || maximum > FINITE_WIRE_LIMIT { return Err(ProviderUnavailable); }
        let mut out = [0u8; FINITE_WIRE_LIMIT];
        let mut n = usize::MAX;
        let rc = unsafe { (self.owner.callbacks.read_wire)(
            self.token, digest.as_ptr(), out.as_mut_ptr(), maximum, &mut n,
        ) };
        // Core authenticates and hashes the resulting exact immutable bytes;
        // a short or inconsistent successful read cannot become an archive.
        if rc != 0 || n == 0 || n > maximum { return Err(ProviderUnavailable); }
        sink.write_all(&out[..n]).map_err(|_| ProviderUnavailable)
    }

    fn stage_wire(&mut self, digest: &[u8; 32], wire: &[u8]) -> Result<(), ProviderUnavailable> {
        if wire.is_empty() || wire.len() > FINITE_WIRE_LIMIT { return Err(ProviderUnavailable); }
        let rc = unsafe { (self.owner.callbacks.stage_wire)(self.token, digest.as_ptr(), wire.as_ptr(), wire.len()) };
        if rc == 0 { Ok(()) } else { Err(ProviderUnavailable) }
    }

    fn replace(&mut self, expected: &AuthoritativeSlot, candidate: &StoredRecord)
        -> Result<(), ProviderUnavailable>
    {
        let expected = WangProtectedSlotV1::encode(expected);
        let next = WangProtectedSlotV1::encode(&AuthoritativeSlot::Enrolled(candidate.clone()));
        let rc = unsafe { (self.owner.callbacks.replace)(self.token, &expected, &next) };
        // No interpretation of a failed acknowledgment as rollback. Core
        // observes the exact authoritative slot under this same transaction.
        if rc == 0 { Ok(()) } else { Err(ProviderUnavailable) }
    }
}

thread_local! { static ACTIVE: Cell<bool> = const { Cell::new(false) }; }

struct ScopedEntry;

impl ScopedEntry {
    fn enter() -> Result<Self, i32> {
        match ACTIVE.try_with(|slot| slot.replace(true)) {
            Ok(false) => Ok(Self),
            _ => Err(REENTRANT),
        }
    }
}

impl Drop for ScopedEntry {
    fn drop(&mut self) { let _ = ACTIVE.try_with(|slot| slot.set(false)); }
}

fn status(error: &Error) -> i32 {
    match error {
        Error::InvalidConfig | Error::InvalidStart => INVALID,
        Error::InvalidOffer(_) => OFFER_REFUSED,
        Error::ReleaseOrder => ORDER_REFUSED,
        Error::Unavailable | Error::Identity => UNAVAILABLE,
        Error::Initialization(_) => INELIGIBLE,
        Error::Quarantined => QUARANTINED,
    }
}

fn event(session: &FiniteProtectedSession<'_, '_>, kind: u32, status_code: i32, entry: i32)
    -> Result<WangProtectedEventV1, i32>
{
    let stamp = session.committed_stamp().map_err(|error| status(&error))?;
    Ok(WangProtectedEventV1 {
        kind, status: status_code, entry, reserved: 0, sequence: stamp.sequence.get(),
        inner_sha256: stamp.inner_sha256,
    })
}

fn drive_session(
    config: Config<'_>, provider: &mut Provider, bootstrap: Option<&[u8]>, drive: Drive,
    user: *mut c_void,
) -> Result<(), i32> {
    let mut session = FiniteProtectedSession::open(config, provider, bootstrap)
        .map_err(|error| status(&error))?;
    let mut last = event(&session, OPEN_EVENT, OK, 0)?;
    let mut scratch = [0u8; FINITE_WIRE_LIMIT];
    loop {
        let mut action = WangProtectedActionV1 { kind: 0, reserved: 0, wire_len: 0 };
        // The driver has no session pointer and is never called under a
        // provider short transaction or from an executed Wang frame.
        scratch.fill(0);
        if unsafe { drive(user, &last, &mut action, scratch.as_mut_ptr(), scratch.len()) } != 0 {
            return Err(DRIVER_STOPPED);
        }
        if action.reserved != 0 { return Err(INVALID); }
        let (kind, value, error) = match (action.kind, action.wire_len) {
            (END, 0) => return Ok(()),
            (RUN, 0) => match session.run_committed() {
                Ok(value) => (RUN_EVENT, value, OK),
                Err(error) => (REFUSAL_EVENT, 0, status(&error)),
            },
            (OFFER, n) if n > 0 && n <= FINITE_WIRE_LIMIT => match session.activate_idle(&scratch[..n]) {
                Ok(Activation::Reloaded) => (RELOAD_EVENT, 0, OK),
                Ok(Activation::MetadataOnly) => (METADATA_EVENT, 0, OK),
                Err(error) => (REFUSAL_EVENT, 0, status(&error)),
            },
            _ => return Err(INVALID),
        };
        if matches!(error, QUARANTINED | UNAVAILABLE) { return Err(error); }
        last = event(&session, kind, error, value)?;
    }
}

fn label(input: &[u8; 63], len: u32) -> Result<&str, i32> {
    let index = usize::try_from(len).map_err(|_| INVALID)?;
    let (visible, tail) = input.split_at_checked(index).ok_or(INVALID)?;
    if !tail.iter().all(|b| *b == 0) { return Err(INVALID); }
    str::from_utf8(visible).map_err(|_| INVALID)
}

enum PublicTransport { Signed, Encrypted }

fn public_config(config: &WangProtectedConfigV1) -> Result<(PublisherPolicy<'_>, PublicTransport), i32> {
    let product = label(&config.product, config.product_len)?;
    let channel = label(&config.channel, config.channel_len)?;
    if config.profile_sha256 == [0; 32] || config.publisher_ed25519 == [0; 32] {
        return Err(INVALID);
    }
    let publisher = PublisherPolicy::new(config.publisher_ed25519, product, channel, ArchiveTarget::App)
        .map_err(|_| INVALID)?;
    let transport = match config.transport {
        SIGNED if config.epoch == 0 && config.recipient == [0; 16] && config.credential_id == [0; 32] =>
            PublicTransport::Signed,
        ENCRYPTED if config.epoch != 0 && config.recipient != [0; 16] && config.credential_id != [0; 32] =>
            PublicTransport::Encrypted,
        _ => return Err(INVALID),
    };
    Ok((publisher, transport))
}

/// Derive the finite App's opaque provider lookup identity from public
/// deployment configuration only. See examples/embed/wang_protected_app.h
/// for the exact caller-owned input and output buffer contract.
#[no_mangle]
pub unsafe extern "C" fn wang_embed_protected_deployment_binding_v1(
    version: u32, config_size: usize, config: *const WangProtectedConfigV1,
    out_binding: *mut u8, out_binding_len: usize,
) -> i32 {
    if version != ABI || config_size != size_of::<WangProtectedConfigV1>() {
        return BAD_ABI;
    }
    if config.is_null() || out_binding.is_null() || out_binding_len != BINDING_BYTES {
        return INVALID;
    }
    let derived = catch_unwind(AssertUnwindSafe(|| -> Result<[u8; BINDING_BYTES], i32> {
        let config = unsafe { config.read() };
        let (publisher, transport) = public_config(&config)?;
        let binding = match transport {
            PublicTransport::Signed => DeploymentBinding::for_finite_signed_app(
                config.profile_sha256, &publisher,
            ),
            PublicTransport::Encrypted => DeploymentBinding::for_finite_encrypted_app(
                config.profile_sha256, &publisher, config.recipient, config.epoch, config.credential_id,
            ),
        }.map_err(|_| INVALID)?;
        Ok(binding.digest())
    }));
    match derived {
        Ok(Ok(binding)) => {
            // Only publish the complete result after all checks succeed.
            unsafe { ptr::copy_nonoverlapping(binding.as_ptr(), out_binding, BINDING_BYTES) };
            OK
        }
        Ok(Err(error)) => error,
        Err(_) => INVALID,
    }
}

unsafe fn copy_input(ptr: *const u8, len: usize, max: usize) -> Result<Vec<u8>, i32> {
    match (ptr.is_null(), len) {
        (true, 0) => Ok(Vec::new()),
        (false, n) if n > 0 && n <= max => Ok(unsafe { slice::from_raw_parts(ptr, n) }.to_vec()),
        _ => Err(INVALID),
    }
}

/// Run one explicit finite protected Win64 App session. The independent C
/// contract, including caller safety and provider requirements, is in
/// examples/embed/wang_protected_app.h.
#[no_mangle]
pub unsafe extern "C" fn wang_embed_protected_session_v1(
    version: u32, config_size: usize, provider_size: usize, slot_size: usize,
    action_size: usize, event_size: usize, config: *const WangProtectedConfigV1,
    provider: *const WangProtectedProviderV1, bootstrap: *const u8, bootstrap_len: usize,
    root_secret: *const u8, root_secret_len: usize, drive: Option<Drive>, drive_user: *mut c_void,
) -> i32 {
    let Ok(_guard) = ScopedEntry::enter() else { return REENTRANT; };
    if version != ABI || config_size != size_of::<WangProtectedConfigV1>()
        || provider_size != size_of::<WangProtectedProviderV1>() || slot_size != size_of::<WangProtectedSlotV1>()
        || action_size != size_of::<WangProtectedActionV1>() || event_size != size_of::<WangProtectedEventV1>()
    {
        return BAD_ABI;
    }
    let Some(drive) = drive else { return INVALID; };
    if config.is_null() || provider.is_null() { return INVALID; }
    let result = catch_unwind(AssertUnwindSafe(|| -> Result<(), i32> {
        // Copy small caller inputs before invoking any mutable C context.
        let config = unsafe { config.read() };
        let mut provider = Provider::new(unsafe { provider.read() }).ok_or(INVALID)?;
        let bootstrap = unsafe { copy_input(bootstrap, bootstrap_len, FINITE_WIRE_LIMIT) }?;
        let bootstrap = (!bootstrap.is_empty()).then_some(bootstrap.as_slice());
        let (signed, transport) = public_config(&config)?;
        let mut local_secret = [0u8; 32];
        let verifier = match transport {
            PublicTransport::Signed if root_secret.is_null() && root_secret_len == 0 =>
                Verifier::Signed(signed),
            PublicTransport::Encrypted if !root_secret.is_null() && root_secret_len == 32 =>
            {
                local_secret.copy_from_slice(unsafe { slice::from_raw_parts(root_secret, 32) });
                let policy = EncryptedPublisherPolicy::new(&signed, &local_secret, config.recipient, config.epoch)
                    .map_err(|_| INVALID)?;
                Verifier::Encrypted { policy, credential_id: config.credential_id }
            }
            _ => return Err(INVALID),
        };
        drive_session(
            Config { profile: config.profile_sha256, verifier, max_capabilities: BTreeSet::new() },
            &mut provider, bootstrap, drive, drive_user,
        )
    }));
    match result {
        Ok(Ok(())) => OK,
        Ok(Err(status)) => status,
        Err(_) => QUARANTINED,
    }
}
