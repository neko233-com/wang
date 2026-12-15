use super::error;
use crate::types::{FloatTy, IntTy, UIntTy};
use crate::{Diagnostic, Type, Value};

/// Ownership and width are explicit. No raw VM handles or implicit narrowing.
#[derive(Clone, Debug, PartialEq)]
pub enum Scalar {
    Bool(bool),
    I8(i8),
    I16(i16),
    I32(i32),
    I64(i64),
    U8(u8),
    U16(u16),
    U32(u32),
    U64(u64),
    F32(f32),
    F64(f64),
    Str(String),
}

pub(super) fn supported(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::Str)
}

impl Scalar {
    pub(super) fn input(self, ty: &Type) -> Result<Value, Vec<Diagnostic>> {
        Ok(match (ty, self) {
            (Type::Bool, Self::Bool(v)) => Value::Bool(v),
            (Type::Int(IntTy::I8), Self::I8(v)) => Value::Int(v.into()),
            (Type::Int(IntTy::I16), Self::I16(v)) => Value::Int(v.into()),
            (Type::Int(IntTy::I32), Self::I32(v)) => Value::Int(v.into()),
            (Type::Int(IntTy::I64), Self::I64(v)) => Value::Int(v),
            (Type::UInt(UIntTy::U8), Self::U8(v)) => Value::UInt(v.into()),
            (Type::UInt(UIntTy::U16), Self::U16(v)) => Value::UInt(v.into()),
            (Type::UInt(UIntTy::U32), Self::U32(v)) => Value::UInt(v.into()),
            (Type::UInt(UIntTy::U64), Self::U64(v)) => Value::UInt(v),
            (Type::Float(FloatTy::F32), Self::F32(v)) => Value::Float(v.into()),
            (Type::Float(FloatTy::F64), Self::F64(v)) => Value::Float(v),
            (Type::Str, Self::Str(v)) => Value::Str(v.into()),
            _ => return Err(error("E_SESSION_ARGUMENT", "service argument type mismatch")),
        })
    }

    pub(super) fn output(value: Value, ty: &Type) -> Result<Option<Self>, Vec<Diagnostic>> {
        let invalid = || error("E_SESSION_RESULT", "unexpected service result");
        Ok(Some(match (ty, value) {
            (Type::Void, Value::Void) => return Ok(None),
            (Type::Bool, Value::Bool(v)) => Self::Bool(v),
            (Type::Int(IntTy::I8), Value::Int(v)) => Self::I8(v.try_into().map_err(|_| invalid())?),
            (Type::Int(IntTy::I16), Value::Int(v)) => Self::I16(v.try_into().map_err(|_| invalid())?),
            (Type::Int(IntTy::I32), Value::Int(v)) => Self::I32(v.try_into().map_err(|_| invalid())?),
            (Type::Int(IntTy::I64), Value::Int(v)) => Self::I64(v),
            (Type::UInt(UIntTy::U8), Value::UInt(v)) => Self::U8(v.try_into().map_err(|_| invalid())?),
            (Type::UInt(UIntTy::U16), Value::UInt(v)) => Self::U16(v.try_into().map_err(|_| invalid())?),
            (Type::UInt(UIntTy::U32), Value::UInt(v)) => Self::U32(v.try_into().map_err(|_| invalid())?),
            (Type::UInt(UIntTy::U64), Value::UInt(v)) => Self::U64(v),
            (Type::Float(FloatTy::F32), Value::Float(v)) if !v.is_finite() || (v as f32).is_finite() => {
                Self::F32(v as f32)
            }
            (Type::Float(FloatTy::F64), Value::Float(v)) => Self::F64(v),
            (Type::Str, Value::Str(v)) => Self::Str(v.to_string()),
            _ => return Err(invalid()),
        }))
    }
}
