//! Existing buffered Channel calls with distinct transfer and observation results.
use crate::{ast::Expr, types::{InlineSum, IntTy, SumPayload, SumWidth, Type, UIntTy}};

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
    OptionalWord,
    Void,
    Length,
}

/// Two full-width interpretations of the same private native queue word.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelTransferWord {
    Signed64,
    Unsigned64,
}

impl ChannelTransferWord {
    fn for_element(element: &Type) -> Option<Self> {
        match element {
            Type::Int(IntTy::I64) => Some(Self::Signed64),
            Type::UInt(UIntTy::U64) => Some(Self::Unsigned64),
            _ => None,
        }
    }

    pub const fn option_layout(self) -> InlineSum {
        InlineSum::Option(match self {
            Self::Signed64 => SumPayload::Signed(SumWidth::W64),
            Self::Unsigned64 => SumPayload::Unsigned(SumWidth::W64),
        })
    }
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

    pub(crate) fn supports_element(self, element: &Type) -> bool {
        self != Self::TryReceiveOption || ChannelTransferWord::for_element(element).is_some()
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
            Self::TryReceiveOption => ChannelTransferResult::OptionalWord,
            Self::Close => ChannelTransferResult::Void,
            Self::Length => ChannelTransferResult::Length,
        }
    }

    pub(crate) fn signature(self, element: &Type) -> (Vec<Type>, Type) {
        let result = match self.result() {
            ChannelTransferResult::Flag => Type::Bool,
            ChannelTransferResult::Element => element.clone(),
            ChannelTransferResult::OptionalWord => ChannelTransferWord::for_element(element)
                .map(|word| word.option_layout().ty()).unwrap_or(Type::Error),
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
    word: Option<ChannelTransferWord>,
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
        let word = ChannelTransferWord::for_element(element);
        if op == ChannelTransferOp::TryReceiveOption {
            let layout = word.ok_or("invalid checked Channel.TryReceiveOption receiver or result")?
                .option_layout();
            if result != Some(&layout.ty()) {
                return Err("invalid checked Channel.TryReceiveOption receiver or result");
            }
        }
        if word == Some(ChannelTransferWord::Unsigned64) && op.has_element_operand() {
            // Check the contextual operand and precise result, not a runtime
            // I64 register (which also admits signed words and queue handles).
            let expected_result = match op {
                ChannelTransferOp::TrySend => Type::Bool,
                ChannelTransferOp::ReceiveOr => element.as_ref().clone(),
                _ => return Err("invalid checked unsigned Channel method"),
            };
            if types.get(args[0].id as usize) != Some(element.as_ref())
                || result != Some(&expected_result)
            {
                return Err("invalid checked Channel<uint64> operand or result");
            }
        }
        // Existing signed carriers and all other legacy paths keep their
        // previous admission. Unsigned operands were verified above.
        let native_word = !op.has_element_operand()
            || match word {
                Some(ChannelTransferWord::Signed64) => args.iter().all(|arg| matches!(
                    types.get(arg.id as usize), Some(Type::Int(_) | Type::LitInt(_))
                )),
                Some(ChannelTransferWord::Unsigned64) => true,
                None => false,
            };
        Ok(Some(Self { op, receiver, args, word, native_word }))
    }

    pub fn word(self) -> Option<ChannelTransferWord> { self.word }

    pub fn is_native_word(self) -> bool { self.native_word }
}

#[cfg(test)]
mod tests {
    use super::{ChannelTransferOp as Op, ChannelTransferResult as ResultKind, ChannelTransferWord as Word, IntTy, Type, UIntTy};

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
        let layout = Word::Signed64.option_layout();
        let word = Type::Int(IntTy::I64);
        assert_eq!(op, Op::TryReceiveOption);
        assert_eq!(op.arity(), 0);
        assert_eq!(op.result(), ResultKind::OptionalWord);
        assert!(op.supports_element(&word));
        assert!(!op.supports_element(&Type::Int(IntTy::I32)));
        assert!(!op.supports_element(&Type::Any));
        assert_eq!(op.signature(&word), (Vec::new(), layout.ty()));
        assert_eq!(layout.carrier(), SumCarrier::SplitU64);
        assert_eq!(Op::from_method("TryRecv"), None);
    }

    #[test]
    fn channel_option_keeps_unsigned_full_width_and_exact_type() {
        use crate::types::{InlineVariant, SumCarrier, SumPayload, SumWidth};
        let word = Type::UInt(UIntTy::U64);
        let layout = Word::for_element(&word).unwrap().option_layout();
        assert_ne!(layout, Word::Signed64.option_layout());
        assert_eq!(Word::for_element(&word), Some(Word::Unsigned64));
        assert_eq!(layout.carrier(), SumCarrier::SplitU64);
        assert_eq!(layout.payload(InlineVariant::Some), Some(SumPayload::Unsigned(SumWidth::W64)));
        assert_eq!(Op::TryReceiveOption.signature(&word), (Vec::new(), layout.ty()));
        assert_eq!(Op::TrySend.signature(&word), (vec![word.clone()], Type::Bool));
        assert_eq!(Op::ReceiveOr.signature(&word), (vec![word.clone()], word));
        for unsupported in [Type::Bool, Type::Any, Type::UInt(UIntTy::U32)] {
            assert!(!Op::TryReceiveOption.supports_element(&unsupported));
        }
    }
}
