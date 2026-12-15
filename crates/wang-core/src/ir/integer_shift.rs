//! Fixed-width shifts authenticated by the same checked call on both backends.
use crate::ast::{Expr, ExprId, ExprKind};
use crate::value::Value;

use super::Integer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegerShiftOp {
    Left,
    ArithmeticRight,
    LogicalRight,
}

/// The source integer width and count remain fixed even when the call result
/// itself is contextually widened. Only the first argument is a runtime value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IntegerShift {
    operation: IntegerShiftOp,
    integer: Integer,
    count: u8,
    call: ExprId,
    value: ExprId,
    immediate: ExprId,
}

impl IntegerShift {
    pub const MODULE: &'static str = "Math";

    pub(crate) fn lower(
        call: ExprId,
        integer: Integer,
        left: bool,
        value: &Expr,
        immediate: &Expr,
    ) -> Option<Self> {
        let ExprKind::Int(count) = immediate.kind else { return None };
        let count = u8::try_from(count).ok()?;
        if u32::from(count) >= integer.bits() {
            return None;
        }
        let operation = match (left, integer) {
            (true, _) => IntegerShiftOp::Left,
            (false, Integer::Signed(_)) => IntegerShiftOp::ArithmeticRight,
            (false, Integer::Unsigned(_)) => IntegerShiftOp::LogicalRight,
        };
        Some(Self {
            operation,
            integer,
            count,
            call,
            value: value.id,
            immediate: immediate.id,
        })
    }

    pub(super) fn binds(self, source: &Expr, args: &[Expr]) -> bool {
        let [value, immediate] = args else { return false };
        source.id == self.call
            && value.id == self.value
            && immediate.id == self.immediate
            && matches!(immediate.kind, ExprKind::Int(count) if count == i64::from(self.count))
            && u32::from(self.count) < self.integer.bits()
    }

    pub const fn integer(self) -> Integer {
        self.integer
    }

    pub const fn count(self) -> u8 {
        self.count
    }

    pub const fn operation(self) -> IntegerShiftOp {
        self.operation
    }

    pub const fn name(self) -> &'static str {
        match self.operation {
            IntegerShiftOp::Left => "Math.ShiftLeft",
            IntegerShiftOp::ArithmeticRight | IntegerShiftOp::LogicalRight => "Math.ShiftRight",
        }
    }

    pub const fn opcode(self) -> &'static str {
        match self.operation {
            IntegerShiftOp::Left => "integer.shl",
            IntegerShiftOp::ArithmeticRight => "integer.sshr",
            IntegerShiftOp::LogicalRight => "integer.ushr",
        }
    }

    pub(crate) fn evaluate(self, value: Value) -> Option<Value> {
        let value = match (self.integer, value) {
            (Integer::Signed(_), Value::Int(bits)) => bits,
            (Integer::Unsigned(_), Value::UInt(bits)) => bits as i64,
            _ => return None,
        };
        if u32::from(self.count) >= self.integer.bits() {
            return None;
        }
        let value = self.integer.wrap(value);
        let bits = match self.operation {
            IntegerShiftOp::Left => ((value as u64) << self.count) as i64,
            IntegerShiftOp::ArithmeticRight => value >> self.count,
            IntegerShiftOp::LogicalRight => ((value as u64) >> self.count) as i64,
        };
        Some(match self.integer {
            Integer::Signed(ty) => Value::Int(ty.wrap(bits)),
            Integer::Unsigned(ty) => Value::UInt(ty.wrap(bits as u64)),
        })
    }
}
