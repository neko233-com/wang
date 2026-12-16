//! Checked typed task routes. No representation in the legacy status call ABI.
use crate::{ast::{Expr, ExprId, ExprKind}, checker::{CheckedProject, FnDef, Res}, types::{IntTy, Type}};
use super::{executable_body, Call, CallTarget, Statement};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TypedTaskKind { Int32 }

impl TypedTaskKind {
    pub fn value_type(self) -> Type { Type::Int(IntTy::I32) }
    pub fn task_type(self) -> Type { Type::TaskResult(Box::new(self.value_type())) }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedTypedLaunch {
    pub site: ExprId,
    pub owner_entry: String,
    pub worker: String,
    pub capture: ExprId,
    pub result: TypedTaskKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedTypedAwait {
    pub site: ExprId,
    pub owner_entry: String,
    pub launch: ExprId,
    pub task_use: ExprId,
    pub result: TypedTaskKind,
}

pub(crate) fn launch_operands(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let ExprKind::Call { callee, args } = &expr.kind else { return None };
    let ExprKind::Field { base, name } = &callee.kind else { return None };
    let [worker, capture] = args.as_slice() else { return None };
    (name == "Launch" && matches!(&base.kind, ExprKind::Ident(ns) if ns == "Task"))
        .then_some((worker, capture))
}

impl CheckedTypedLaunch {
    pub(crate) fn binds(&self, project: &CheckedProject, expr: &Expr) -> bool {
        let Some((target, capture)) = launch_operands(expr) else { return false };
        self.site == expr.id && self.capture == capture.id
            && project.types.get(expr.id as usize) == Some(&self.result.task_type())
            && project.types.get(capture.id as usize) == Some(&self.result.value_type())
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && matches!((&target.kind, project.resolutions.get(target.id as usize)),
                (ExprKind::Ident(written), Some(Res::FnRef { module, name }))
                    if written == name && self.worker == format!("m{module}::{name}"))
    }
}

impl CheckedTypedAwait {
    pub(crate) fn binds(&self, project: &CheckedProject, expr: &Expr) -> bool {
        let ExprKind::Await(task) = &expr.kind else { return false };
        self.site == expr.id && self.task_use == task.id
            && matches!(&task.kind, ExprKind::Ident(_))
            && project.types.get(expr.id as usize) == Some(&self.result.value_type())
            && project.types.get(task.id as usize) == Some(&self.result.task_type())
            && matches!(project.resolutions.get(task.id as usize), Some(Res::None))
    }
}

pub(crate) fn signature(worker: &FnDef, kind: TypedTaskKind) -> bool {
    let ty = kind.value_type();
    matches!(worker.params.as_slice(), [(_, arg)] if arg == &ty) && worker.ret == ty
        && worker.is_async && !worker.is_extern && worker.type_params.is_empty()
        && worker.generic_instance.is_none() && !worker.is_specialization_template()
        && worker.mutable_params.is_empty() && worker.take_params.is_empty()
        && worker.annotations.is_empty() && worker.key == format!("m{}::{}", worker.module, worker.name)
}

pub(crate) fn leaf(project: &CheckedProject, worker: &FnDef, kind: TypedTaskKind) -> bool {
    if !signature(worker, kind) { return false; }
    let Ok(Some(body)) = executable_body(project, worker) else { return false };
    let parameter = &worker.params[0].0;
    let returns_parameter = |expr: &Expr| {
        matches!(&expr.kind, ExprKind::Ident(name) if name == parameter)
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && project.types.get(expr.id as usize) == Some(&kind.value_type())
    };
    match body.instructions.as_ref() {
        [ret] => matches!(&ret.op, Statement::Return(Some(expr)) if returns_parameter(expr)),
        [fail, ret] => {
            let Statement::Evaluate(expr) = &fail.op else { return false };
            let Some(call) = project.resolutions.get(expr.id as usize)
                .and_then(|res| Call::lower(expr, res)) else { return false };
            matches!((call.target, call.arguments()), (CallTarget::Builtin("Assert"), [arg])
                if matches!(&arg.kind, ExprKind::Bool(false)))
                && matches!(&ret.op, Statement::Return(Some(expr)) if returns_parameter(expr))
        }
        _ => false,
    }
}
