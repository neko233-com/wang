//! A small, optional evaluator for checked single-expression scalar functions.
//! There is no VM/Host, global state, generated code, or effectful dispatch.
use crate::ast::{BinOp, Expr, ExprKind, Stmt, UnOp};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::{Span, Type};

use super::{Call, CallTarget, Inputs, Integer, IntegerArithmeticError, NumericTrap};

mod required;
pub(crate) use required::check as check_required;

pub const CONSTANT_CALL_STEP_LIMIT: usize = 128;
pub const CONSTANT_CALL_DEPTH_LIMIT: usize = 16;
const PARAMETER_LIMIT: usize = 8;
const TARGET_NAME_LIMIT: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConstantScalar {
    Bool(bool),
    Integer { width: Integer, bits: i64 },
}

impl ConstantScalar {
    fn matches(self, ty: &Type) -> bool {
        match self {
            Self::Bool(_) => *ty == Type::Bool,
            Self::Integer { width, .. } => Integer::of(ty) == Some(width),
        }
    }

    fn integer(self, width: Integer) -> Option<i64> {
        match self {
            Self::Integer {
                width: actual,
                bits,
            } if actual == width => Some(bits),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConstantCallReason {
    Unsupported,
    DepthLimit,
    StepLimit,
    Trap(NumericTrap),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ConstantCallRefusal {
    pub reason: ConstantCallReason,
    pub module: Option<usize>,
    pub span: Span,
}

impl ConstantCallRefusal {
    fn at(reason: ConstantCallReason, module: Option<usize>, expr: &Expr) -> Self {
        Self {
            reason,
            module,
            span: expr.span,
        }
    }

    fn unsupported(module: Option<usize>, expr: &Expr) -> Self {
        Self::at(ConstantCallReason::Unsupported, module, expr)
    }
}

#[derive(Clone, Copy, Default)]
struct Frame<'a> {
    function: Option<&'a FnDef>,
    args: [Option<ConstantScalar>; PARAMETER_LIMIT],
}

/// Opportunistic lowering only: a refusal must emit the original call, not a
/// compile-time error, so runtime behavior (including traps) is preserved.
pub fn constant_call(
    project: &CheckedProject,
    module: Option<usize>,
    expression: &Expr,
) -> Result<ConstantScalar, ConstantCallRefusal> {
    let mut eval = Evaluator {
        project,
        remaining: CONSTANT_CALL_STEP_LIMIT,
        require_pure_outer_call: true,
    };
    if !matches!(expression.kind, ExprKind::Call { .. }) {
        return Err(ConstantCallRefusal::unsupported(module, expression));
    }
    eval.expression(module, expression, Frame::default(), 0)
}

/// Evaluate the two exact inputs of a structurally admitted unary predicate.
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn evaluate_derive_predicate(project: &CheckedProject) -> Option<[bool; 2]> {
    let function = project.functions.get("m0::Select")?;
    let [(_, input)] = function.params.as_slice() else { return None; };
    if *input != Type::Bool || function.ret != Type::Bool || function.is_extern
        || function.is_async || function.dll.is_some() || !function.type_params.is_empty()
        || !function.annotations.is_empty()
    { return None; }
    let expression = result_expression(function)?;
    let run = |argument| {
        let mut frame = Frame { function: Some(function), ..Frame::default() };
        frame.args[0] = Some(ConstantScalar::Bool(argument));
        let mut evaluator = Evaluator {
            project, remaining: CONSTANT_CALL_STEP_LIMIT, require_pure_outer_call: true,
        };
        match evaluator.expression(Some(0), expression, frame, 0).ok()? {
            ConstantScalar::Bool(result) => Some(result),
            _ => None,
        }
    };
    Some([run(true)?, run(false)?])
}

// Structural contract, not a miniature statement VM. Never walk a loop or an
// ignored statement even if that statement would normally be pure.
fn result_expression(function: &FnDef) -> Option<&Expr> {
    let [Stmt::Return {
        value: Some(result),
        ..
    }] = function.body.as_ref()?.stmts.as_slice()
    else {
        return None;
    };
    Some(result)
}

struct Evaluator<'a> {
    project: &'a CheckedProject,
    remaining: usize,
    require_pure_outer_call: bool,
}

impl<'a> Evaluator<'a> {
    fn expression(
        &mut self,
        module: Option<usize>,
        expr: &Expr,
        frame: Frame<'a>,
        depth: usize,
    ) -> Result<ConstantScalar, ConstantCallRefusal> {
        if depth >= CONSTANT_CALL_DEPTH_LIMIT {
            return Err(ConstantCallRefusal::at(
                ConstantCallReason::DepthLimit,
                module,
                expr,
            ));
        }
        if self.remaining == 0 {
            return Err(ConstantCallRefusal::at(
                ConstantCallReason::StepLimit,
                module,
                expr,
            ));
        }
        self.remaining -= 1;
        let unsupported = || ConstantCallRefusal::unsupported(module, expr);
        let ty = self
            .project
            .types
            .get(expr.id as usize)
            .ok_or_else(unsupported)?;
        let res = self
            .project
            .resolutions
            .get(expr.id as usize)
            .ok_or_else(unsupported)?;
        let value = match &expr.kind {
            ExprKind::Bool(value) => ConstantScalar::Bool(*value),
            ExprKind::Int(bits) => {
                let width = Integer::of(ty).ok_or_else(unsupported)?;
                // Refuse non-representable contextual literals, rather than
                // manufacture a conversion not common to the checked consumers.
                if width.wrap(*bits) != *bits {
                    return Err(unsupported());
                }
                ConstantScalar::Integer { width, bits: *bits }
            }
            ExprKind::Ident(name) if matches!(res, Res::None) => {
                let function = frame.function.ok_or_else(unsupported)?;
                let slot = function
                    .params
                    .iter()
                    .position(|(n, _)| n == name)
                    .ok_or_else(unsupported)?;
                frame.args[slot].ok_or_else(unsupported)?
            }
            ExprKind::Call { .. } => self.call(module, expr, res, frame, depth)?,
            _ => {
                let Res::Compute { op } = *res else {
                    return Err(unsupported());
                };
                match op.bind(expr).map_err(|_| unsupported())? {
                    Inputs::Constant(bits) => {
                        let width = op.integer.ok_or_else(unsupported)?;
                        ConstantScalar::Integer {
                            width,
                            bits: width.wrap(bits),
                        }
                    }
                    Inputs::Unary(UnOp::Not, inner) => {
                        let ConstantScalar::Bool(result) =
                            self.expression(module, inner, frame, depth + 1)?
                        else {
                            return Err(unsupported());
                        };
                        ConstantScalar::Bool(!result)
                    }
                    Inputs::Unary(UnOp::Neg, inner) => {
                        let width = op.integer.ok_or_else(unsupported)?;
                        let val = self
                            .expression(module, inner, frame, depth + 1)?
                            .integer(width)
                            .ok_or_else(unsupported)?;
                        self.arithmetic(module, expr, width, BinOp::Sub, 0, val)?
                    }
                    Inputs::Binary(
                        bin @ (BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod),
                        left,
                        right,
                    ) => {
                        let width = op.integer.ok_or_else(unsupported)?;
                        let left = self
                            .expression(module, left, frame, depth + 1)?
                            .integer(width)
                            .ok_or_else(unsupported)?;
                        let right = self
                            .expression(module, right, frame, depth + 1)?
                            .integer(width)
                            .ok_or_else(unsupported)?;
                        self.arithmetic(module, expr, width, bin, left, right)?
                    }
                    _ => return Err(unsupported()),
                }
            }
        };
        // A contextual conversion may have changed the site's checked type
        // after Compute captured its actual width. Do not fold across it.
        value.matches(ty).then_some(value).ok_or_else(unsupported)
    }

    fn call(
        &mut self,
        module: Option<usize>,
        expr: &Expr,
        resolution: &Res,
        caller: Frame<'a>,
        depth: usize,
    ) -> Result<ConstantScalar, ConstantCallRefusal> {
        let unsupported = || ConstantCallRefusal::unsupported(module, expr);
        let call = Call::lower(expr, resolution).ok_or_else(unsupported)?;
        let CallTarget::Function {
            module: target,
            name,
            is_extern: false,
        } = call.target
        else {
            return Err(unsupported());
        };
        if name.len() > TARGET_NAME_LIMIT || call.requires_checked_direct_call() {
            return Err(unsupported());
        }
        let function = self
            .project
            .functions
            .get(&format!("m{target}::{name}"))
            .ok_or_else(unsupported)?;
        if function.is_async
            || function.is_extern
            || !function.type_params.is_empty()
            || !(function.ret == Type::Bool || Integer::of(&function.ret).is_some())
            || function.params.len() > PARAMETER_LIMIT
            || function.params.len() != call.arguments().len()
            || (depth == 0
                && self.require_pure_outer_call
                && !function.annotations.iter().any(|a| a.name == "Pure"))
        {
            return Err(unsupported());
        }
        let result = result_expression(function).ok_or_else(unsupported)?;
        let mut callee = Frame {
            function: Some(function),
            ..Frame::default()
        };
        for (index, (argument, (_, ty))) in
            call.arguments().iter().zip(&function.params).enumerate()
        {
            let value = self.expression(module, argument, caller, depth + 1)?;
            if !value.matches(ty) {
                return Err(ConstantCallRefusal::unsupported(module, argument));
            }
            callee.args[index] = Some(value);
        }
        let result_value = self.expression(Some(target), result, callee, depth + 1)?;
        result_value
            .matches(&function.ret)
            .then_some(result_value)
            .ok_or_else(|| ConstantCallRefusal::unsupported(Some(target), result))
    }

    fn arithmetic(
        &self,
        module: Option<usize>,
        expr: &Expr,
        width: Integer,
        op: BinOp,
        left: i64,
        right: i64,
    ) -> Result<ConstantScalar, ConstantCallRefusal> {
        let bits = width
            .checked_arithmetic(op, left, right)
            .map_err(|error| match error {
                IntegerArithmeticError::Trap(trap) => {
                    ConstantCallRefusal::at(ConstantCallReason::Trap(trap), module, expr)
                }
                IntegerArithmeticError::InvalidOperator => {
                    ConstantCallRefusal::unsupported(module, expr)
                }
            })?;
        Ok(ConstantScalar::Integer { width, bits })
    }
}
