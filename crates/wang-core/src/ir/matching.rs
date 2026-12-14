//! Branch decisions shared by match execution and native reachability.
use crate::ast::{Expr, ExprKind, MatchArm, MatchPattern};

pub struct MatchPlan<'a> {
    pub subject: &'a Expr,
    arms: &'a [MatchArm],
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
    OptionNone,
    OptionSome(Option<&'a str>),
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
        Some(Self { subject, arms })
    }

    pub fn arms(&self) -> impl Iterator<Item = MatchArmPlan<'a>> {
        self.arms.iter().map(|arm| MatchArmPlan {
            pattern: PatternPlan::lower(&arm.pattern),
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
    fn lower(pattern: &'a MatchPattern) -> Self {
        match pattern {
            MatchPattern::Any => Self::Any,
            MatchPattern::OptionNone => Self::OptionNone,
            MatchPattern::OptionSome { binding } => Self::OptionSome(binding.as_ref().map(|(name, _)| name.as_str())),
            MatchPattern::Constant(value) => Self::Constant(value),
            MatchPattern::Sequence { items, rest } => Self::Sequence(SequencePlan {
                items,
                rest: *rest,
            }),
        }
    }

    pub fn visit_constants(self, visit: &mut impl FnMut(&Expr)) {
        match self {
            Self::Any | Self::OptionNone | Self::OptionSome(_) => {}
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
            let plan = PatternPlan::lower(part);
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
