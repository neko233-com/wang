//! Mapping between [`wang_core::value::Value`] and the boundary [`WangValue`].

use std::ffi::c_char;

use wang_core::value::Value;

use crate::abi::{WangStatus, WangValue, WangValueKind};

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
        Value::InlineSum(_) | Value::LocalRcOption(_) | Value::Fn(_) | Value::Int32x4(_) | Value::Float32x4(_) | Value::Record(_) => {
            out.kind = WangValueKind::Unsupported as i32;
        }
        Value::Bytes(_) | Value::MemView(_) | Value::Ptr(_) => {
            out.kind = WangValueKind::Unsupported as i32
        }
        Value::Rc(_)
        | Value::RcFromArc(_)
        | Value::WeakRc(_)
        | Value::Arc(_)
        | Value::WeakArc(_)
        | Value::Arena(_)
        | Value::ArenaRef(_)
        | Value::PayloadEnum(..) => out.kind = WangValueKind::Unsupported as i32,
    }
    out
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
            if value.s.is_null() {
                return Ok(Value::str(""));
            }
            let bytes =
                unsafe { std::slice::from_raw_parts(value.s as *const u8, value.s_len) };
            let text = std::str::from_utf8(bytes).map_err(|_| WangStatus::Invalid)?;
            Ok(Value::str(text))
        }
        _ => Err(WangStatus::UnsupportedValue),
    }
}
