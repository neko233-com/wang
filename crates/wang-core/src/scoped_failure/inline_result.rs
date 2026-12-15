//! Closed inline domain Result edges in an explicit synchronous fallible task.
use crate::ast::{BinOp, Expr, ExprId, ExprKind, Stmt, UnOp};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::ir::{executable_body, Body, Call, CallTarget, ResultPropagation, ResultSuccess, Statement};
use crate::types::{InlineSum, InlineVariant, IntTy, SumPayload, SumWidth, Type};

const LAYOUT: InlineSum = InlineSum::Result(
    SumPayload::Signed(SumWidth::W64),
    SumPayload::Signed(SumWidth::W32),
);

fn copied(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(IntTy::I64 | IntTy::I32))
}

fn private_result(f: &FnDef) -> bool {
    !f.is_pub && !f.is_async && !f.is_extern && f.dll.is_none()
        && f.type_params.is_empty() && f.generic_instance.is_none() && !f.name.contains('.')
        && f.annotations.is_empty()
        && f.take_params.is_empty() && f.mutable_params.is_empty()
        && f.params.iter().all(|(_, ty)| copied(ty))
        && f.ret.direct_inline_sum() == Some(LAYOUT)
}

fn ty<'a>(project: &'a CheckedProject, expr: &Expr) -> Option<&'a Type> {
    project.types.get(expr.id as usize)
}

fn call<'a>(project: &'a CheckedProject, expr: &'a Expr) -> Option<Call<'a>> {
    Call::lower(expr, project.resolutions.get(expr.id as usize)?)
}

fn constructor<'a>(project: &'a CheckedProject, expr: &'a Expr) -> Option<&'a Expr> {
    let call = call(project, expr)?;
    let CallTarget::InlineSum { variant, layout } = call.target else { return None };
    let [payload] = call.arguments() else { return None };
    let expected = layout.payload_type(variant)?;
    if layout != LAYOUT || !matches!(variant, InlineVariant::Ok | InlineVariant::Err)
        || ty(project, expr) != Some(&LAYOUT.ty())
        || ty(project, payload) != Some(&expected)
    {
        return None;
    }
    Some(payload)
}

fn scalar_literal_or_formal(project: &CheckedProject, expr: &Expr, f: &FnDef) -> bool {
    let Some(ty) = ty(project, expr) else { return false };
    if !copied(ty) && !matches!(ty, Type::LitInt(_)) { return false; }
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Bool(_) => true,
        ExprKind::Ident(name) => matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && f.params.iter().any(|(formal, formal_ty)| formal == name && formal_ty == ty),
        _ => false,
    }
}

fn leaf_scalar(project: &CheckedProject, expr: &Expr, f: &FnDef, fuel: &mut u16) -> bool {
    let Some(next) = fuel.checked_sub(1) else { return false };
    *fuel = next;
    if !ty(project, expr).is_some_and(|ty| copied(ty) || matches!(ty, Type::LitInt(_))) {
        return false;
    }
    match &expr.kind {
        ExprKind::Unary { op: UnOp::Neg, expr } => leaf_scalar(project, expr, f, fuel),
        ExprKind::Binary { op: BinOp::Add | BinOp::Sub | BinOp::Mul |
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, left, right } =>
            leaf_scalar(project, left, f, fuel) && leaf_scalar(project, right, f, fuel),
        _ => scalar_literal_or_formal(project, expr, f),
    }
}

/// This producer has no helper calls, stores, ownership or alternate return
/// carrier. Its complete reachable prefix must return a scalar Ok/Err.
fn leaf_block(project: &CheckedProject, f: &FnDef, body: &Body, fuel: &mut u16) -> Option<bool> {
    let mut returned = false;
    for inst in body.executable_prefix() {
        *fuel = fuel.checked_sub(1)?;
        if returned { return None; }
        returned = match &inst.op {
            Statement::Return(Some(value)) => {
                if !leaf_scalar(project, constructor(project, value)?, f, fuel) { return None; }
                true
            }
            Statement::Branch { condition, if_true, if_false } => {
                if ty(project, condition) != Some(&Type::Bool)
                    || !leaf_scalar(project, condition, f, fuel)
                {
                    return None;
                }
                let yes = leaf_block(project, f, if_true, fuel)?;
                let no = if let Some(other) = if_false {
                    leaf_block(project, f, other, fuel)?
                } else { false };
                yes && no
            }
            _ => return None,
        };
    }
    Some(returned)
}

fn leaf(project: &CheckedProject, f: &FnDef, body: &Body) -> bool {
    private_result(f) && leaf_block(project, f, body, &mut 64) == Some(true)
}

fn direct_producer(project: &CheckedProject, f: &FnDef, operand: &Expr) -> Option<()> {
    let edge = call(project, operand)?;
    let CallTarget::Function { module, name, is_extern: false } = edge.target else { return None };
    if f.module != module || edge.transfers() { return None; }
    let target = project.functions.get(&format!("m{module}::{name}"))?;
    if target.key == f.key || !private_result(target) || ty(project, operand) != Some(&LAYOUT.ty())
        || target.params.len() != edge.arguments().len()
    {
        return None;
    }
    for (i, (arg, (_, formal))) in edge.arguments().iter().zip(&target.params).enumerate() {
        if ty(project, arg) != Some(formal) || edge.borrows_argument_mutably(i)
            || !matches!(&arg.kind, ExprKind::Ident(_) | ExprKind::Int(_) | ExprKind::Bool(_))
            || (matches!(&arg.kind, ExprKind::Ident(_))
                && !matches!(project.resolutions.get(arg.id as usize), Some(Res::None)))
        {
            return None;
        }
    }
    let code = executable_body(project, target).ok().flatten()?;
    leaf(project, target, code).then_some(())
}


fn return_scalar(project: &CheckedProject, expr: &Expr, fuel: &mut u16) -> bool {
    let Some(next) = fuel.checked_sub(1) else { return false };
    *fuel = next;
    if !ty(project, expr).is_some_and(|ty| copied(ty) || matches!(ty, Type::LitInt(_))) {
        return false;
    }
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Bool(_) => true,
        ExprKind::Ident(_) => matches!(project.resolutions.get(expr.id as usize), Some(Res::None)),
        ExprKind::Unary { op: UnOp::Neg, expr } => return_scalar(project, expr, fuel),
        ExprKind::Binary { op: BinOp::Add | BinOp::Sub | BinOp::Mul, left, right } =>
            return_scalar(project, left, fuel) && return_scalar(project, right, fuel),
        ExprKind::Call { .. } => {
            let Some(edge) = call(project, expr) else { return false };
            let CallTarget::BuiltinMethod { name: "Get", receiver } = edge.target else { return false };
            edge.arguments().is_empty() && !edge.transfers()
                && matches!(receiver.kind, ExprKind::Ident(_))
                && matches!(project.resolutions.get(receiver.id as usize), Some(Res::None))
                && matches!(ty(project, receiver), Some(Type::Arc(inner)) if **inner == Type::Int(IntTy::I64))
        }
        _ => false,
    }
}

/// No instructions are emitted here. This is the admission of precisely one
/// immutable, directly paired propagation site in a checked helper frame, or
/// of the side-effect-free scalar Result leaf used by such a site.
pub(super) struct ResultFrame {
    operand: Option<ExprId>,
}

impl ResultFrame {
    pub(super) fn checked(project: &CheckedProject, f: &FnDef, body: &Body) -> Option<Self> {
        if !private_result(f) { return None; }
        if leaf(project, f, body) { return Some(Self { operand: None }); }
        let source = f.body.as_ref()?;
        if source.stmts.len() != body.instructions.len() { return None; }
        let mut sites = source.stmts.iter().zip(body.instructions.iter())
            .filter(|(_, inst)| matches!(inst.op, Statement::PropagateResult { .. }));
        let (Stmt::Let { name, mutable: false, init, .. }, inst) = sites.next()? else { return None };
        if sites.next().is_some() { return None; }
        let Statement::PropagateResult { success: ResultSuccess::Bind(bound), operand, plan } = &inst.op
            else { return None };
        let ExprKind::Call { args, .. } = &init.kind else { return None };
        let [from] = args.as_slice() else { return None };
        if name != bound || from.id != operand.id || !body.executable_prefix().iter().any(|i| std::ptr::eq(i, inst))
            || plan.input() != LAYOUT || plan.output() != LAYOUT
            || ty(project, init) != Some(&plan.success().ty())
            || !matches!(project.resolutions.get(init.id as usize),
                Some(Res::ResultPropagation { plan: actual }) if actual == plan)
        {
            return None;
        }
        direct_producer(project, f, operand)?;
        Some(Self { operand: Some(operand.id) })
    }

    pub(super) fn is_checked_bind(&self, success: &ResultSuccess, operand: &Expr, plan: ResultPropagation) -> bool {
        self.operand == Some(operand.id) && matches!(success, ResultSuccess::Bind(_))
            && plan.input() == LAYOUT && plan.output() == LAYOUT
    }

    pub(super) fn return_payload<'a>(&self, project: &'a CheckedProject, value: &'a Expr) -> Option<&'a Expr> {
        let payload = constructor(project, value)?;
        return_scalar(project, payload, &mut 64).then_some(payload)
    }
}
