//! Cross-platform dynamic-library loader behind the FFI boundary.
//!
//! | Platform | Open | Symbol | Close |
//! |---|---|---|---|
//! | Windows | `LoadLibraryW` | `GetProcAddress` | `FreeLibrary` |
//! | Linux / Android | `dlopen` | `dlsym` | `dlclose` |
//! | macOS | `dlopen` | `dlsym` | `dlclose` (libSystem) |
//!
//! Missing library or symbol MUST raise an explicit `RuntimeError` carrying
//! the library name, the symbol name and the platform detail; a missing
//! symbol is never resolved to a null fallback.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::interp::RuntimeError;
use crate::source::Span;

type R<T> = Result<T, RuntimeError>;

fn err(message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(0, Span::default(), message)
}

#[cfg(windows)]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> isize;
    fn GetProcAddress(module: isize, name: *const u8) -> usize;
    fn FreeLibrary(module: isize) -> i32;
}

#[cfg(unix)]
extern "C" {
    fn dlopen(filename: *const u8, flag: i32) -> *mut std::ffi::c_void;
    fn dlsym(handle: *mut std::ffi::c_void, symbol: *const u8) -> *mut std::ffi::c_void;
    fn dlclose(handle: *mut std::ffi::c_void) -> i32;
    fn dlerror() -> *const std::ffi::c_char;
}

#[cfg(unix)]
const RTLD_NOW: i32 = 2;
#[cfg(unix)]
const RTLD_LOCAL: i32 = 0;

struct LoadCache {
    modules: HashMap<String, isize>,
}

fn cache() -> &'static Mutex<LoadCache> {
    static CACHE: OnceLock<Mutex<LoadCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(LoadCache { modules: HashMap::new() }))
}

/// Open a dynamic library by name. Returns the raw platform handle as a
/// `usize`. Handles are cached by name so repeated `lib.open` calls reuse the
/// same loaded image.
pub fn open(name: &str) -> R<usize> {
    let mut c = cache().lock().unwrap();
    if let Some(h) = c.modules.get(name) {
        return Ok(*h as usize);
    }

    #[cfg(windows)]
    {
        let wide: Vec<u16> = name
            .encode_utf16()
            .chain(std::iter::once(0u16))
            .collect();
        let h = unsafe { LoadLibraryW(wide.as_ptr()) };
        if h == 0 {
            let detail = std::io::Error::last_os_error();
            return Err(err(format!(
                "ffi: cannot open library \"{}\": {}",
                name, detail
            )));
        }
        c.modules.insert(name.to_string(), h);
        Ok(h as usize)
    }

    #[cfg(unix)]
    {
        let cstr = format!("{}\0", name);
        let h = unsafe { dlopen(cstr.as_ptr(), RTLD_NOW | RTLD_LOCAL) };
        if h.is_null() {
            let detail = unsafe { cstr_from_dlerror() };
            return Err(err(format!(
                "ffi: cannot open library \"{}\": {}",
                name, detail
            )));
        }
        let handle = h as isize;
        c.modules.insert(name.to_string(), handle);
        Ok(handle as usize)
    }

    #[cfg(not(any(windows, unix)))]
    {
        let _ = name;
        Err(err(format!(
            "ffi: cannot open library \"{}\": dynamic loading is not available on this platform",
            name
        )))
    }
}

/// Look up the cached name for a handle, for diagnostics.
pub fn name_of(handle: usize) -> String {
    let c = cache().lock().unwrap();
    c.modules
        .iter()
        .find(|(_, h)| **h as usize == handle)
        .map(|(name, _)| name.clone())
        .unwrap_or_else(|| format!("handle 0x{:x}", handle))
}

/// Resolve a symbol inside a previously opened handle. `lib_name` is only
/// used to make the diagnostic message readable.
pub fn sym(handle: usize, lib_name: &str, symbol: &str) -> R<usize> {
    #[cfg(windows)]
    {
        let cstr = format!("{}\0", symbol);
        let addr = unsafe { GetProcAddress(handle as isize, cstr.as_ptr()) };
        if addr == 0 {
            return Err(err(format!(
                "ffi: cannot resolve `{}` in library \"{}\"",
                symbol, lib_name
            )));
        }
        Ok(addr)
    }

    #[cfg(unix)]
    {
        let cstr = format!("{}\0", symbol);
        // Clear any stale error before the lookup.
        unsafe { dlerror() };
        let addr = unsafe { dlsym(handle as *mut std::ffi::c_void, cstr.as_ptr()) };
        if addr.is_null() {
            let detail = unsafe { cstr_from_dlerror() };
            let detail = if detail.is_empty() {
                "symbol not found".to_string()
            } else {
                detail
            };
            return Err(err(format!(
                "ffi: cannot resolve `{}` in library \"{}\" ({})",
                symbol, lib_name, detail
            )));
        }
        Ok(addr as usize)
    }

    #[cfg(not(any(windows, unix)))]
    {
        let _ = (handle, lib_name, symbol);
        Err(err(format!(
            "ffi: cannot resolve `{}` in library \"{}\": dynamic loading is not available on this platform",
            symbol, lib_name
        )))
    }
}

/// Release a previously opened handle. Uncached / already-closed handles are
/// ignored rather than reported as an error.
pub fn close(handle: usize) {
    if handle == 0 {
        return;
    }
    let mut c = cache().lock().unwrap();
    c.modules.retain(|_, h| *h as usize != handle);
    #[cfg(windows)]
    {
        unsafe { FreeLibrary(handle as isize) };
    }
    #[cfg(unix)]
    {
        unsafe { dlclose(handle as *mut std::ffi::c_void) };
    }
}

#[cfg(unix)]
unsafe fn cstr_from_dlerror() -> String {
    let ptr = dlerror();
    if ptr.is_null() {
        return "unknown loader error".to_string();
    }
    std::ffi::CStr::from_ptr(ptr)
        .to_string_lossy()
        .into_owned()
}
