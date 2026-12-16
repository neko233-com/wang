//! Possible subjects for the cold initializer dependency scan. This is
//! separate from type checking and exhaustiveness: all arms were checked.

use super::{CheckedProject, Res};
use crate::{ast::{BinOp, Expr, ExprKind, MatchPattern, UnOp}, checker::settle_literal,
    ir::{Inputs, Integer}, types::Type};
use std::cmp::Ordering;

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
            let truth = checked_bool(project, subject);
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

/// Cold path fact only. Callers must still scan the evaluated expression
/// for required-global reads and other effects. An unknown prefix is never
/// skipped even when a later value would determine the final Boolean.
pub(super) fn checked_bool(project: &CheckedProject, expr: &Expr) -> Option<bool> {
    fn prove(project: &CheckedProject, expr: &Expr, remaining: &mut usize) -> Option<bool> {
        *remaining = remaining.checked_sub(1)?;
        if project.types.get(expr.id as usize) != Some(&Type::Bool) {
            return None;
        }
        let resolution = project.resolutions.get(expr.id as usize)?;
        if let (ExprKind::Bool(value), Res::None) = (&expr.kind, resolution) {
            return Some(*value);
        }
        let Res::Compute { op } = resolution else { return None };
        match op.bind(expr).ok()? {
            Inputs::Unary(UnOp::Not, inner) => Some(!prove(project, inner, remaining)?),
            Inputs::StopOn(stop, left, right) => {
                let first = prove(project, left, remaining)?;
                if first == stop { Some(stop) } else { prove(project, right, remaining) }
            }
            Inputs::IntegerToBoolean(width, operand) => {
                let original = integer_subject(project, operand)?;
                (original.width == width).then_some(original.bits != 0)
            }
            Inputs::Binary(bin @ (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge),
                left, right) => {
                if matches!(bin, BinOp::Eq | BinOp::Ne)
                    && project.types.get(left.id as usize) == Some(&Type::Bool)
                    && project.types.get(right.id as usize) == Some(&Type::Bool)
                {
                    let equal = prove(project, left, remaining)? == prove(project, right, remaining)?;
                    return Some(if bin == BinOp::Eq { equal } else { !equal });
                }
                let left = integer_subject(project, left)?;
                let right = integer_subject(project, right)?;
                if left.width != right.width { return None; }
                let order = match left.width {
                    Integer::Signed(_) => left.bits.cmp(&right.bits),
                    Integer::Unsigned(_) => (left.bits as u64).cmp(&(right.bits as u64)),
                };
                Some(match bin {
                    BinOp::Eq => order == Ordering::Equal,
                    BinOp::Ne => order != Ordering::Equal,
                    BinOp::Lt => order == Ordering::Less,
                    BinOp::Le => order != Ordering::Greater,
                    BinOp::Gt => order == Ordering::Greater,
                    BinOp::Ge => order != Ordering::Less,
                    _ => return None,
                })
            }
            _ => None,
        }
    }

    // Fixed-depth literal operands add only a constant amount per node.
    let mut remaining = 64;
    prove(project, expr, &mut remaining)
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
