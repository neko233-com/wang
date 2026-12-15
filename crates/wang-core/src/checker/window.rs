//! Scoped byte consumers are verified over checked executable bodies.
//! Write permission belongs to a particular intrinsic, never to raw memview.
use super::*;
use crate::ir::{
    executable_body, Body, Call, CallTarget, Code, Integer, MatchPlan, PatternPlan, Place, Statement,
    StoreValue,
};
use std::collections::BTreeSet;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Access {
    Read,
    Write,
}

impl FnDef {
    /// Structural signature only: the owner and consumer body have independent
    /// mandatory proofs. No ordinary call may acquire this permission.
    pub fn is_window_writer(&self) -> bool {
        self.mutable_params.as_ref() == [0]
            && matches!(self.params.as_slice(), [(_, Type::MemView)])
            && self.ret == Type::Int(IntTy::I32)
            && !self.is_extern
            && !self.is_async
            && self.body.is_some()
            && self.type_params.is_empty()
            && self.generic_instance.is_none()
            && self.annotations.is_empty()
            && self.take_params.is_empty()
            && self.name != "main"
    }
}

impl Checker {
    pub(super) fn check_window(
        &mut self, id: ExprId, args: &[Expr], span: Span, access: Access,
    ) -> Type {
        let module = self.current_module;
        let write = access == Access::Write;
        let [owner, start, end, consumer] = args else {
            return self.window_error(access, span, if write {
                "expected Bytes.WithWriteWindow(owner, start, end, writer)"
            } else {
                "expected Bytes.WithReadWindow(owner, start, end, reader)"
            });
        };
        if self.in_global_init || self.async_depth != 0 {
            return self.window_error(access, span, if write {
                "a write window requires a local synchronous call"
            } else {
                "a read window requires a local synchronous call"
            });
        }
        if !matches!(&owner.kind, ExprKind::Ident(name) if self.is_local(name)) {
            return self.window_error(access, owner.span, "window owner must be an unexposed local byte[]");
        }
        if write {
            // An expected type must not turn an erased slot into proof of a buffer.
            if self.check_expr(owner, None) != Type::Bytes {
                return self.window_error(access, owner.span, "write window requires a concrete byte[] local");
            }
        } else {
            self.check_expr(owner, Some(&Type::Bytes));
        }
        let signed = Type::Int(IntTy::I64);
        for bound in [start, end] {
            if write {
                let actual = self.check_expr(bound, None);
                if !matches!(actual, Type::Int(_) | Type::LitInt(_) | Type::Error) {
                    return self.window_error(access, bound.span, "write window requires signed integer bounds");
                }
                self.coerce(bound, actual, &signed);
            } else {
                self.check_expr(bound, Some(&signed));
            }
        }

        let target = match &consumer.kind {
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
            return self.window_error(access, consumer.span, if write {
                "window writer must be a direct function name or an unshadowed import alias.writer, not a function value"
            } else {
                "window reader must be a direct function name or an unshadowed import alias.reader, not a function value"
            });
        };
        let key = format!("m{target}::{name}");
        let valid = self.functions.get(&key).is_some_and(|f| {
            if imported && !f.is_pub {
                return false;
            }
            if write {
                return f.is_window_writer();
            }
            !f.is_extern
                && !f.is_async
                && f.body.is_some()
                && f.type_params.is_empty()
                && f.annotations.is_empty()
                && f.take_params.is_empty()
                && f.mutable_params.is_empty()
                && matches!(f.params.as_slice(), [(_, Type::MemView)])
                && f.ret == Type::Int(IntTy::I32)
        });
        if !valid {
            return self.window_error(access, consumer.span, if write {
                "window writer must be a plain synchronous fn(var w: memview) -> int32 (pub when imported)"
            } else {
                "window reader must be a plain synchronous fn(memview) -> int32 (pub when imported)"
            });
        }
        let res = match access {
            Access::Read => Res::ReadWindow { module: target, reader: name.clone() },
            Access::Write => Res::WriteWindow { module: target, writer: name.clone() },
        };
        self.set_res(id, res);
        Type::Int(IntTy::I32)
    }

    fn window_error(&mut self, access: Access, span: Span, message: &str) -> Type {
        let code = match access {
            Access::Read => "E_READ_WINDOW",
            Access::Write => "E_WRITE_WINDOW",
        };
        self.error_code(self.current_module, span, code, message);
        Type::Error
    }
}

pub(super) fn check_consumers(project: &CheckedProject) -> Vec<Diagnostic> {
    let consumers: BTreeSet<_> = project
        .resolutions
        .iter()
        .filter_map(|res| match res {
            Res::ReadWindow { module, reader } => Some((*module, reader, Access::Read)),
            Res::WriteWindow { module, writer } => Some((*module, writer, Access::Write)),
            _ => None,
        })
        .collect();
    consumers.into_iter().filter_map(|(module, name, access)| {
        let function = &project.functions[&format!("m{module}::{name}")];
        let check = Consumer { project, receiver: &function.params[0].0, access };
        let result = match executable_body(project, function) {
            Ok(Some(body)) => check.body(body),
            Ok(None) => Err(function.span),
            Err(error) => Err(error.span),
        };
        result.err().map(|at| {
            let (code, message) = match access {
                Access::Read => ("E_READ_WINDOW_READER",
                    format!("window reader `{name}` may only use Len, Get or indexed reads of its window and local integer/boolean computation")),
                Access::Write => ("E_WRITE_WINDOW_WRITER",
                    format!("window writer `{name}` may only read or write its own window and compute with local integers and booleans")),
            };
            Diagnostic::error_code(Some(project.modules[module].source.clone()), at, code, message)
        })
    }).collect()
}

struct Consumer<'a> {
    project: &'a CheckedProject,
    receiver: &'a str,
    access: Access,
}

impl Consumer<'_> {
    fn view(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Ident(name) if name == self.receiver)
            && self.project.types.get(expr.id as usize) == Some(&Type::MemView)
            && !matches!(self.project.resolutions.get(expr.id as usize), Some(Res::Global { .. }))
    }

    fn evaluation(&self, expr: &Expr) -> Result<(), Span> {
        // Only a resolved built-in, as a whole statement. All operands
        // are checked even when nested inside statically dead branches.
        if self.access == Access::Write {
            if let Some(call) = self.project.resolutions.get(expr.id as usize)
                .and_then(|res| Call::lower(expr, res))
            {
                if let (CallTarget::BuiltinMethod { name: "Set", receiver }, [index, value]) =
                    (call.target, call.arguments())
                {
                    if !self.view(receiver) {
                        return Err(receiver.span);
                    }
                    self.scalar(index)?;
                    return self.scalar(value);
                }
            }
        }
        self.scalar(expr)
    }

    fn body(&self, body: &Body) -> Result<(), Span> {
        for instruction in &body.instructions {
            match &instruction.op {
                Statement::Bind { init, .. } => self.scalar(init)?,
                Statement::Evaluate(expr) => self.evaluation(expr)?,
                Statement::Assign(store) => {
                    match store.destination() {
                        Place::Local(name) if name != self.receiver => {}
                        Place::Index { base, index } if self.access == Access::Write
                            && self.view(base) && matches!(store.value_plan(), StoreValue::Set(_)) =>
                        {
                            self.scalar(&store.rhs)?;
                            self.scalar(index)?;
                            continue;
                        }
                        _ => return Err(instruction.span),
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
