//! Checked sequence construction, loads and equality. These plans are not
//! mutable addresses and do not grant write or ownership operations.
use std::fmt;

use crate::ast::{BinOp, Expr, ExprKind};
use crate::value::{values_equal, Value};
use crate::Type;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SequenceKind {
    Array,
    List,
    ReadOnlyList,
}

impl SequenceKind {
    pub fn of(ty: &Type) -> Option<(Self, &Type)> {
        match ty {
            Type::Array(element) => Some((Self::Array, element)),
            Type::List(element) => Some((Self::List, element)),
            Type::ReadOnlyList(element) => Some((Self::ReadOnlyList, element)),
            _ => None,
        }
    }

    /// Readonly views do not determine the kind of their backing storage.
    pub const fn concrete_name(self) -> Option<&'static str> {
        match self {
            Self::Array => Some("array"),
            Self::List => Some("list"),
            Self::ReadOnlyList => None,
        }
    }
}

/// Equality for two checked, identical concrete sequence types. An erased,
/// read-only or recursively structured value is not a scalar sequence plan.
#[derive(Clone, Copy, Debug)]
pub struct SequenceEqualityPlan<'t> {
    pub kind: SequenceKind,
    pub element: &'t Type,
    negate: bool,
}

impl<'t> SequenceEqualityPlan<'t> {
    pub fn lower(op: BinOp, lhs: &'t Type, rhs: &Type) -> Option<Self> {
        let negate = match op {
            BinOp::Eq => false,
            BinOp::Ne => true,
            _ => return None,
        };
        let (kind, element) = SequenceKind::of(lhs)?;
        if kind == SequenceKind::ReadOnlyList
            || lhs != rhs
            || !matches!(element, Type::Bool | Type::Int(_) | Type::UInt(_)
                | Type::Float(_) | Type::Str | Type::Enum(_))
        {
            return None;
        }
        Some(Self { kind, element, negate })
    }

    pub const fn result(self, equal: bool) -> bool {
        equal != self.negate
    }

    pub(crate) fn evaluate(self, lhs: &Value, rhs: &Value) -> bool {
        // Keep the VM's authoritative alias shortcut and element equality.
        self.result(values_equal(lhs, rhs))
    }
}

pub struct SequenceLiteralPlan<'a, 't> {
    pub items: &'a [Expr],
    pub kind: SequenceKind,
    /// Kept optional for existing erased expression types.
    pub element: Option<&'t Type>,
}

impl<'a, 't> SequenceLiteralPlan<'a, 't> {
    pub fn lower(expr: &'a Expr, ty: &'t Type) -> Option<Self> {
        let ExprKind::Array(items) = &expr.kind else {
            return None;
        };
        let (kind, element) = if let Some((kind, element)) = SequenceKind::of(ty) {
            (kind, Some(element))
        } else if matches!(ty, Type::Any | Type::TypeParam) {
            (SequenceKind::Array, None)
        } else {
            return None;
        };
        Some(Self { items, kind, element })
    }
}

#[derive(Clone, Copy, Debug)]
pub enum IndexStorage<'t> {
    Sequence { element: &'t Type },
    Bytes,
    View,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IndexKind {
    Sequence,
    Bytes,
    View,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct IndexOutOfBounds {
    pub(crate) kind: IndexKind,
    index: i64,
    length: usize,
}

impl fmt::Display for IndexOutOfBounds {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, length) = match self.kind {
            IndexKind::Sequence => ("array", "length"),
            IndexKind::Bytes => ("byte[]", "length"),
            IndexKind::View => ("memview", "view length"),
        };
        write!(f, "{kind} index {} out of bounds ({length} {})", self.index, self.length)
    }
}

impl IndexKind {
    /// Only a verified slot or byte offset can be used to access storage.
    pub(crate) fn checked_offset(self, index: i64, length: usize) -> Result<usize, IndexOutOfBounds> {
        usize::try_from(index)
            .ok()
            .filter(|offset| *offset < length)
            .ok_or(IndexOutOfBounds { kind: self, index, length })
    }

    /// Stable scoped-task diagnostic, independent of backend-specific getters.
    pub const fn task_bounds_message(self) -> &'static str {
        match self {
            Self::Sequence => "array index out of bounds",
            Self::Bytes => "byte[] index out of bounds",
            Self::View => "memview index out of bounds",
        }
    }
}

impl IndexStorage<'_> {
    pub fn of(ty: &Type) -> Option<IndexStorage<'_>> {
        if let Some((_, element)) = SequenceKind::of(ty) {
            return Some(IndexStorage::Sequence { element });
        }
        match ty {
            Type::Bytes => Some(IndexStorage::Bytes),
            Type::MemView => Some(IndexStorage::View),
            _ => None,
        }
    }

    pub fn kind(self) -> IndexKind {
        match self {
            Self::Sequence { .. } => IndexKind::Sequence,
            Self::Bytes => IndexKind::Bytes,
            Self::View => IndexKind::View,
        }
    }
}

/// Receiver is evaluated before index, which is evaluated once.
pub struct IndexPlan<'a, 't> {
    pub base: &'a Expr,
    pub index: &'a Expr,
    pub storage: IndexStorage<'t>,
}

impl<'a, 't> IndexPlan<'a, 't> {
    pub fn lower(expr: &'a Expr, types: &'t [Type]) -> Option<Self> {
        let ExprKind::Index { base, index } = &expr.kind else {
            return None;
        };
        let storage = IndexStorage::of(types.get(base.id as usize)?)?;
        Some(Self {
            base,
            index,
            storage,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::IndexKind;

    #[test]
    fn checked_offsets_do_not_wrap_to_another_slot() {
        let kind = IndexKind::Sequence;
        assert_eq!(kind.checked_offset(0, 2).unwrap(), 0);
        assert_eq!(kind.checked_offset(1, 2).unwrap(), 1);
        assert!(kind.checked_offset(-1, 2).is_err());
        assert!(kind.checked_offset(2, 2).is_err());
        assert!(kind.checked_offset(0, 0).is_err());
        assert!(kind.checked_offset(i64::MAX, 2).is_err());
        assert!(kind.checked_offset(1i64 << 32, 2).is_err());
    }
}
