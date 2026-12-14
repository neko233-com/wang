//! Ordered operands and the failure successor of a resolved core assertion.
use crate::ast::Expr;

#[derive(Clone, Copy, Debug)]
pub struct Assertion<'a> {
    pub input: AssertionInput<'a>,
    pub failure: AssertionFailure,
}

#[derive(Clone, Copy, Debug)]
pub enum AssertionInput<'a> {
    Condition(&'a Expr),
    Equality(&'a Expr, &'a Expr),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AssertionFailure {
    FalseCondition,
    ValuesDiffer,
    ValuesEqual,
}

impl<'a> Assertion<'a> {
    pub(super) fn lower(name: &str, args: &'a [Expr]) -> Result<Option<Self>, &'static str> {
        let Some(failure) = AssertionFailure::from_builtin(name) else {
            return Ok(None);
        };
        let input = match (failure, args) {
            (AssertionFailure::FalseCondition, [condition]) => AssertionInput::Condition(condition),
            (AssertionFailure::ValuesDiffer | AssertionFailure::ValuesEqual, [left, right]) => {
                AssertionInput::Equality(left, right)
            }
            _ => return Err("invalid checked assertion arity"),
        };
        Ok(Some(Self { input, failure }))
    }

    pub fn operands(self) -> impl Iterator<Item = &'a Expr> {
        let (first, second) = match self.input {
            AssertionInput::Condition(condition) => (condition, None),
            AssertionInput::Equality(left, right) => (left, Some(right)),
        };
        std::iter::once(first).chain(second)
    }
}

impl AssertionFailure {
    pub(crate) fn from_builtin(name: &str) -> Option<Self> {
        Some(match name {
            "Assert" => Self::FalseCondition,
            "AssertEq" => Self::ValuesDiffer,
            "AssertNe" => Self::ValuesEqual,
            _ => return None,
        })
    }

    /// Required Boolean predicate: a true condition or the desired equality.
    pub const fn expected(self) -> bool {
        !matches!(self, Self::ValuesEqual)
    }

    pub const fn message(self) -> &'static str {
        match self {
            Self::FalseCondition => "assertion failed",
            Self::ValuesDiffer => "assertion failed: values are not equal",
            Self::ValuesEqual => "assertion failed: values are equal",
        }
    }

    pub(crate) const fn comparison_operator(self) -> Option<&'static str> {
        match self {
            Self::FalseCondition => None,
            Self::ValuesDiffer => Some("!="),
            Self::ValuesEqual => Some("=="),
        }
    }
}
