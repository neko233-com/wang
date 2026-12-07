//! `#[no_mangle]` C ABI entry points. Thin wrappers over [`WangEngine`];
//! all real logic lives in the safe Rust layer so panics stay contained.

use std::ffi::{c_char, c_void};

use crate::abi::{
    WangConfig, WangErrorCb, WangHostFn, WangStatus, WangValue, WANG_EMBED_ABI_VERSION,
};
use crate::engine::WangEngine;
use crate::host::EmbedHost;

/// Read a pointer + length string. Length 0 means NUL-terminated.
///
/// # Safety
/// `ptr` must be valid for `len` bytes when `len > 0`.
unsafe fn read_str<'a>(ptr: *const c_char, len: usize) -> Result<&'a str, WangStatus> {
    if ptr.is_null() {
        return Ok("");
    }
    let bytes = if len == 0 {
        std::ffi::CStr::from_ptr(ptr).to_bytes()
    } else {
        std::slice::from_raw_parts(ptr as *const u8, len)
    };
    std::str::from_utf8(bytes).map_err(|_| WangStatus::Invalid)
}

/// # Safety
/// Returns a mutable borrow only when `raw` is a live engine handle.
unsafe fn engine_mut(raw: *mut WangEngine) -> Result<&'static mut WangEngine, WangStatus> {
    if raw.is_null() {
        Err(WangStatus::Null)
    } else {
        Ok(&mut *raw)
    }
}

/// ABI version. Bump on incompatible layout changes.
#[no_mangle]
pub extern "C" fn wang_embed_abi_version() -> u32 {
    WANG_EMBED_ABI_VERSION
}

/// Construct a new isolated engine. Returns null on an invalid config.
#[no_mangle]
pub extern "C" fn wang_embed_init(cfg: *const WangConfig) -> *mut WangEngine {
    if cfg.is_null() {
        return std::ptr::null_mut();
    }
    // Safety: caller promises `cfg` points to a valid initialized config.
    let config = unsafe { &*cfg };
    let mut host = EmbedHost::new(config.single_thread != 0);

    // Safety: read_str validates UTF-8; null root means "unset".
    unsafe {
        if let Ok(root) = read_str(config.sandbox_root, config.sandbox_root_len) {
            if !root.is_empty() {
                host.sandbox_root = Some(root.to_string());
            }
        }
        if !config.allowed_modules.is_null() && config.allowed_count > 0 {
            for index in 0..config.allowed_count {
                let entry = *config.allowed_modules.add(index);
                if let Ok(name) = read_str(entry, 0) {
                    if !name.is_empty() {
                        host.allowed_modules.push(name.to_string());
                    }
                }
            }
        }
    }

    let engine = WangEngine::new(host, config.error_cb, config.error_user);
    Box::into_raw(engine)
}

/// Destroy an engine and release every interpreter-owned resource. A new
/// engine may be initialized afterwards; no globals or hot vars survive.
#[no_mangle]
pub extern "C" fn wang_embed_shutdown(engine: *mut WangEngine) {
    if !engine.is_null() {
        // Safety: handle came from `wang_embed_init`.
        let _ = unsafe { Box::from_raw(engine) };
    }
}

/// Compile and run an in-memory source string. `out` receives `main`'s value.
#[no_mangle]
pub extern "C" fn wang_embed_eval(
    engine: *mut WangEngine,
    src: *const c_char,
    src_len: usize,
    out: *mut WangValue,
) -> i32 {
    let engine = match unsafe { engine_mut(engine) } {
        Ok(engine) => engine,
        Err(status) => return status.as_i32(),
    };
    // Safety: `src` valid for `src_len` bytes.
    let source = match unsafe { read_str(src, src_len) } {
        Ok(source) => source,
        Err(status) => return status.as_i32(),
    };
    engine.eval(source, out).as_i32()
}

/// Load a `.wanglib` byte image as the initial program.
#[no_mangle]
pub extern "C" fn wang_embed_load_bytecode(
    engine: *mut WangEngine,
    buf: *const u8,
    len: usize,
) -> i32 {
    let engine = match unsafe { engine_mut(engine) } {
        Ok(engine) => engine,
        Err(status) => return status.as_i32(),
    };
    if buf.is_null() && len > 0 {
        return WangStatus::Null.as_i32();
    }
    // Safety: `buf` valid for `len` bytes.
    let bytes = unsafe { std::slice::from_raw_parts(buf, len) };
    engine.load_archive(bytes).as_i32()
}

/// Call a module-level function. `module` may be null / empty for the entry
/// module. `args` may be null when `argc == 0`.
#[no_mangle]
pub extern "C" fn wang_embed_call(
    engine: *mut WangEngine,
    module: *const c_char,
    module_len: usize,
    func: *const c_char,
    func_len: usize,
    args: *const WangValue,
    argc: usize,
    out: *mut WangValue,
) -> i32 {
    let engine = match unsafe { engine_mut(engine) } {
        Ok(engine) => engine,
        Err(status) => return status.as_i32(),
    };
    // Safety: string pointers valid for their lengths.
    let module = match unsafe { read_str(module, module_len) } {
        Ok(module) => module,
        Err(status) => return status.as_i32(),
    };
    let func = match unsafe { read_str(func, func_len) } {
        Ok(func) => func,
        Err(status) => return status.as_i32(),
    };
    let argv: &[WangValue] = if args.is_null() || argc == 0 {
        &[]
    } else {
        // Safety: `args` valid for `argc` entries.
        unsafe { std::slice::from_raw_parts(args, argc) }
    };
    let module_opt = if module.is_empty() { None } else { Some(module) };
    engine.call(module_opt, func, argv, out).as_i32()
}

/// Bind a native callback to an `extern fn` name.
#[no_mangle]
pub extern "C" fn wang_embed_register_host_fn(
    engine: *mut WangEngine,
    name: *const c_char,
    name_len: usize,
    callback: WangHostFn,
    user: *mut c_void,
) -> i32 {
    let engine = match unsafe { engine_mut(engine) } {
        Ok(engine) => engine,
        Err(status) => return status.as_i32(),
    };
    // Safety: `name` valid for `name_len` bytes.
    let name = match unsafe { read_str(name, name_len) } {
        Ok(name) => name,
        Err(status) => return status.as_i32(),
    };
    if name.is_empty() {
        return WangStatus::Invalid.as_i32();
    }
    engine.register_host_fn(name, callback, user);
    WangStatus::Ok.as_i32()
}

/// Hot-swap a `.wanglib` image. Failure keeps the previous program serving.
#[no_mangle]
pub extern "C" fn wang_embed_hot_reload(
    engine: *mut WangEngine,
    buf: *const u8,
    len: usize,
) -> i32 {
    let engine = match unsafe { engine_mut(engine) } {
        Ok(engine) => engine,
        Err(status) => return status.as_i32(),
    };
    if buf.is_null() && len > 0 {
        return WangStatus::Null.as_i32();
    }
    // Safety: `buf` valid for `len` bytes.
    let bytes = unsafe { std::slice::from_raw_parts(buf, len) };
    engine.hot_reload(bytes).as_i32()
}

/// Replace the diagnostic callback.
#[no_mangle]
pub extern "C" fn wang_embed_set_error_cb(
    engine: *mut WangEngine,
    cb: WangErrorCb,
    user: *mut c_void,
) {
    if let Ok(engine) = unsafe { engine_mut(engine) } {
        engine.set_error_cb(cb, user);
    }
}
