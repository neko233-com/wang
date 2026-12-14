//! Checked destinations and value-update plans. A place describes how to
//! locate storage; it is intentionally not a captured address.
use crate::ast::{AssignOp, BinOp, Expr, ExprKind};
use crate::checker::Res;
use crate::Type;

use super::compound;

#[derive(Debug)]
pub struct Store {
    pub target: Expr,
    pub rhs: Expr,
    pub ty: Type,
    pub update: Update,
    destination: Destination,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Update {
    Set,
    Compound(BinOp),
}

#[derive(Debug)]
enum Destination {
    Local,
    Global { module: usize, name: String },
    Field,
    Index,
}

/// Borrowed location operands. Only fields and indexes evaluate expressions
/// to find the place, and index evaluates base before index each time.
#[derive(Clone, Copy, Debug)]
pub enum Place<'a> {
    Local(&'a str),
    Global { module: usize, name: &'a str },
    Field { base: &'a Expr, name: &'a str },
    Index { base: &'a Expr, index: &'a Expr },
}

/// Compute the value completely before (re-)locating the destination.
/// The old-value read, where present, precedes RHS evaluation.
#[derive(Clone, Copy, Debug)]
pub enum StoreValue<'a> {
    Set(&'a Expr),
    Compound {
        read: &'a Expr,
        operator: BinOp,
        rhs: &'a Expr,
    },
}

impl Store {
    pub(super) fn lower(
        target: &Expr,
        op: AssignOp,
        rhs: &Expr,
        ty: &Type,
        resolution: &Res,
    ) -> Option<Self> {
        let destination = match (&target.kind, resolution) {
            (ExprKind::Ident(_) | ExprKind::Field { .. }, Res::Global { module, name }) => {
                Destination::Global {
                    module: *module,
                    name: name.clone(),
                }
            }
            (ExprKind::Ident(_), Res::None) => Destination::Local,
            (ExprKind::Field { .. }, Res::None) => Destination::Field,
            (ExprKind::Index { .. }, Res::None) => Destination::Index,
            _ => return None,
        };
        Some(Self {
            target: target.clone(),
            rhs: rhs.clone(),
            ty: ty.clone(),
            update: compound(op).map_or(Update::Set, Update::Compound),
            destination,
        })
    }

    pub fn destination(&self) -> Place<'_> {
        match (&self.destination, &self.target.kind) {
            (Destination::Local, ExprKind::Ident(name)) => Place::Local(name),
            (Destination::Global { module, name }, _) => Place::Global {
                module: *module,
                name,
            },
            (Destination::Field, ExprKind::Field { base, name }) => Place::Field { base, name },
            (Destination::Index, ExprKind::Index { base, index }) => Place::Index { base, index },
            _ => unreachable!("Store::lower validates the place and operand shapes"),
        }
    }

    pub fn value_plan(&self) -> StoreValue<'_> {
        match self.update {
            Update::Set => StoreValue::Set(&self.rhs),
            Update::Compound(operator) => StoreValue::Compound {
                read: &self.target,
                operator,
                rhs: &self.rhs,
            },
        }
    }

    /// Execution-order expression operands, for analyses such as retention.
    pub fn operands(&self) -> impl Iterator<Item = &Expr> {
        let read = match self.value_plan() {
            StoreValue::Set(_) => None,
            StoreValue::Compound { read, .. } => Some(read),
        };
        let destination = match self.destination() {
            Place::Local(_) | Place::Global { .. } => [None, None],
            Place::Field { base, .. } => [Some(base), None],
            Place::Index { base, index } => [Some(base), Some(index)],
        };
        read.into_iter()
            .chain(std::iter::once(&self.rhs))
            .chain(destination.into_iter().flatten())
    }
}
