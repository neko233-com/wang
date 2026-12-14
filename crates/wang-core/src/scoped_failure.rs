//! Closed checked call graphs for recoverable Wang Panic in a task.
//! Unproven calls fail at check time rather than continue from a dummy return.
use std::collections::BTreeSet;

use crate::ast::{Block, Expr, ExprKind, Stmt, StrSeg};
use crate::checker::{CheckedProject, FnDef};
use crate::ir::{Call, CallTarget};
use crate::source::{Diagnostic, Span};
use crate::types::Type;

pub(crate) struct Root {
    pub module: usize,
    pub span: Span,
    pub target: String,
}

pub(crate) fn check(
    project: &CheckedProject,
    mut roots: Vec<Root>,
) -> Result<BTreeSet<String>, Vec<Diagnostic>> {
    roots.sort_by_key(|r| (r.module, r.span.start));
    let mut checked = BTreeSet::new();
    let mut diagnostics = Vec::new();
    for root in roots {
        let mut scan = Scan {
            project,
            todo: vec![root.target.clone()],
        };
        let mut visited = BTreeSet::new();
        while let Some(key) = scan.todo.pop() {
            if checked.contains(&key) || !visited.insert(key.clone()) {
                continue;
            }
            let result = match project.functions.get(&key) {
                Some(f) => scan.function(f, key == root.target),
                None => Err("missing checked function".into()),
            };
            if let Err(why) = result {
                diagnostics.push(Diagnostic::error_code(
                    Some(project.modules[root.module].source.clone()),
                    root.span,
                    "E_TASK_FAILURE_UNPROVEN",
                    format!("`Task.LaunchFallible` cannot prove a closed Panic return path through `{key}`: {why}"),
                ));
                break;
            }
        }
        checked.extend(visited);
    }
    if diagnostics.is_empty() {
        Ok(checked)
    } else {
        Err(diagnostics)
    }
}

struct Scan<'a> {
    project: &'a CheckedProject,
    todo: Vec<String>,
}

fn own(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Arc(_) | Type::Rc(_) | Type::Weak(_) | Type::Arena | Type::ArenaRef(_)
    )
}

impl Scan<'_> {
    fn function(&mut self, f: &FnDef, entry: bool) -> Result<(), String> {
        if f.is_extern
            || f.is_async
            || !f.type_params.is_empty()
            || own(&f.ret)
            || f.params
                .iter()
                .any(|(_, ty)| own(ty) && !(entry && matches!(ty, Type::Arc(_))))
        {
            return Err("requires a synchronous free-function frame without owned helper operands or result".into());
        }
        let body = f.body.as_ref().ok_or("missing Wang body")?;
        self.block(body)
    }

    fn block(&mut self, block: &Block) -> Result<(), String> {
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let { init, .. } => self.expr(init, true)?,
                Stmt::Expr(e) => self.expr(e, false)?,
                Stmt::Assign { target, value, .. } => {
                    if own(&self.project.types[target.id as usize]) {
                        return Err(
                            "ownership reassignment has no checked abrupt cleanup edge".into()
                        );
                    }
                    self.expr(target, false)?;
                    self.expr(value, false)?;
                }
                Stmt::Return { value, .. } => {
                    if let Some(value) = value {
                        self.expr(value, false)?;
                    }
                }
                Stmt::If {
                    cond,
                    then_block,
                    else_block,
                    ..
                } => {
                    self.expr(cond, false)?;
                    self.block(then_block)?;
                    if let Some(body) = else_block {
                        self.block(body)?;
                    }
                }
                Stmt::While { cond, body, .. } => {
                    self.expr(cond, false)?;
                    self.block(body)?;
                }
                Stmt::For {
                    start, end, body, ..
                } => {
                    self.expr(start, false)?;
                    self.expr(end, false)?;
                    self.block(body)?;
                }
                Stmt::Block(inner) => self.block(inner)?,
                Stmt::Break(_) | Stmt::Continue(_) => {}
                Stmt::Spawn { .. } => {
                    return Err("detached spawn is not a checked return edge".into())
                }
            }
        }
        Ok(())
    }

    fn expr(&mut self, e: &Expr, local: bool) -> Result<(), String> {
        let ty = &self.project.types[e.id as usize];
        let res = &self.project.resolutions[e.id as usize];
        if own(ty)
            && !(matches!(e.kind, ExprKind::Ident(_))
                || (local && matches!(e.kind, ExprKind::Call { .. })))
        {
            return Err(
                "a partially evaluated ownership temporary has no checked cleanup edge".into(),
            );
        }
        match &e.kind {
            ExprKind::Call { .. } => {
                let call = Call::lower(e, res).ok_or("unchecked or dynamic call")?;
                match call.target {
                    CallTarget::Function { module, name, is_extern: false } => {
                        let key = format!("m{module}::{name}");
                        let target = self.project.functions.get(&key).ok_or("unresolved helper")?;
                        if own(&target.ret) || target.params.iter().any(|(_, ty)| own(ty)) {
                            return Err("owned helper arguments or result lack a checked temporary cleanup edge".into());
                        }
                        self.todo.push(key);
                    }
                    CallTarget::Simd(_) => {}
                    CallTarget::Builtin("Task.LaunchFallible") => {
                        // This named worker is independently checked at its own
                        // launch site, not executed in the current frame.
                        for operand in call.arguments().iter().skip(1) {
                            if own(&self.project.types[operand.id as usize]) {
                                return Err("owned nested task arguments are outside the checked closure".into());
                            }
                            self.expr(operand, false)?;
                        }
                        return Ok(());
                    }
                    CallTarget::Builtin("Panic" | "Io.Print" | "Io.Println" | "Assert" | "AssertEq"
                        | "AssertNe" | "Len" | "ToString" | "Channel.Create" | "Channel.Buffered"
                        | "Channel.Select" | "Channel.Unlimited" | "Time.NowMs" | "Time.SleepMs") => {}
                    CallTarget::Builtin("Arc.New") if local => {}
                    CallTarget::BuiltinMethod { name, receiver } if match &self.project.types[receiver.id as usize] {
                        Type::Task | Type::Channel(_) => true,
                        Type::Arc(_) => matches!(name, "Get" | "StrongCount") || (name == "Clone" && local),
                        _ => false,
                    } => {}
                    CallTarget::Builtin(name) | CallTarget::BuiltinMethod { name, .. } => {
                        return Err(format!("builtin `{name}` has no verified synchronous cleanup edge"));
                    }
                    _ => return Err("dynamic, foreign, method-dispatch or callback return is outside this scope".into()),
                }
                for operand in call.operands() {
                    self.expr(operand, false)?;
                }
            }
            ExprKind::Await(_) => {
                return Err("await is outside the checked synchronous closure".into())
            }
            ExprKind::Str(parts) => {
                for part in parts {
                    if let StrSeg::Expr(value) = part {
                        self.expr(value, false)?;
                    }
                }
            }
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => self.expr(expr, false)?,
            ExprKind::Binary { left, right, .. }
            | ExprKind::Range {
                start: left,
                end: right,
            }
            | ExprKind::Index {
                base: left,
                index: right,
            } => {
                self.expr(left, false)?;
                self.expr(right, false)?;
            }
            ExprKind::Field { base, .. } => self.expr(base, false)?,
            ExprKind::Array(values) => {
                for value in values {
                    self.expr(value, false)?;
                }
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, value) in fields {
                    self.expr(value, false)?;
                }
            }
            ExprKind::Match { subject, arms } => {
                self.expr(subject, false)?;
                for arm in arms {
                    let mut issue = None;
                    arm.pattern.visit(&mut |e| {
                        if issue.is_none() {
                            issue = self.expr(e, false).err();
                        }
                    });
                    if let Some(why) = issue {
                        return Err(why);
                    }
                    if let Some(guard) = &arm.guard {
                        self.expr(guard, false)?;
                    }
                    self.expr(&arm.result, false)?;
                }
            }
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::BytesLit(_)
            | ExprKind::Ident(_)
            | ExprKind::EnumVariant { .. } => {}
        }
        Ok(())
    }
}
