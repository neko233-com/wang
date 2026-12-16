//! Mapping between [`wang_core::value::Value`] and the boundary [`WangValue`].

use std::ffi::c_char;

use wang_core::types::{FloatTy, Type};
use wang_core::value::Value;

use crate::abi::{sized_input_fits, WangStatus, WangValue, WangValueKind};

// VM resources may share Value::Obj storage with classes. Their reserved
// keys never identify ABI objects, including when a container or any erased
// the original static type. Inspect only the value crossing this boundary.
pub(crate) fn runtime_resource(value: &Value) -> bool {
    // A borrowed object whose identity is unavailable cannot be exported.
    value.is_managed_task() || matches!(value, Value::CancellationToken(_)) ||
        matches!(value, Value::Obj(obj) if obj.try_borrow().map_or(true, |o| o.is_runtime_resource()))
}

pub(crate) fn resource_type(ty: &Type) -> bool {
    matches!(ty, Type::Task | Type::Cancellation | Type::Channel(_))
}

pub(crate) fn resource_signature(f: &wang_core::checker::FnDef) -> bool {
    resource_type(&f.ret) || f.params.iter().any(|(_, ty)| resource_type(ty))
}

/// Convert one outbound value. The caller must leave `scratch` untouched
/// while its returned string is in use; use separate storage for each slot.
pub fn value_to_abi(value: &Value, scratch: &mut String) -> WangValue {
    let mut out = borrowed_value(value);
    if let Value::Str(s) = value {
        let start = scratch.len();
        scratch.push_str(s.as_ref());
        out.s = scratch[start..].as_ptr() as *const c_char;
    }
    out
}

/// A callback-only string view points into the immutable Wang value. The
/// original argument slice must outlive both the call and result conversion.
pub(crate) fn borrowed_value(value: &Value) -> WangValue {
    let mut out = WangValue::default();
    if runtime_resource(value) {
        out.kind = WangValueKind::Unsupported as i32;
        return out;
    }
    match value {
        Value::Void => out.kind = WangValueKind::Void as i32,
        Value::Bool(flag) => {
            out.kind = WangValueKind::Bool as i32;
            out.i = *flag as i64;
        }
        Value::Int(n) => {
            out.kind = WangValueKind::Int as i32;
            out.i = *n;
        }
        Value::UInt(n) => {
            out.kind = WangValueKind::UInt as i32;
            out.u = *n;
        }
        Value::Float(n) => {
            out.kind = WangValueKind::Float as i32;
            out.f = *n;
        }
        Value::Str(s) => {
            out.kind = WangValueKind::Str as i32;
            out.s = s.as_ptr() as *const c_char;
            out.s_len = s.len();
        }
        Value::Array(_) | Value::List(_) | Value::Map(_) | Value::Set(_) | Value::Queue(_) => {
            out.kind = WangValueKind::Array as i32;
        }
        Value::Obj(_) | Value::Json(_) => out.kind = WangValueKind::Obj as i32,
        Value::InlineSum(_) | Value::LocalRcOption(_) | Value::Fn(_) | Value::Int32x4(_) | Value::Float32x4(_) | Value::Record(_) | Value::OwnedRecord(_) => {
            out.kind = WangValueKind::Unsupported as i32;
        }
        Value::Bytes(_) | Value::MemView(_) | Value::Ptr(_) => {
            out.kind = WangValueKind::Unsupported as i32
        }
        // Core feature unification may add opaque Rust-only carriers.
        // Never reinterpret an unrecognized value as an ABI handle.
        _ => out.kind = WangValueKind::Unsupported as i32,
    }
    out
}

fn scalar_kind(ty: &Type) -> Option<WangValueKind> {
    match ty {
        Type::Bool => Some(WangValueKind::Bool),
        Type::Int(_) => Some(WangValueKind::Int),
        Type::UInt(_) => Some(WangValueKind::UInt),
        Type::Float(_) => Some(WangValueKind::Float),
        Type::Str => Some(WangValueKind::Str),
        _ => None,
    }
}

/// A successful C callback still has to satisfy this call's declaration.
/// Reject a wrong kind before interpreting any payload as a string pointer.
/// Borrowed UTF-8 (including an echoed argument) is copied by abi_to_value.
pub(crate) fn callback_result(ty: &Type, out: &WangValue) -> Result<Value, String> {
    let expected = match ty {
        Type::Void => Some(WangValueKind::Void),
        _ => scalar_kind(ty),
    };
    if let Some(kind) = expected {
        if out.kind != kind as i32 {
            return Err("incompatible scalar kind".into());
        }
        if matches!(ty, Type::Str) && out.s.is_null() && out.s_len != 0 {
            return Err("nonempty string requires data".into());
        }
    }
    let mut value = abi_to_value(out).map_err(|e| format!("status {}", e.as_i32()))?;
    check_width(ty, out, &mut value)?;
    Ok(value)
}

/// Enforce the destination width at a typed host call, after normal ABI
/// decoding and handle lookup. This is not an implicit Wang `as` conversion.
pub(crate) fn check_call_argument(
    ty: &Type,
    arg: &WangValue,
    value: &mut Value,
) -> Result<(), &'static str> {
    if arg.kind == WangValueKind::Str as i32 && arg.s.is_null() && arg.s_len != 0 {
        return Err("nonempty string requires data");
    }
    if scalar_kind(ty).is_some_and(|expected| arg.kind != expected as i32) {
        return Err("incompatible scalar kind");
    }
    check_width(ty, arg, value)
}

fn check_width(ty: &Type, arg: &WangValue, value: &mut Value) -> Result<(), &'static str> {
    match ty {
        Type::Int(width) if !(width.min()..=width.max()).contains(&arg.i) => {
            return Err("signed integer out of range");
        }
        Type::UInt(width) if arg.u > width.max() => {
            return Err("unsigned integer out of range");
        }
        Type::Float(FloatTy::F32) => {
            // The ABI carries f64. Round just as the VM does for float32,
            // preserving signed zero and explicit IEEE specials.
            let narrowed = arg.f as f32;
            if arg.f.is_finite() && !narrowed.is_finite() {
                return Err("finite float overflows float32");
            }
            *value = Value::Float(f64::from(narrowed));
        }
        _ => {}
    }
    Ok(())
}

/// Convert an ABI argument back into a Wang value. Container / fn-ref kinds
/// are rejected rather than silently flattened.
pub fn abi_to_value(value: &WangValue) -> Result<Value, WangStatus> {
    match value.kind {
        k if k == WangValueKind::Void as i32 => Ok(Value::Void),
        k if k == WangValueKind::Bool as i32 => Ok(Value::Bool(value.i != 0)),
        k if k == WangValueKind::Int as i32 => Ok(Value::Int(value.i)),
        k if k == WangValueKind::UInt as i32 => Ok(Value::UInt(value.u)),
        k if k == WangValueKind::Float as i32 => Ok(Value::Float(value.f)),
        k if k == WangValueKind::Str as i32 => {
            if value.s.is_null() || value.s_len == 0 {
                return Ok(Value::str(""));
            }
            if !sized_input_fits::<u8>(value.s as usize, value.s_len) {
                return Err(WangStatus::Invalid);
            }
            let bytes =
                unsafe { std::slice::from_raw_parts(value.s as *const u8, value.s_len) };
            let text = std::str::from_utf8(bytes).map_err(|_| WangStatus::Invalid)?;
            Ok(Value::str(text))
        }
        _ => Err(WangStatus::UnsupportedValue),
    }
}
