//! Resolved call instructions. Qualifiers are not runtime operands; an
//! actual method or extension receiver is always the first operand.
use crate::ast::{Expr, ExprKind};
use crate::checker::Res;

use super::SimdOp;

#[derive(Clone, Copy, Debug)]
pub enum CallTarget<'a> {
    Function {
        module: usize,
        name: &'a str,
        is_extern: bool,
    },
    Extension {
        module: usize,
        name: &'a str,
        receiver: &'a Expr,
    },
    Builtin(&'a str),
    Simd(SimdOp),
    BuiltinMethod {
        name: &'a str,
        receiver: &'a Expr,
    },
    UserMethod {
        key: &'a str,
        receiver: &'a Expr,
    },
    InterfaceMethod {
        interface: &'a str,
        method: &'a str,
        receiver: &'a Expr,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct Call<'a> {
    pub target: CallTarget<'a>,
    args: &'a [Expr],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpawnTargetError {
    Extern,
    NotFreeFunction,
}

impl SpawnTargetError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Extern => "`wang func` cannot spawn an `extern fn`",
            Self::NotFreeFunction => "`wang func` currently supports free functions declared in Wang code",
        }
    }
}

impl<'a> Call<'a> {
    pub fn lower(source: &'a Expr, resolution: &'a Res) -> Option<Self> {
        let ExprKind::Call { callee, args } = &source.kind else {
            return None;
        };
        let receiver = || match &callee.kind {
            ExprKind::Field { base, .. } => Some(base.as_ref()),
            _ => None,
        };
        let target = match resolution {
            Res::Fn { module, name, is_extern, .. } => CallTarget::Function {
                module: *module,
                name,
                is_extern: *is_extern,
            },
            Res::Extension { module, name } => CallTarget::Extension {
                module: *module,
                name,
                receiver: receiver()?,
            },
            Res::Builtin { name } => CallTarget::Builtin(name),
            Res::Simd { op } => CallTarget::Simd(*op),
            Res::Method { name } => CallTarget::BuiltinMethod {
                name,
                receiver: receiver()?,
            },
            Res::UserMethod { key, .. } => CallTarget::UserMethod {
                key,
                receiver: receiver()?,
            },
            Res::InterfaceMethod { interface, method } => CallTarget::InterfaceMethod {
                interface,
                method,
                receiver: receiver()?,
            },
            _ => return None,
        };
        Some(Self { target, args })
    }

    /// Explicit arguments, including source immediates for signature checks.
    pub fn arguments(self) -> &'a [Expr] {
        self.args
    }

    /// Ordered operands for evaluation and native reachability.
    /// This excludes an intrinsic's immediate argument.
    pub fn operands(self) -> impl Iterator<Item = &'a Expr> {
        let receiver = match self.target {
            CallTarget::Extension { receiver, .. }
            | CallTarget::BuiltinMethod { receiver, .. }
            | CallTarget::UserMethod { receiver, .. }
            | CallTarget::InterfaceMethod { receiver, .. } => Some(receiver),
            CallTarget::Function { .. } | CallTarget::Builtin(_) | CallTarget::Simd(_) => None,
        };
        let args = match self.target {
            CallTarget::Simd(op) => op.operands(self.args),
            _ => self.args,
        };
        receiver.into_iter().chain(args)
    }

    pub fn detached_target(self) -> Result<(usize, &'a str), SpawnTargetError> {
        match self.target {
            CallTarget::Function { module, name, is_extern: false } => {
                Ok((module, name))
            }
            CallTarget::Function { is_extern: true, .. } => {
                Err(SpawnTargetError::Extern)
            }
            _ => Err(SpawnTargetError::NotFreeFunction),
        }
    }
}
