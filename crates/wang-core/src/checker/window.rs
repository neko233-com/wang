//! Scoped read-only byte consumers are verified over checked executable bodies.
use super::*;
use crate::ir::{
    executable_body, Body, Call, CallTarget, Code, Integer, MatchPlan, PatternPlan, Place, Statement,
    StoreValue,
};
use std::collections::BTreeSet;

impl Checker {
    pub(super) fn check_window(&mut self, id: ExprId, args: &[Expr], span: Span) -> Type {
        let module = self.current_module;
        let [owner, start, end, reader] = args else {
            return self.window_error(
                span,
                "expected Bytes.WithReadWindow(owner, start, end, reader)",
            );
        };
        if self.in_global_init || self.async_depth != 0 {
            return self.window_error(span, "a read window requires a local synchronous call");
        }
        if !matches!(&owner.kind, ExprKind::Ident(name) if self.is_local(name)) {
            return self.window_error(owner.span, "window owner must be an unexposed local byte[]");
        }
        self.check_expr(owner, Some(&Type::Bytes));
        let signed = Type::Int(IntTy::I64);
        self.check_expr(start, Some(&signed));
        self.check_expr(end, Some(&signed));

        let target = match &reader.kind {
            ExprKind::Ident(name) if !self.is_local(name) => Some((module, name, false)),
            ExprKind::Field { base, name } => match &base.kind {
                ExprKind::Ident(alias) => {
                    let shadow = format!("m{module}::{alias}");
                    if self.is_local(alias)
                        || self.globals.contains_key(&shadow)
                        || self.functions.contains_key(&shadow)
                    {
                        None
                    } else {
                        self.modules[module]
                            .aliases
                            .get(alias)
                            .map(|&target| (target, name, true))
                    }
                }
                _ => None,
            },
            _ => None,
        };
        let Some((target, name, imported)) = target else {
            return self.window_error(
                reader.span,
                "window reader must be a direct function name or an unshadowed import alias.reader, not a function value",
            );
        };
        let key = format!("m{target}::{name}");
        let valid_reader = self.functions.get(&key).is_some_and(|f| {
            (!imported || f.is_pub)
                && !f.is_extern
                && !f.is_async
                && f.body.is_some()
                && f.type_params.is_empty()
                && f.annotations.is_empty()
                && f.take_params.is_empty()
                && f.mutable_params.is_empty()
                && matches!(f.params.as_slice(), [(_, Type::MemView)])
                && f.ret == Type::Int(IntTy::I32)
        });
        if !valid_reader {
            return self.window_error(
                reader.span,
                "window reader must be a plain synchronous fn(memview) -> int32 (pub when imported)",
            );
        }
        self.set_res(
            id,
            Res::ReadWindow {
                module: target,
                reader: name.clone(),
            },
        );
        Type::Int(IntTy::I32)
    }

    fn window_error(&mut self, span: Span, message: &str) -> Type {
        self.error_code(self.current_module, span, "E_READ_WINDOW", message);
        Type::Error
    }
}

pub(super) fn check_readers(project: &CheckedProject) -> Vec<Diagnostic> {
    let readers: BTreeSet<_> = project
        .resolutions
        .iter()
        .filter_map(|res| match res {
            Res::ReadWindow { module, reader } => Some((*module, reader)),
            _ => None,
        })
        .collect();
    readers.into_iter().filter_map(|(module, name)| {
        let function = &project.functions[&format!("m{module}::{name}")];
        let check = Reader { project, receiver: &function.params[0].0 };
        let result = match executable_body(project, function) {
            Ok(Some(body)) => check.body(body),
            Ok(None) => Err(function.span),
            Err(error) => Err(error.span),
        };
        result.err().map(|at| Diagnostic::error_code(
            Some(project.modules[module].source.clone()), at, "E_READ_WINDOW_READER",
            format!("window reader `{name}` may only use Len, Get or indexed reads of its window and local integer/boolean computation"),
        ))
    }).collect()
}

struct Reader<'a> {
    project: &'a CheckedProject,
    receiver: &'a str,
}

impl Reader<'_> {
    fn view(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Ident(name) if name == self.receiver)
            && self.project.types.get(expr.id as usize) == Some(&Type::MemView)
    }

    fn body(&self, body: &Body) -> Result<(), Span> {
        for instruction in &body.instructions {
            match &instruction.op {
                Statement::Bind { init, .. } | Statement::Evaluate(init) => self.scalar(init)?,
                Statement::Assign(store) => {
                    if !matches!(store.destination(), Place::Local(name) if name != self.receiver) {
                        return Err(instruction.span);
                    }
                    if let StoreValue::Compound { read, .. } = store.value_plan() {
                        self.scalar(read)?;
                    }
                    self.scalar(&store.rhs)?;
                }
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    self.scalar(condition)?;
                    self.body(if_true)?;
                    if let Some(body) = if_false {
                        self.body(body)?;
                    }
                }
                Statement::Range { bounds, body, .. } => {
                    self.scalar(&bounds.start)?;
                    self.scalar(&bounds.end)?;
                    self.body(body)?;
                }
                Statement::While {
                    condition, body, ..
                } => {
                    self.scalar(condition)?;
                    self.body(body)?;
                }
                Statement::Scope(body) => self.body(body)?,
                Statement::Return(Some(value)) => self.scalar(value)?,
                Statement::Jump(_) => {}
                Statement::Return(None) | Statement::Spawn(_) | Statement::PropagateResult { .. } => {
                    return Err(instruction.span);
                }
            }
        }
        Ok(())
    }

    fn scalar_match(&self, expr: &Expr, result: &Type) -> Result<(), Span> {
        let plan = MatchPlan::lower(expr)
            .and_then(|plan| plan.exact_scalar(&self.project.types, result))
            .ok_or(expr.span)?;
        self.scalar(plan.subject)?;
        // This is a proof for all checked source arms, not an execution walk.
        // A failing guard or a known subject never exempts another operand.
        for arm in plan.arms() {
            match arm.pattern {
                PatternPlan::Any => {}
                PatternPlan::Constant(value) => {
                    if matches!(value.kind, ExprKind::WideInt(_)) {
                        if !matches!(
                            self.project.resolutions.get(value.id as usize),
                            Some(Res::Compute { op })
                                if matches!(op.code, Code::Constant(_))
                                    && op.integer == Some(Integer::Unsigned(UIntTy::U64))
                        ) {
                            return Err(value.span);
                        }
                    } else {
                        self.scalar(value)?;
                    }
                }
                _ => return Err(expr.span),
            }
            if let Some(guard) = arm.guard {
                self.scalar(guard)?;
            }
            self.scalar(arm.result)?;
        }
        Ok(())
    }

    fn scalar(&self, expr: &Expr) -> Result<(), Span> {
        let Some(ty @ (Type::Bool | Type::Int(_) | Type::UInt(_) | Type::LitInt(_))) =
            self.project.types.get(expr.id as usize)
        else {
            return Err(expr.span);
        };
        match &expr.kind {
            ExprKind::Match { .. } => self.scalar_match(expr, ty),
            ExprKind::Int(_) | ExprKind::Bool(_) => Ok(()),
            ExprKind::Ident(_)
                if !matches!(
                    self.project.resolutions.get(expr.id as usize),
                    Some(Res::Global { .. })
                ) =>
            {
                Ok(())
            }
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => self.scalar(expr),
            ExprKind::Binary { left, right, .. } => {
                self.scalar(left)?;
                self.scalar(right)
            }
            ExprKind::Index { base, index } if self.view(base) => self.scalar(index),
            ExprKind::Call { .. } => {
                let plan = self
                    .project
                    .resolutions
                    .get(expr.id as usize)
                    .and_then(|res| Call::lower(expr, res))
                    .ok_or(expr.span)?;
                match (plan.target, plan.arguments()) {
                    (
                        CallTarget::BuiltinMethod {
                            name: "Len",
                            receiver,
                        },
                        [],
                    ) if self.view(receiver) => Ok(()),
                    (
                        CallTarget::BuiltinMethod {
                            name: "Get",
                            receiver,
                        },
                        [index],
                    ) if self.view(receiver) => self.scalar(index),
                    _ => Err(expr.span),
                }
            }
            _ => Err(expr.span),
        }
    }
}
