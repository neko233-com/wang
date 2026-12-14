//! Checked sequence construction and load operands. These plans are not
//! mutable addresses and do not grant write or ownership operations.
use crate::ast::{Expr, ExprKind};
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
