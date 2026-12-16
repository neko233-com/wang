//! One checked fallible read of the ordinary FIFO (not Channel or a task).
use crate::{ast::Expr, types::Type};

use super::{Call, CallTarget};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QueueReadOp {
    Pop,
    Peek,
}

impl QueueReadOp {
    pub fn from_method(name: &str) -> Option<Self> {
        match name {
            "Pop" | "Dequeue" => Some(Self::Pop),
            "Peek" => Some(Self::Peek),
            _ => None,
        }
    }

    pub const fn empty_message(self) -> &'static str {
        match self {
            Self::Pop => "pop from empty queue",
            Self::Peek => "peek on empty queue",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CheckedQueueRead<'a> {
    pub op: QueueReadOp,
    pub receiver: &'a Expr,
}

impl<'a> CheckedQueueRead<'a> {
    pub fn checked(
        call: Call<'a>, types: &[Type], result: Option<&Type>,
    ) -> Result<Option<Self>, &'static str> {
        let CallTarget::BuiltinMethod { name, receiver } = call.target else { return Ok(None); };
        let Some(Type::Queue(element)) = types.get(receiver.id as usize) else { return Ok(None); };
        let Some(op) = QueueReadOp::from_method(name) else { return Ok(None); };
        // The intrinsic slot type is T from the resolved Queue<T> receiver.
        // The surrounding checker may assign the expression a wider/erased
        // context (for example int32 -> int64); it cannot change that slot.
        let Some(context) = result else { return Err("missing checked Queue read result"); };
        if !call.arguments().is_empty() || element.is_error() || context.is_error()
            || (context == &Type::Void && element.as_ref() != &Type::Void)
        {
            return Err("invalid checked Queue read operands or result");
        }
        Ok(Some(Self { op, receiver }))
    }
}
