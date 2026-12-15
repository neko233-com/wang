//! Existing buffered Channel calls with distinct transfer and observation results.
use crate::{ast::Expr, types::{IntTy, Type}};

use super::{Call, CallTarget};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelTransferOp {
    TrySend,
    ReceiveOr,
    Close,
    Closed,
    Length,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelTransferResult {
    Flag,
    Element,
    Void,
    Length,
}

impl ChannelTransferOp {
    pub fn from_method(name: &str) -> Option<Self> {
        Some(match name {
            "TrySend" => Self::TrySend,
            "ReceiveOr" => Self::ReceiveOr,
            "Close" => Self::Close,
            "IsClosed" | "IsClosedForSend" | "IsClosedForReceive" => Self::Closed,
            "Len" | "Size" => Self::Length,
            _ => return None,
        })
    }

    pub fn has_element_operand(self) -> bool {
        matches!(self, Self::TrySend | Self::ReceiveOr)
    }

    pub fn arity(self) -> usize {
        if self.has_element_operand() { 1 } else { 0 }
    }

    pub fn result(self) -> ChannelTransferResult {
        match self {
            Self::TrySend | Self::Closed => ChannelTransferResult::Flag,
            Self::ReceiveOr => ChannelTransferResult::Element,
            Self::Close => ChannelTransferResult::Void,
            Self::Length => ChannelTransferResult::Length,
        }
    }

    pub(crate) fn signature(self, element: &Type) -> (Vec<Type>, Type) {
        let result = match self.result() {
            ChannelTransferResult::Flag => Type::Bool,
            ChannelTransferResult::Element => element.clone(),
            ChannelTransferResult::Void => Type::Void,
            ChannelTransferResult::Length => Type::Int(IntTy::I32),
        };
        let params = if self.has_element_operand() { vec![element.clone()] } else { Vec::new() };
        (params, result)
    }
}

/// The receiver is an existing queue identity. The plan adds no new storage,
/// retention or authority; a successful transfer still requires the queue lock.
#[derive(Clone, Copy, Debug)]
pub struct ChannelTransferCall<'a> {
    pub op: ChannelTransferOp,
    pub receiver: &'a Expr,
    pub args: &'a [Expr],
    native_word: bool,
}

impl<'a> ChannelTransferCall<'a> {
    pub fn checked(call: Call<'a>, types: &[Type]) -> Result<Option<Self>, &'static str> {
        let CallTarget::BuiltinMethod { name, receiver } = call.target else { return Ok(None); };
        let Some(Type::Channel(element)) = types.get(receiver.id as usize) else { return Ok(None); };
        let Some(op) = ChannelTransferOp::from_method(name) else { return Ok(None); };
        let args = call.arguments();
        if args.len() != op.arity() {
            return Err("invalid checked buffered Channel operands");
        }
        // Zero-operand methods never inspect or materialize an element.
        // The new transfer path otherwise borrows only the existing signed
        // word representation; other already-valid paths are not admitted by it.
        let native_word = !op.has_element_operand()
            || (element.as_ref() == &Type::Int(IntTy::I64)
                && args.iter().all(|arg| matches!(
                    types.get(arg.id as usize), Some(Type::Int(_) | Type::LitInt(_))
                )));
        Ok(Some(Self { op, receiver, args, native_word }))
    }

    pub fn is_native_word(self) -> bool { self.native_word }
}

#[cfg(test)]
mod tests {
    use super::{ChannelTransferOp as Op, ChannelTransferResult as ResultKind, IntTy, Type};

    #[test]
    fn buffered_channel_aliases_share_exact_operands_and_results() {
        for name in ["IsClosed", "IsClosedForSend", "IsClosedForReceive"] {
            assert_eq!(Op::from_method(name), Some(Op::Closed));
        }
        assert_eq!(Op::Closed.arity(), 0);
        assert_eq!(Op::Closed.result(), ResultKind::Flag);
        assert_eq!(Op::from_method("Size"), Some(Op::Length));
        assert_eq!(Op::Length.arity(), 0);
        let word = Type::Int(IntTy::I64);
        assert_eq!(Op::ReceiveOr.signature(&word), (vec![word.clone()], word.clone()));
        assert_eq!(Op::TrySend.signature(&word), (vec![word], Type::Bool));
        assert_eq!(Op::from_method("Receive"), None);
        assert_eq!(Op::from_method("TryReceive"), None);
    }
}
