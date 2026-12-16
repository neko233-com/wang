//! Additive Win64 C game-loop ABI. The legacy path-based ABI stays at 1.
use std::{
    cell::RefCell,
    collections::BTreeMap,
    panic::{catch_unwind, AssertUnwindSafe},
    ptr, slice, str,
    sync::atomic::{AtomicU64, Ordering},
};
use wang_core::host::StdHost;

use super::{HostedArchiveSession, HostedArchiveUpdate};

const MAX_ARCHIVE: usize = 64 * 1024 * 1024;
const MAX_ENTRY: usize = 256;
const MAX_SESSIONS: usize = 16;

const OK: i32 = 0;
const UNCHANGED: i32 = 1;
const COMMITTED: i32 = 2;
const INVALID: i32 = -1;
const UNAVAILABLE: i32 = -2;
const BUSY: i32 = -3;
const REJECTED: i32 = -4;
const STEP_FAILED: i32 = -5;
const INTERNAL: i32 = -6;
const LIMIT: i32 = -7;

type Session = HostedArchiveSession<StdHost>;

enum Slot {
    Ready(Box<Session>),
    Busy,
    Poisoned,
}

// Never reuse a token, even between different owning threads. No foreign
// token is converted to a pointer or used to find another thread's registry.
static NEXT: AtomicU64 = AtomicU64::new(1);
thread_local! {
    static REGISTRY: RefCell<BTreeMap<u64, Slot>> = const { RefCell::new(BTreeMap::new()) };
}

fn call(operation: impl FnOnce() -> Result<i32, i32>) -> i32 {
    match catch_unwind(AssertUnwindSafe(operation)) {
        Ok(Ok(status)) | Ok(Err(status)) => status,
        Err(payload) => {
            dispose_panic(payload);
            INTERNAL
        }
    }
}

// Retire ordinary unwind payloads outside every registry borrow. A payload
// can have a user-defined destructor; if that destructor panics too, abort
// before ever dropping the second payload or unwinding across C.
fn dispose_panic(payload: Box<dyn std::any::Any + Send>) {
    match catch_unwind(AssertUnwindSafe(move || drop(payload))) {
        Ok(()) => {}
        Err(_destructor_panic) => std::process::abort(),
    }
}

fn registry<T>(operation: impl FnOnce(&mut BTreeMap<u64, Slot>) -> Result<T, i32>) -> Result<T, i32> {
    REGISTRY.try_with(|cells| {
        let mut slots = cells.try_borrow_mut().map_err(|_| BUSY)?;
        operation(&mut slots)
    }).map_err(|_| UNAVAILABLE)?
}

fn reserve() -> Result<u64, i32> {
    registry(|slots| {
        if slots.len() >= MAX_SESSIONS { return Err(LIMIT); }
        let token = NEXT.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .map_err(|_| INTERNAL)?;
        slots.insert(token, Slot::Busy);
        Ok(token)
    })
}

fn release_reservation(token: u64) {
    let _ = registry(|slots| {
        if matches!(slots.get(&token), Some(Slot::Busy)) {
            slots.remove(&token);
        }
        Ok(())
    });
}

fn replace_busy(token: u64, next: Slot) -> Result<(), i32> {
    registry(|slots| {
        let slot = slots.get_mut(&token).ok_or(INTERNAL)?;
        if !matches!(slot, Slot::Busy) { return Err(INTERNAL); }
        *slot = next;
        Ok(())
    })
}

fn with_session<T>(token: u64, operation: impl FnOnce(&mut Session) -> Result<T, i32>) -> Result<T, i32> {
    if token == 0 { return Err(INVALID); }
    let mut session = registry(|slots| {
        let slot = slots.get_mut(&token).ok_or(UNAVAILABLE)?;
        match slot {
            Slot::Ready(_) => {}
            Slot::Busy => return Err(BUSY),
            Slot::Poisoned => return Err(UNAVAILABLE),
        }
        let Slot::Ready(session) = std::mem::replace(slot, Slot::Busy) else { unreachable!() };
        Ok(session)
    })?;
    // No registry borrow survives a Wang frame or native call. A same-thread
    // reentrant operation on this token can neither borrow nor drop the VM.
    match catch_unwind(AssertUnwindSafe(|| operation(&mut session))) {
        Ok(result) => {
            replace_busy(token, Slot::Ready(session))?;
            result
        }
        Err(payload) => {
            replace_busy(token, Slot::Poisoned)?;
            dispose_panic(payload);
            drop(session);
            Err(INTERNAL)
        }
    }
}

unsafe fn copy_bytes(data: *const u8, len: usize, cap: usize) -> Result<Vec<u8>, i32> {
    if data.is_null() || len == 0 { return Err(INVALID); }
    if len > cap || len > isize::MAX as usize { return Err(LIMIT); }
    if (data as usize).checked_add(len).is_none() { return Err(INVALID); }
    // SAFETY: bounded arithmetic cannot establish allocation validity; the
    // C caller promises readable immutable input for this synchronous copy.
    Ok(unsafe { slice::from_raw_parts(data, len) }.to_vec())
}

#[no_mangle]
pub extern "C" fn wang_host_session_abi_version() -> u32 { 1 }

/// Create a session around one exact caller-trusted ordinary archive.
///
/// # Safety
/// Nonempty byte spans must be readable and stable for the call; out_session
/// must be aligned and writable, separate from the inputs.
#[no_mangle]
pub unsafe extern "C" fn wang_host_session_create(
    archive: *const u8, archive_len: usize, entry: *const u8, entry_len: usize,
    out_session: *mut u64,
) -> i32 {
    call(|| {
        if out_session.is_null() || !out_session.is_aligned() { return Err(INVALID); }
        let token = reserve()?;
        let opened = catch_unwind(AssertUnwindSafe(|| {
            let name = unsafe { copy_bytes(entry, entry_len, MAX_ENTRY) }?;
            let name = str::from_utf8(&name).map_err(|_| INVALID)?;
            let bytes = unsafe { copy_bytes(archive, archive_len, MAX_ARCHIVE) }?;
            Session::open(StdHost::with_args(Vec::new()), &bytes, name).map_err(|_| REJECTED)
        }));
        match opened {
            Ok(Ok(session)) => {
                replace_busy(token, Slot::Ready(Box::new(session)))?;
                unsafe { ptr::write(out_session, token) };
                Ok(OK)
            }
            Ok(Err(status)) => {
                release_reservation(token);
                Err(status)
            }
            Err(payload) => {
                release_reservation(token);
                dispose_panic(payload);
                Err(INTERNAL)
            }
        }
    })
}

/// Run the installed entry once. On an error out_value is not modified.
///
/// # Safety
/// out_value must be aligned and writable for the duration of the call.
#[no_mangle]
pub unsafe extern "C" fn wang_host_session_tick(token: u64, out_value: *mut i32) -> i32 {
    call(|| {
        if out_value.is_null() || !out_value.is_aligned() { return Err(INVALID); }
        let value = with_session(token, |session| session.step().map_err(|_| STEP_FAILED))?;
        unsafe { ptr::write(out_value, value) };
        Ok(OK)
    })
}

/// Apply a candidate between ticks. A rejection leaves the old VM alive.
///
/// # Safety
/// The archive span must be readable and stable for the synchronous copy.
#[no_mangle]
pub unsafe extern "C" fn wang_host_session_apply(token: u64, archive: *const u8, archive_len: usize) -> i32 {
    call(|| with_session(token, |session| {
        let bytes = unsafe { copy_bytes(archive, archive_len, MAX_ARCHIVE) }?;
        match session.apply(&bytes).map_err(|_| REJECTED)? {
            HostedArchiveUpdate::Unchanged => Ok(UNCHANGED),
            HostedArchiveUpdate::Committed => Ok(COMMITTED),
        }
    }))
}

#[no_mangle]
pub extern "C" fn wang_host_session_drop(token: u64) -> i32 {
    call(|| {
        if token == 0 { return Err(INVALID); }
        let retired = registry(|slots| {
            match slots.get(&token) {
                None => return Err(UNAVAILABLE),
                Some(Slot::Busy) => return Err(BUSY),
                Some(_) => {}
            }
            Ok(slots.remove(&token))
        })?;
        drop(retired);
        Ok(OK)
    })
}
