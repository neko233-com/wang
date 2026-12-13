//! Raw-pointer helpers for FFI (`ptr.*`).
//!
//! These are the interpreter-side mirror of the native AOT `ptr.*` builtins.
//! They operate on a raw `u64` address carried by `Value::Ptr`. Allocated
//! regions are tracked in a global table so a null dereference, an out-of-range
//! access to an owned allocation, or a double free raises an explicit
//! `RuntimeError` instead of silently corrupting memory.
//!
//! Pointers handed over by an FFI call (COM vtables, Win32 buffers) are not
//! owned by this table: only the null check applies, never a range check.

use std::alloc::{alloc, dealloc, Layout};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use crate::ffi::{self, RawRet};
use crate::ffi_loader;
use crate::interp::RuntimeError;
use crate::source::Span;
use crate::value::Value;

type R<T> = Result<T, RuntimeError>;

fn err(module: usize, span: Span, message: impl Into<String>) -> RuntimeError {
    RuntimeError::new(module, span, message)
}

fn table() -> &'static Mutex<HashMap<usize, usize>> {
    static TABLE: OnceLock<Mutex<HashMap<usize, usize>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

// Keep the allocation table locked while scanning, so Ptr.Free cannot
// release a tracked buffer before we have copied its last complete unit.
fn read_terminated<T: Copy + Default + PartialEq>(addr: usize, max_units: usize) -> Vec<T> {
    let allocations = table().lock().unwrap();
    let width = std::mem::size_of::<T>();
    let limit = allocations.iter().find_map(|(&base, &len)| {
        let offset = addr.wrapping_sub(base);
        (offset < len).then(|| (len - offset) / width)
    }).unwrap_or(max_units).min(max_units);
    let mut result = Vec::new();
    for i in 0..limit {
        // Only u8 and u16 are read. Foreign addresses are caller-owned.
        let unit = unsafe { std::ptr::read_unaligned((addr as *const T).add(i)) };
        if unit == T::default() {
            break;
        }
        result.push(unit);
    }
    result
}

fn arg(args: &[Value], index: usize, module: usize, span: Span) -> R<Value> {
    args.get(index)
        .cloned()
        .ok_or_else(|| err(module, span, format!("missing argument #{}", index + 1)))
}

fn as_i64(value: &Value, module: usize, span: Span) -> R<i64> {
    value
        .as_i64()
        .ok_or_else(|| err(module, span, format!("expected an integer, found `{}`", value.type_name())))
}

fn as_ptr(value: &Value, module: usize, span: Span) -> R<u64> {
    match value {
        Value::Ptr(addr) => Ok(*addr),
        other => Err(err(module, span, format!("expected `ptr`, found `{}`", other.type_name()))),
    }
}

fn as_f64(value: &Value, module: usize, span: Span) -> R<f64> {
    match value {
        Value::Float(f) => Ok(*f),
        Value::Int(i) => Ok(*i as f64),
        Value::UInt(u) => Ok(*u as f64),
        other => Err(err(module, span, format!("expected `float64`, found `{}`", other.type_name()))),
    }
}

/// Validate a read/write of `size` bytes at `addr`. Owned allocations are
/// range-checked against their recorded base/length; foreign (FFI) pointers are
/// only null-checked.
fn check_access(addr: u64, size: usize, op: &str, module: usize, span: Span) -> R<()> {
    if addr == 0 {
        return Err(err(module, span, format!("ptr.{}: null pointer dereference", op)));
    }
    let t = table().lock().unwrap();
    for (&base, &len) in t.iter() {
        if addr as usize >= base && (addr as usize) < base + len {
            if (addr as usize) + size > base + len {
                return Err(err(
                    module,
                    span,
                    format!("ptr.{}: access out of bounds (offset {} of {} allocated bytes)", op, size, len),
                ));
            }
            return Ok(());
        }
    }
    Ok(())
}

pub fn ptr_call(
    name: &str,
    args: &[Value],
    module: usize,
    span: Span,
) -> R<Value> {
    match name {
        "Ptr.Null" => Ok(Value::ptr(0)),
        "Ptr.Alloc" => {
            let n = as_i64(&arg(args, 0, module, span)?, module, span)?;
            if n <= 0 {
                return Err(err(module, span, "ptr.alloc: size must be a positive integer"));
            }
            let layout = Layout::array::<u8>(n as usize)
                .map_err(|e| err(module, span, format!("ptr.alloc: layout error: {}", e)))?;
            let ptr = unsafe { alloc(layout) };
            if ptr.is_null() {
                return Err(err(module, span, "ptr.alloc: out of memory"));
            }
            unsafe { std::ptr::write_bytes(ptr, 0, n as usize) };
            table()
                .lock()
                .unwrap()
                .insert(ptr as usize, n as usize);
            Ok(Value::ptr(ptr as u64))
        }
        "Ptr.Free" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            if p == 0 {
                return Err(err(module, span, "ptr.free: null pointer"));
            }
            let mut t = table().lock().unwrap();
            let len = t.remove(&(p as usize)).ok_or_else(|| {
                err(
                    module,
                    span,
                    "ptr.free: pointer not owned by the allocator (double free or dangling)",
                )
            })?;
            let layout = Layout::array::<u8>(len)
                .map_err(|e| err(module, span, format!("ptr.free: layout error: {}", e)))?;
            unsafe { dealloc(p as *mut u8, layout) };
            Ok(Value::Void)
        }
        "Ptr.Add" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            let off = as_i64(&arg(args, 1, module, span)?, module, span)?;
            Ok(Value::ptr((p as i64).wrapping_add(off) as u64))
        }
        "Ptr.Cast" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::ptr(p))
        }
        "Ptr.IsNull" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            Ok(Value::Bool(p == 0))
        }
        "Ptr.LoadI32" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            check_access(p, 4, "load_i32", module, span)?;
            let v = unsafe { std::ptr::read::<i32>(p as *const i32) };
            Ok(Value::Int(v as i64))
        }
        "Ptr.StoreI32" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            let v = as_i64(&arg(args, 1, module, span)?, module, span)?;
            check_access(p, 4, "store_i32", module, span)?;
            unsafe { std::ptr::write::<i32>(p as *mut i32, v as i32) };
            Ok(Value::Void)
        }
        "Ptr.LoadU8" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            check_access(p, 1, "load_u8", module, span)?;
            let v = unsafe { std::ptr::read::<u8>(p as *const u8) };
            Ok(Value::Int(v as i64))
        }
        "Ptr.LoadI64" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            check_access(p, 8, "load_i64", module, span)?;
            let v = unsafe { std::ptr::read::<i64>(p as *const i64) };
            Ok(Value::Int(v))
        }
        "Ptr.StoreI64" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            let v = as_i64(&arg(args, 1, module, span)?, module, span)?;
            check_access(p, 8, "store_i64", module, span)?;
            unsafe { std::ptr::write::<i64>(p as *mut i64, v) };
            Ok(Value::Void)
        }
        "Ptr.LoadF64" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            check_access(p, 8, "load_f64", module, span)?;
            let v = unsafe { std::ptr::read::<f64>(p as *const f64) };
            Ok(Value::Float(v))
        }
        "Ptr.StoreF64" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            let v = as_f64(&arg(args, 1, module, span)?, module, span)?;
            check_access(p, 8, "store_f64", module, span)?;
            unsafe { std::ptr::write::<f64>(p as *mut f64, v) };
            Ok(Value::Void)
        }
        "Ptr.LoadPtr" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            check_access(p, 8, "load_ptr", module, span)?;
            let v = unsafe { std::ptr::read::<u64>(p as *const u64) };
            Ok(Value::ptr(v))
        }
        "Ptr.StorePtr" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            let v = as_ptr(&arg(args, 1, module, span)?, module, span)?;
            check_access(p, 8, "store_ptr", module, span)?;
            unsafe { std::ptr::write::<u64>(p as *mut u64, v) };
            Ok(Value::Void)
        }
        "Ptr.ReadCstr" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            if p == 0 {
                return Err(err(module, span, "ptr.read_cstr: null pointer"));
            }
            let bytes = read_terminated::<u8>(p as usize, 4096);
            Ok(Value::str(std::string::String::from_utf8_lossy(&bytes)))
        }
        "Ptr.ToCstr" => {
            let s = match &arg(args, 0, module, span)? {
                Value::Str(s) => s.as_bytes().to_vec(),
                other => return Err(err(module, span, format!("expected `string`, found `{}`", other.type_name()))),
            };
            let n = s.len() + 1;
            let layout = Layout::array::<u8>(n)
                .map_err(|e| err(module, span, format!("ptr.to_cstr: layout error: {}", e)))?;
            let ptr = unsafe { alloc(layout) };
            if ptr.is_null() {
                return Err(err(module, span, "ptr.to_cstr: out of memory"));
            }
            unsafe {
                std::ptr::copy_nonoverlapping(s.as_ptr(), ptr, s.len());
                *ptr.add(s.len()) = 0;
            }
            table().lock().unwrap().insert(ptr as usize, n);
            Ok(Value::ptr(ptr as u64))
        }
        "Ptr.ReadWide" => {
            let p = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            if p == 0 {
                return Err(err(module, span, "ptr.read_wide: null pointer"));
            }
            let mut chars = read_terminated::<u16>(p as usize, 256);
            chars.iter_mut().for_each(|unit| *unit = u16::from_le(*unit));
            Ok(Value::str(std::string::String::from_utf16_lossy(&chars)))
        }
        "Ptr.Resolve" => {
            let dll = match &arg(args, 0, module, span)? {
                Value::Str(s) => s.to_string(),
                other => return Err(err(module, span, format!("expected `string`, found `{}`", other.type_name()))),
            };
            let fn_name = match &arg(args, 1, module, span)? {
                Value::Str(s) => s.to_string(),
                other => return Err(err(module, span, format!("expected `string`, found `{}`", other.type_name()))),
            };
            let addr = ffi::resolve_export(&dll, &fn_name)?;
            Ok(Value::ptr(addr as u64))
        }
        "Lib.Open" => {
            let name = match &arg(args, 0, module, span)? {
                Value::Str(s) => s.to_string(),
                other => return Err(err(module, span, format!("expected `string`, found `{}`", other.type_name()))),
            };
            let handle = ffi_loader::open(&name)?;
            Ok(Value::ptr(handle as u64))
        }
        "Lib.Sym" => {
            let lib = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            if lib == 0 {
                return Err(err(module, span, "lib.sym: null library handle"));
            }
            let name = match &arg(args, 1, module, span)? {
                Value::Str(s) => s.to_string(),
                other => return Err(err(module, span, format!("expected `string`, found `{}`", other.type_name()))),
            };
            let lib_name = ffi_loader::name_of(lib as usize);
            let addr = ffi_loader::sym(lib as usize, &lib_name, &name)?;
            Ok(Value::ptr(addr as u64))
        }
        "Lib.Close" => {
            let lib = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            if lib == 0 {
                return Err(err(module, span, "lib.close: null library handle"));
            }
            ffi_loader::close(lib as usize);
            Ok(Value::Void)
        }
        "Ptr.CallI32" | "Ptr.CallI64" | "Ptr.CallF64" | "Ptr.CallVoid" | "Ptr.CallPtr" => {
            let fn_ptr = as_ptr(&arg(args, 0, module, span)?, module, span)?;
            let ret = match name {
                "Ptr.CallI32" => RawRet::I32,
                "Ptr.CallI64" => RawRet::I64,
                "Ptr.CallF64" => RawRet::F64,
                "Ptr.CallPtr" => RawRet::Ptr,
                _ => RawRet::Void,
            };
            ffi::call_raw(fn_ptr as usize, &args[1..], ret, module, span)
        }
        other => Err(err(module, span, format!("unknown builtin `{}`", other))),
    }
}
