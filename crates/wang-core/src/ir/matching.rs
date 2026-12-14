//! Branch decisions shared by match execution and native reachability.
use crate::ast::{Expr, ExprKind, MatchArm, MatchPattern};
use crate::checker::Res;
use crate::types::{InlineVariant, Type};

use super::PayloadCase;

pub struct MatchPlan<'a> {
    pub subject: &'a Expr,
    arms: &'a [MatchArm],
    resolutions: Option<&'a [Res]>,
}

#[derive(Clone, Copy)]
pub struct MatchArmPlan<'a> {
    pub pattern: PatternPlan<'a>,
    pub guard: Option<&'a Expr>,
    pub result: &'a Expr,
}

#[derive(Clone, Copy)]
pub enum PatternPlan<'a> {
    Any,
    InlineSum(InlineVariant, Option<&'a str>),
    PayloadCase(&'a PayloadCase, Option<&'a str>),
    Constant(&'a Expr),
    Sequence(SequencePlan<'a>),
}

#[derive(Clone, Copy)]
pub struct SequencePlan<'a> {
    items: &'a [MatchPattern],
    rest: Option<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PatternLength {
    Exactly(usize),
    AtLeast(usize),
}

impl PatternLength {
    pub fn accepts(self, length: usize) -> bool {
        match self {
            Self::Exactly(count) => length == count,
            Self::AtLeast(count) => length >= count,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PatternIndex {
    FromStart(usize),
    /// One-based distance from the end, e.g. FromEnd(1) is the last item.
    FromEnd(usize),
}

impl PatternIndex {
    pub fn resolve(self, length: usize) -> Option<usize> {
        let index = match self {
            Self::FromStart(index) => index,
            Self::FromEnd(offset) => length.checked_sub(offset)?,
        };
        (index < length).then_some(index)
    }
}

impl<'a> MatchPlan<'a> {
    pub fn lower(expr: &'a Expr) -> Option<Self> {
        let ExprKind::Match { subject, arms } = &expr.kind else {
            return None;
        };
        Some(Self { subject, arms, resolutions: None })
    }

    pub fn checked(expr: &'a Expr, resolutions: &'a [Res]) -> Option<Self> {
        let mut plan = Self::lower(expr)?;
        plan.resolutions = Some(resolutions);
        Some(plan)
    }

    /// A borrowed ordered match with only exact non-owning scalar operands.
    /// The final unguarded wildcard supplies an unconditional result edge;
    /// other finite exhaustive shapes do not need a register coverage proof.
    pub(crate) fn exact_scalar(self, types: &[Type], result: &Type) -> Option<Self> {
        fn scalar(ty: &Type) -> bool {
            matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_))
        }
        let subject = types.get(self.subject.id as usize)?;
        if !scalar(subject) || !scalar(result) || self.arms.is_empty() {
            return None;
        }
        for (index, arm) in self.arms().enumerate() {
            match arm.pattern {
                PatternPlan::Any => {}
                PatternPlan::Constant(value) if types.get(value.id as usize) == Some(subject) => {}
                _ => return None,
            }
            if arm.is_fallback() != (index + 1 == self.arms.len())
                || arm.guard.is_some_and(|guard| types.get(guard.id as usize) != Some(&Type::Bool))
                || types.get(arm.result.id as usize) != Some(result)
            {
                return None;
            }
        }
        Some(self)
    }

    pub fn arms(&self) -> impl Iterator<Item = MatchArmPlan<'a>> {
        let resolutions = self.resolutions;
        self.arms.iter().map(move |arm| MatchArmPlan {
            pattern: PatternPlan::lower(&arm.pattern, resolutions),
            guard: arm.guard.as_ref(),
            result: &arm.result,
        })
    }
}

impl MatchArmPlan<'_> {
    pub fn is_fallback(self) -> bool {
        matches!(self.pattern, PatternPlan::Any) && self.guard.is_none()
    }
}

impl<'a> PatternPlan<'a> {
    fn lower(pattern: &'a MatchPattern, resolutions: Option<&'a [Res]>) -> Self {
        match pattern {
            MatchPattern::Any => Self::Any,
            MatchPattern::InlineSum { variant, binding } => Self::InlineSum(*variant, binding.as_ref().map(|(name, _)| name.as_str())),
            MatchPattern::Constant(value) => {
                match resolutions.and_then(|r| r.get(value.id as usize)) {
                    Some(Res::PayloadPattern { case, binding }) => {
                        Self::PayloadCase(case, binding.as_ref().map(|(name, _)| name.as_str()))
                    }
                    _ => Self::Constant(value),
                }
            }
            MatchPattern::Sequence { items, rest } => Self::Sequence(SequencePlan {
                items,
                rest: *rest,
            }),
        }
    }

    pub fn visit_constants(self, visit: &mut impl FnMut(&Expr)) {
        match self {
            Self::Any | Self::InlineSum(..) | Self::PayloadCase(..) => {}
            Self::Constant(value) => visit(value),
            Self::Sequence(sequence) => {
                for (_, pattern) in sequence.parts() {
                    pattern.visit_constants(visit);
                }
            }
        }
    }
}

impl<'a> SequencePlan<'a> {
    pub fn length(self) -> PatternLength {
        match self.rest {
            None => PatternLength::Exactly(self.items.len()),
            Some(_) => PatternLength::AtLeast(self.items.len()),
        }
    }

    /// Callers must first pass the length guard. Wildcards never read a slot.
    pub fn parts(self) -> impl Iterator<Item = (PatternIndex, PatternPlan<'a>)> {
        let count = self.items.len();
        let split = self.rest.unwrap_or(count);
        self.items.iter().enumerate().filter_map(move |(i, part)| {
            let plan = PatternPlan::lower(part, None);
            if matches!(plan, PatternPlan::Any) {
                return None;
            }
            let index = if i < split {
                PatternIndex::FromStart(i)
            } else {
                PatternIndex::FromEnd(count - i)
            };
            Some((index, plan))
        })
    }
}
