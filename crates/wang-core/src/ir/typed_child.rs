//! One checked, scope-local typed child. None of these keys are a persisted
//! identity; the project is checked afresh when loading a source archive.
use super::{Body, PayloadCase, PayloadLane, Statement};
use crate::ast::{Expr, ExprId, ExprKind};

/// Temporary, per-compiler semantic boundary. Invalid values must not select
/// the legacy dialect silently. Remove when all ordinary call sites migrate.
pub const TYPED_ASYNC_ENABLED: bool = match option_env!("WANG_P01_TYPED_ASYNC") {
    None => false,
    Some(flag) => match flag.as_bytes() {
        b"1" => true,
        _ => panic!("WANG_P01_TYPED_ASYNC must be unset or exactly 1"),
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncOutput {
    Unit,
    Int32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncStart {
    pub target: String,
    pub result: AsyncOutput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChildStart {
    pub producer: ExprId,
    pub target: String,
    pub binding: String,
    pub await_id: ExprId,
    pub(crate) operand: ExprId,
}

impl ChildStart {
    /// Borrow the original source operand. The resume step starts at the
    /// following instruction and must never execute this launch twice.
    pub fn argument<'a>(&self, body: &'a Body) -> Option<&'a Expr> {
        let Statement::Bind { name, init } = &body.instructions.first()?.op else {
            return None;
        };
        let ExprKind::Call { args, .. } = &init.kind else {
            return None;
        };
        let [operand] = args.as_slice() else {
            return None;
        };
        (name == &self.binding && init.id == self.producer && operand.id == self.operand)
            .then_some(operand)
    }
}

/// A private nominal family, not a user-declared enum with similar names.
/// There is deliberately no pending or protocol-error payload.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskOutcomeCase {
    Ready,
    Cancelled,
    Failed,
}

impl TaskOutcomeCase {
    pub(crate) const KEY: &'static str = "@TaskOutcome<int32>";
    pub(crate) const ALL: [Self; 3] = [Self::Ready, Self::Cancelled, Self::Failed];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Ready => "Ready",
            Self::Cancelled => "Cancelled",
            Self::Failed => "Failed",
        }
    }

    pub fn descriptor(self, module: usize) -> PayloadCase {
        let (ordinal, lane) = match self {
            Self::Ready => (0, PayloadLane::Int32),
            Self::Cancelled => (1, PayloadLane::Unit),
            Self::Failed => (2, PayloadLane::Unit),
        };
        PayloadCase::new(module, Self::KEY, ordinal, lane).expect("closed three-case task outcome")
    }
}
