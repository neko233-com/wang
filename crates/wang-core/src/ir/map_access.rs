//! An already resolved Map read/removal. The missing and present outcomes
//! cannot be inferred from a stored value; zero and false are real entries.
use crate::{ast::Expr, types::Type};

use super::{Call, CallTarget};

pub const MAP_KEY_PREFIX: &str = "key `";
pub const MAP_KEY_SUFFIX: &str = "` not found";
pub const NATIVE_MAP_ACCESS_ERROR: &str =
    "E_NATIVE_MAP_ACCESS: checked native Map.Get/Remove currently requires a bool, integer, string, bytes or memview key";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MapAccessOp {
    Get,
    Remove,
}

impl MapAccessOp {
    pub fn from_method(name: &str) -> Option<Self> {
        match name {
            "Get" => Some(Self::Get),
            "Remove" => Some(Self::Remove),
            _ => None,
        }
    }

    pub fn missing_message(self, display: &str) -> String {
        format!("{MAP_KEY_PREFIX}{display}{MAP_KEY_SUFFIX}")
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CheckedMapAccess<'a> {
    pub op: MapAccessOp,
    pub receiver: &'a Expr,
    pub key: &'a Expr,
    native_key: bool,
}

impl<'a> CheckedMapAccess<'a> {
    pub fn checked(
        call: Call<'a>, types: &[Type], result: Option<&Type>,
    ) -> Result<Option<Self>, &'static str> {
        let CallTarget::BuiltinMethod { name, receiver } = call.target else { return Ok(None); };
        let (key_ty, value_ty, readonly) = match types.get(receiver.id as usize) {
            Some(Type::Map(k, v)) => (k.as_ref(), v.as_ref(), false),
            Some(Type::ReadOnlyMap(k, v)) => (k.as_ref(), v.as_ref(), true),
            _ => return Ok(None),
        };
        let Some(op) = MapAccessOp::from_method(name) else { return Ok(None); };
        let [key] = call.arguments() else { return Err("invalid checked Map access arity"); };
        // The result context may widen or erase the expression, but Map.Get
        // and Remove return the intrinsic V of the resolved receiver.
        let Some(context) = result else { return Err("missing checked Map access result"); };
        if key_ty.is_error() || value_ty.is_error() || context.is_error()
            || (context == &Type::Void && value_ty != &Type::Void)
            || (readonly && op == MapAccessOp::Remove)
            || types.get(key.id as usize) != Some(key_ty)
        {
            return Err("invalid checked Map access operands or result");
        }
        let native_key = matches!(
            key_ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Str | Type::Bytes | Type::MemView
        );
        Ok(Some(Self { op, receiver, key, native_key }))
    }

    pub const fn native_key_is_proven(self) -> bool { self.native_key }
}
