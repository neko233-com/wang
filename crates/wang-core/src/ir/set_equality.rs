//! Checked same-shape set equality, independent of storage identity.
use crate::ast::BinOp;
use crate::value::{values_equal, Value};
use crate::Type;

pub const SET_EQUALITY_ERROR: &str =
    "E_NATIVE_SET_EQUALITY: native set equality requires identical Bool, integer or string keys";

/// A Set and its readonly view share the same set representation. This
/// certificate covers only exact identical checked receiver/key types.
#[derive(Clone, Copy, Debug)]
pub struct SetEqualityPlan<'t> {
    key: &'t Type,
    negate: bool,
}

impl<'t> SetEqualityPlan<'t> {
    /// Return None only for operations not involving sets. Unproved set
    /// shapes must not fall through to native handle equality.
    pub fn lower(op: BinOp, lhs: &'t Type, rhs: &Type) -> Result<Option<Self>, &'static str> {
        let negate = match op {
            BinOp::Eq => false,
            BinOp::Ne => true,
            _ => return Ok(None),
        };
        let key = match lhs {
            Type::Set(key) | Type::ReadOnlySet(key) => key.as_ref(),
            _ if matches!(rhs, Type::Set(_) | Type::ReadOnlySet(_)) => return Err(SET_EQUALITY_ERROR),
            _ => return Ok(None),
        };
        if lhs != rhs || !matches!(key, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Str) {
            return Err(SET_EQUALITY_ERROR);
        }
        Ok(Some(Self { key, negate }))
    }

    pub fn key(self) -> &'t Type { self.key }

    pub const fn result(self, all_members_match: bool) -> bool {
        all_members_match != self.negate
    }

    pub(crate) fn evaluate(self, lhs: &Value, rhs: &Value) -> bool {
        // Same alias shortcut and order-independent membership as VM sets.
        self.result(values_equal(lhs, rhs))
    }
}
