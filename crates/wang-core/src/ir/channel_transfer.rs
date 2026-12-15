//! Existing buffered Channel calls with distinct transfer and observation results.
use crate::{ast::Expr, types::{InlineSum, IntTy, SumPayload, SumWidth, Type}};

use super::{Call, CallTarget};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelTransferOp {
    TrySend,
    ReceiveOr,
    TryReceiveOption,
    Close,
    Closed,
    Length,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelTransferResult {
    Flag,
    Element,
    OptionalI64,
    Void,
    Length,
}

impl ChannelTransferOp {
    pub fn from_method(name: &str) -> Option<Self> {
        Some(match name {
            "TrySend" => Self::TrySend,
            "ReceiveOr" => Self::ReceiveOr,
            "TryReceiveOption" => Self::TryReceiveOption,
            "Close" => Self::Close,
            "IsClosed" | "IsClosedForSend" | "IsClosedForReceive" => Self::Closed,
            "Len" | "Size" => Self::Length,
            _ => return None,
        })
    }

    pub const fn receive_option_layout() -> InlineSum {
        InlineSum::Option(SumPayload::Signed(SumWidth::W64))
    }

    pub(crate) fn supports_element(self, element: &Type) -> bool {
        self != Self::TryReceiveOption || *element == Type::Int(IntTy::I64)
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
            Self::TryReceiveOption => ChannelTransferResult::OptionalI64,
            Self::Close => ChannelTransferResult::Void,
            Self::Length => ChannelTransferResult::Length,
        }
    }

    pub(crate) fn signature(self, element: &Type) -> (Vec<Type>, Type) {
        let result = match self.result() {
            ChannelTransferResult::Flag => Type::Bool,
            ChannelTransferResult::Element => element.clone(),
            ChannelTransferResult::OptionalI64 => Self::receive_option_layout().ty(),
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
    pub fn checked(
        call: Call<'a>, types: &[Type], result: Option<&Type>,
    ) -> Result<Option<Self>, &'static str> {
        let CallTarget::BuiltinMethod { name, receiver } = call.target else { return Ok(None); };
        let Some(Type::Channel(element)) = types.get(receiver.id as usize) else { return Ok(None); };
        let Some(op) = ChannelTransferOp::from_method(name) else { return Ok(None); };
        let args = call.arguments();
        if args.len() != op.arity() {
            return Err("invalid checked buffered Channel operands");
        }
        if op == ChannelTransferOp::TryReceiveOption
            && (!op.supports_element(element)
                || result != Some(&ChannelTransferOp::receive_option_layout().ty()))
        {
            return Err("invalid checked Channel.TryReceiveOption receiver or result");
        }
        // Other zero-operand methods do not inspect or materialize an element.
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

    #[test]
    fn channel_option_requires_exact_i64_and_an_independent_tag() {
        use crate::types::SumCarrier;

        let op = Op::from_method("TryReceiveOption").unwrap();
        let layout = Op::receive_option_layout();
        let word = Type::Int(IntTy::I64);
        assert_eq!(op, Op::TryReceiveOption);
        assert_eq!(op.arity(), 0);
        assert_eq!(op.result(), ResultKind::OptionalI64);
        assert!(op.supports_element(&word));
        assert!(!op.supports_element(&Type::Int(IntTy::I32)));
        assert!(!op.supports_element(&Type::Any));
        assert_eq!(op.signature(&word), (Vec::new(), layout.ty()));
        assert_eq!(layout.carrier(), SumCarrier::SplitU64);
        assert_eq!(Op::from_method("TryRecv"), None);
    }
}
