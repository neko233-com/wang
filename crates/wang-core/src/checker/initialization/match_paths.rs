//! Possible subjects for the cold initializer dependency scan. This is
//! separate from type checking and exhaustiveness: all arms were checked.

use super::{known_bool, CheckedProject, Res};
use crate::{ast::{Expr, ExprKind, MatchPattern, UnOp}, checker::settle_literal,
    ir::{Inputs, Integer}, types::Type};

#[derive(Clone, Copy, PartialEq, Eq)]
struct ExactInteger {
    width: Integer,
    bits: i64,
}

enum Possibilities {
    Unproved,
    Bool([bool; 2]),
    Integer(ExactInteger, [bool; 1]),
}

pub(super) struct MatchPaths(Possibilities);

pub(super) enum ArmPath<'a> {
    Skipped,
    Unproved,
    Possible(&'a mut [bool]),
}

fn possible(values: &mut [bool]) -> ArmPath<'_> {
    if values.contains(&true) { ArmPath::Possible(values) } else { ArmPath::Skipped }
}

impl MatchPaths {
    pub(super) fn new(project: &CheckedProject, subject: &Expr) -> Self {
        if project.types.get(subject.id as usize) == Some(&Type::Bool) {
            let truth = known_bool(subject);
            Self(Possibilities::Bool([truth != Some(true), truth != Some(false)]))
        } else if let Some(subject) = integer_subject(project, subject) {
            Self(Possibilities::Integer(subject, [true]))
        } else {
            Self(Possibilities::Unproved)
        }
    }

    pub(super) fn exhausted(&self) -> bool {
        matches!(&self.0, Possibilities::Bool([false, false]) | Possibilities::Integer(_, [false]))
    }

    pub(super) fn arm<'a>(&'a mut self, project: &CheckedProject, pattern: &MatchPattern) -> ArmPath<'a> {
        match (&mut self.0, pattern) {
            (Possibilities::Bool(values), MatchPattern::Any) => possible(values),
            (Possibilities::Bool(values),
                MatchPattern::Constant(Expr { kind: ExprKind::Bool(value), .. })) =>
                possible(std::slice::from_mut(&mut values[usize::from(*value)])),
            (Possibilities::Integer(_, values), MatchPattern::Any) => possible(values),
            (Possibilities::Integer(subject, values), MatchPattern::Constant(expr)) => {
                let Some(candidate) = integer_literal(project, expr) else { return ArmPath::Unproved };
                if candidate.width != subject.width {
                    return ArmPath::Unproved;
                }
                if candidate.bits == subject.bits { possible(values) } else { ArmPath::Skipped }
            }
            _ => ArmPath::Unproved,
        }
    }
}

fn integer_type(ty: &Type) -> Option<Integer> {
    Integer::of(ty).or_else(|| match ty {
        Type::LitInt(value) => Integer::of(&settle_literal(Type::LitInt(*value))),
        _ => None,
    })
}

/// Only the checker-numeric literal types, or exact same bits after explicit
/// settlement, are observed. Never infer an integer from spelling on its own.
fn integer_leaf(project: &CheckedProject, expr: &Expr) -> Option<ExactInteger> {
    let ty = project.types.get(expr.id as usize)?;
    let width = integer_type(ty)?;
    let declared = project.resolutions.get(expr.id as usize)?;
    let bits = match (&expr.kind, declared) {
        (ExprKind::Int(raw), Res::None) => {
            if matches!(ty, Type::LitInt(value) if value != raw)
                || (matches!(width, Integer::Unsigned(_)) && *raw < 0)
                || width.wrap(*raw) != *raw
            {
                return None;
            }
            *raw
        }
        (ExprKind::WideInt(raw), Res::Compute { op })
            if matches!(width, Integer::Unsigned(crate::types::UIntTy::U64)) && op.integer == Some(width) =>
        {
            let Inputs::Constant(bits) = op.bind(expr).ok()? else { return None };
            if bits != *raw as i64 { return None; }
            width.wrap(bits)
        }
        _ => return None,
    };
    Some(ExactInteger { width, bits })
}

fn integer_literal(project: &CheckedProject, expr: &Expr) -> Option<ExactInteger> {
    if let Some(literal) = integer_leaf(project, expr) {
        return Some(literal);
    }
    let ty = project.types.get(expr.id as usize)?;
    let width = integer_type(ty)?;
    let Res::Compute { op } = project.resolutions.get(expr.id as usize)? else { return None };
    let Inputs::Unary(UnOp::Neg, inner) = op.bind(expr).ok()? else { return None };
    let source = integer_leaf(project, inner)?;
    if !matches!((width, source.width), (Integer::Signed(_), Integer::Signed(_))) {
        return None;
    }
    let bits = width.wrap(source.bits.wrapping_neg());
    match ty {
        Type::LitInt(value) if op.integer.is_none() && *value == bits => {}
        Type::Int(_) if op.integer == Some(width) => {}
        _ => return None,
    }
    Some(ExactInteger { width, bits })
}

fn integer_subject(project: &CheckedProject, expr: &Expr) -> Option<ExactInteger> {
    if let Some(literal) = integer_literal(project, expr) {
        return Some(literal);
    }
    // One ordinary checked integer cast, with no Any/float/Boolean operand.
    // Signed and unsigned VM to-integer casts use these same raw bits and wrap.
    let width = Integer::of(project.types.get(expr.id as usize)?)?;
    let Res::Compute { op } = project.resolutions.get(expr.id as usize)? else { return None };
    if op.integer != Some(width) {
        return None;
    }
    let Inputs::Cast(inner) = op.bind(expr).ok()? else { return None };
    let source = integer_literal(project, inner)?;
    Some(ExactInteger { width, bits: width.wrap(source.bits) })
}
