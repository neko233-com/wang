//! Checked transfers and projections for local records with a strong member.
//! An I64 register, a layout fingerprint or a matching field name cannot
//! authorize a reference operation. Every use has one lexical source site.
use super::{Call, CallTarget, CheckedMember, ConstructorPlan, Store, ValueFieldKind};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{settle_literal, CheckedProject, Res};
use crate::layout::arc_i64;
use crate::types::{IntTy, Type};
use std::collections::HashMap;

mod proof;
pub(crate) use proof::check_owned_records;

#[derive(Clone, Debug, Default)]
pub(crate) struct OwnedRecords {
    writes: HashMap<ExprId, Write>,
    reads: HashMap<ExprId, Read>,
}

impl OwnedRecords {
    pub(crate) fn has_transfer(&self, id: ExprId) -> bool {
        self.writes.contains_key(&id)
    }
}

#[derive(Clone, Copy, Debug)]
struct Write {
    destination: ExprId,
    target: Option<ExprId>,
    input: Input,
}

#[derive(Clone, Copy, Debug)]
enum Input {
    Copy(ExprId),
    New { tag: ExprId, owner: ExprId, retained: Option<ExprId> },
}

#[derive(Clone, Copy, Debug)]
struct Read {
    field: ExprId,
    declaration: ExprId,
    index: usize,
}

pub struct OwnedTransfer<'a> {
    /// Initializer ID of the destination binding, stable across reassignment.
    pub destination: ExprId,
    pub input: OwnedInput<'a>,
}

pub enum OwnedInput<'a> {
    Copy { source: ExprId },
    New {
        tag: &'a Expr,
        owner: &'a Expr,
        /// Some: retain this lexical Arc, None: consume a fresh Arc.New.
        retained: Option<ExprId>,
    },
}

#[derive(Clone, Copy)]
pub enum OwnedProjection {
    Tag(ExprId),
    BorrowArc(ExprId),
}

fn owned(p: &CheckedProject, ty: &Type) -> bool {
    matches!(ty, Type::Struct(key) if p.value_layout(key).is_some_and(|l| !l.is_pod()))
}

fn ty<'a>(p: &'a CheckedProject, e: &Expr) -> Option<&'a Type> {
    p.types.get(e.id as usize)
}

fn resolved<'a>(p: &'a CheckedProject, e: &'a Expr) -> Option<Call<'a>> {
    Call::lower(e, p.resolutions.get(e.id as usize)?)
}

fn fresh(p: &CheckedProject, e: &Expr) -> bool {
    ty(p, e).is_some_and(arc_i64)
        && resolved(p, e).is_some_and(|call| {
            matches!((call.target, call.arguments()), (CallTarget::Builtin("Arc.New"), [arg])
                if ty(p, arg).is_some_and(|t| settle_literal(t.clone()) == Type::Int(IntTy::I64)))
        })
}

fn local<'a>(p: &CheckedProject, e: &'a Expr) -> Option<&'a str> {
    match (&e.kind, p.resolutions.get(e.id as usize)) {
        (ExprKind::Ident(name), Some(Res::None)) => Some(name),
        _ => None,
    }
}

fn fields<'a>(p: &'a CheckedProject, e: &'a Expr) -> Option<(&'a Expr, &'a Expr)> {
    let plan = ConstructorPlan::lower(p, e).ok()?;
    if !matches!(ty(p, e), Some(Type::Struct(k)) if k == &plan.definition.key) {
        return None;
    }
    let mut fields = plan.initializers();
    let tag = fields.next()?.ok()?;
    let owner = fields.next()?.ok()?;
    (fields.next().is_none()
        && matches!(tag.register?.kind, ValueFieldKind::UInt32)
        && matches!(owner.register?.kind, ValueFieldKind::OwnedArcI64))
    .then_some((tag.expression, owner.expression))
}

/// Both backends consume the same ordered operands. A missing proof for a
/// non-POD value is an error, not a request to use ordinary record lowering.
pub fn owned_transfer<'a>(
    p: &'a CheckedProject,
    rhs: &'a Expr,
    store: Option<&Store>,
) -> Result<Option<OwnedTransfer<'a>>, &'static str> {
    if p.owned_records.writes.is_empty() {
        return Ok(None);
    }
    let Some(write) = p.owned_records.writes.get(&rhs.id) else {
        return if ty(p, rhs).is_some_and(|t| owned(p, t)) {
            Err("missing owning record transfer")
        } else {
            Ok(None)
        };
    };
    let bad = "mismatched owning record transfer";
    if write.target != store.map(|s| s.target.id)
        || !ty(p, rhs).is_some_and(|t| owned(p, t))
        || p.types.get(write.destination as usize) != ty(p, rhs)
        || store.is_some_and(|s| {
            s.rhs.id != rhs.id
                || Some(&s.ty) != ty(p, rhs)
                || !matches!(s.destination(), super::Place::Local(_))
                || s.update != super::Update::Set
        })
    {
        return Err(bad);
    }
    let input = match write.input {
        Input::Copy(source)
            if local(p, rhs).is_some() && p.types.get(source as usize) == ty(p, rhs) =>
        {
            OwnedInput::Copy { source }
        }
        Input::New { tag, owner, retained } => {
            let (a, b) = fields(p, rhs).ok_or(bad)?;
            let proved = match retained {
                Some(id) => local(p, b).is_some() && p.types.get(id as usize) == ty(p, b),
                None => fresh(p, b),
            };
            if a.id != tag || b.id != owner || !proved {
                return Err(bad);
            }
            OwnedInput::New { tag: a, owner: b, retained }
        }
        _ => return Err(bad),
    };
    Ok(Some(OwnedTransfer { destination: write.destination, input }))
}

pub fn owned_projection(
    p: &CheckedProject,
    field: ExprId,
    member: CheckedMember<'_, '_>,
) -> Result<Option<OwnedProjection>, &'static str> {
    if !member.definition.is_value
        || p.value_layout(&member.definition.key).is_some_and(|l| l.is_pod())
    {
        return Ok(None);
    }
    let bad = "mismatched owning record projection";
    let proof = p.owned_records.reads.get(&member.receiver.id).ok_or(bad)?;
    if field != proof.field || member.slot().ok_or(bad)?.index != proof.index
        || p.types.get(proof.declaration as usize) != ty(p, member.receiver)
    {
        return Err(bad);
    }
    match (proof.index, member.record_slot().ok_or(bad)?.kind) {
        (0, ValueFieldKind::UInt32) => Ok(Some(OwnedProjection::Tag(proof.declaration))),
        (1, ValueFieldKind::OwnedArcI64) => Ok(Some(OwnedProjection::BorrowArc(proof.declaration))),
        _ => Err(bad),
    }
}
