//! One shared projection for the synchronous, non-consuming channel pair.

use crate::{
    ast::{Expr, ExprKind},
    Type,
};

pub struct ChannelSelectPair<'a> {
    pub left: &'a Expr,
    pub right: &'a Expr,
}

impl<'a> ChannelSelectPair<'a> {
    pub const UNSUPPORTED_SCOPE: i64 = -1;

    pub fn operands(args: &'a [Expr]) -> Result<Self, &'static str> {
        let [argument] = args else {
            return Err("Channel.Select expects a literal pair [left, right]");
        };
        let ExprKind::Array(arms) = &argument.kind else {
            return Err("Channel.Select expects a literal pair [left, right]");
        };
        let [left, right] = arms.as_slice() else {
            return Err("Channel.Select expects exactly two channel operands");
        };
        Ok(Self { left, right })
    }

    pub fn bind(args: &'a [Expr], types: &[Type]) -> Result<Self, &'static str> {
        let Self { left, right } = Self::operands(args)?;
        let (Some(Type::Channel(a)), Some(Type::Channel(b))) =
            (types.get(left.id as usize), types.get(right.id as usize))
        else {
            return Err("Channel.Select requires two concrete channel operands");
        };
        if a != b || !matches!(a.as_ref(), Type::Int(_) | Type::UInt(_)) {
            return Err(
                "Channel.Select requires both channels to have the same integer payload type",
            );
        }
        Ok(Self { left, right })
    }
}
