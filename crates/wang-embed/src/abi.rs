//! Stable C ABI surface for `wang-embed`.
//!
//! All structures here are `repr(C)` so a C/C#/Unity host can lay them out
//! directly. `WangValue` strings are sized UTF-8, including embedded zeros.
//! Some legacy name/config inputs use C strings; see the C header. Returned
//! text is borrowed until the next call on the same engine handle.

use std::ffi::c_void;
use std::mem::{align_of, size_of};

/// Check the representable layout only. Callers still own the contract that
/// a non-null input points into one readable allocation for the entire view.
pub(crate) fn sized_input_fits<T>(address: usize, count: usize) -> bool {
    address % align_of::<T>() == 0
        && count.checked_mul(size_of::<T>()).is_some_and(|bytes| {
            bytes <= isize::MAX as usize && address.checked_add(bytes).is_some()
        })
}

/// Bumped on any incompatible ABI change. 1 = first stable embedding ABI.
pub const WANG_EMBED_ABI_VERSION: u32 = 1;

/// Status codes returned by every `wang_embed_*` entry point.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WangStatus {
    /// Call succeeded.
    Ok = 0,
    /// A required pointer was null.
    Null = 1,
    /// Configuration or argument layout is invalid.
    Invalid = 2,
    /// Parse / type-check failed; details are on the error callback.
    Compile = 3,
    /// Runtime error while executing Wang code.
    Runtime = 4,
    /// Requested module cannot be resolved uniquely, or function does not exist.
    NoFunction = 5,
    /// A value could not be mapped across the boundary (container / fn ref).
    UnsupportedValue = 6,
    /// Blocking host call refused in single-thread mode or same-thread C engine reentry.
    Blocking = 7,
    /// Other internal failure.
    Unknown = 8,
    /// A value token used with a live engine is not in that engine's registry
    /// (released, foreign, or retained after the original engine shut down).
    StaleHandle = 9,
    /// Checked initialization refused the requested version or a C structure size.
    AbiMismatch = 10,
}

impl WangStatus {
    pub fn as_i32(self) -> i32 {
        self as i32
    }
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WangValueKind {
    Void = 0,
    Bool = 1,
    Int = 2,
    UInt = 3,
    Float = 4,
    Str = 5,
    /// Array / list / set / queue / map container. Not mapped across v1 ABI.
    Array = 6,
    /// Class instance or json value. Not mapped across v1 ABI.
    Obj = 7,
    /// Fn reference or other unsupported value.
    Unsupported = 8,
    /// Boundary reference to an engine-owned container / class instance. The
    /// handle id lives in `u`; resolved through the value registry.
    Handle = 9,
}

/// Opaque host-side reference to an engine-owned container or class instance.
///
/// Ownership: the entry stays alive until the host calls
/// `wang_embed_value_release` or the engine shuts down. Handles are not
/// valid across engines and must not be used after release.
pub type WangValueHandle = u64;

/// Boundary value. Scalars live inline; strings point into engine-owned memory.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WangValue {
    pub kind: i32,
    pub i: i64,
    pub u: u64,
    pub f: f64,
    pub s: *const std::ffi::c_char,
    pub s_len: usize,
}

impl Default for WangValue {
    fn default() -> Self {
        WangValue {
            kind: WangValueKind::Void as i32,
            i: 0,
            u: 0,
            f: 0.0,
            s: std::ptr::null(),
            s_len: 0,
        }
    }
}

/// Structured diagnostic handed to the host error callback.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct WangError {
    pub code: i32,
    pub module: *const std::ffi::c_char,
    pub module_len: usize,
    pub path: *const std::ffi::c_char,
    pub path_len: usize,
    pub message: *const std::ffi::c_char,
    pub message_len: usize,
}

/// Host-defined native function invoked from Wang via `extern fn`.
///
/// The callback fills `out` and returns a [`WangStatus`] code. String
/// arguments remain valid for the call duration; a string written into `out`
/// is copied by the engine before returning to Wang.
pub type WangHostFn = Option<
    extern "C" fn(
        user: *mut c_void,
        args: *const WangValue,
        argc: usize,
        out: *mut WangValue,
    ) -> i32,
>;

/// Diagnostic callback. Fires on compile / runtime / binding failures.
pub type WangErrorCb = Option<extern "C" fn(user: *mut c_void, err: *const WangError)>;

/// Engine construction configuration. Zero-initialize, then fill fields.
#[repr(C)]
pub struct WangConfig {
    /// Sandbox root. Null means unset; a non-null pointer with length 0 is a C string.
    /// FS capability enforcement is currently a placeholder; see docs/embedding.md.
    pub sandbox_root: *const std::ffi::c_char,
    pub sandbox_root_len: usize,
    /// NUL-terminated embedded package names. Nonempty lists restrict package
    /// imports when using checked initialization; legacy initialization stores
    /// the list without enforcement. Zero count preserves the ordinary loader.
    pub allowed_modules: *const *const std::ffi::c_char,
    pub allowed_count: usize,
    /// Non-zero = WebGL / single-thread mode: no host blocking calls, cooperative
    /// degradation. OS-thread coroutine pool gating is still core-side.
    pub single_thread: i32,
    pub error_cb: WangErrorCb,
    pub error_user: *mut c_void,
}

impl Default for WangConfig {
    fn default() -> Self {
        WangConfig {
            sandbox_root: std::ptr::null(),
            sandbox_root_len: 0,
            allowed_modules: std::ptr::null(),
            allowed_count: 0,
            single_thread: 0,
            error_cb: None,
            error_user: std::ptr::null_mut(),
        }
    }
}
