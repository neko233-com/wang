use super::*;
use crate::ast::{Expr, ExprKind};
use crate::checker::Res;
use crate::ir::{Call, CallTarget, Inputs, Integer, Statement};
use std::collections::HashMap;

pub(super) fn compile(
    project: &CheckedProject,
    f: &FnDef,
    body: &Body,
    params: Vec<Kind>,
    result: Kind,
) -> Option<Program> {
    let count = params.len();
    let mut lower = Lower {
        project,
        kinds: params,
        scopes: vec![f
            .params
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.clone(), Reg(i as u8)))
            .collect()],
        ops: Vec::new(),
    };
    if lower.body(body, false)? {
        return None;
    }
    Some(Program {
        params: count,
        kinds: lower.kinds.into_boxed_slice(),
        ops: lower.ops.into_boxed_slice(),
        result,
    })
}

struct Lower<'a> {
    project: &'a CheckedProject,
    kinds: Vec<Kind>,
    scopes: Vec<HashMap<String, Reg>>,
    ops: Vec<Op>,
}

impl Lower<'_> {
    fn reg(&mut self, kind: Kind) -> Option<Reg> {
        if self.kinds.len() == MAX_REGISTERS {
            return None;
        }
        let reg = Reg(self.kinds.len() as u8);
        self.kinds.push(kind);
        Some(reg)
    }

    fn emit(&mut self, op: Op) -> Option<usize> {
        let at = self.ops.len();
        if at == MAX_OPS {
            return None;
        }
        self.ops.push(op);
        Some(at)
    }

    fn patch(&mut self, at: usize) {
        let next = self.ops.len();
        match &mut self.ops[at] {
            Op::If { target, .. } | Op::Jump(target) => *target = next,
            _ => unreachable!("lowerer only patches branches"),
        }
    }

    /// True means a reachable fallthrough. Source was fully checked earlier.
    fn body(&mut self, body: &Body, child: bool) -> Option<bool> {
        if child {
            self.scopes.push(HashMap::new());
        }
        let mut live = true;
        for stmt in body.executable_prefix() {
            if !live {
                break;
            }
            self.emit(Op::Statement(body.span))?;
            live = match &stmt.op {
                Statement::Bind { name, init } => {
                    let reg = self.expr(init)?;
                    self.scopes.last_mut()?.insert(name.clone(), reg);
                    true
                }
                Statement::Evaluate(expr) => {
                    self.expr(expr)?;
                    true
                }
                Statement::Return(Some(expr)) => {
                    let reg = self.expr(expr)?;
                    self.emit(Op::Return(reg))?;
                    false
                }
                Statement::Scope(body) => self.body(body, true)?,
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    let input = self.expr(condition)?;
                    let otherwise = self.emit(Op::If {
                        input,
                        equals: false,
                        target: usize::MAX,
                    })?;
                    let true_live = self.body(if_true, true)?;
                    if let Some(if_false) = if_false {
                        let join = if true_live {
                            Some(self.emit(Op::Jump(usize::MAX))?)
                        } else {
                            None
                        };
                        self.patch(otherwise);
                        let false_live = self.body(if_false, true)?;
                        if let Some(join) = join {
                            self.patch(join);
                        }
                        true_live || false_live
                    } else {
                        self.patch(otherwise);
                        true
                    }
                }
                _ => return None,
            };
            if live {
                self.emit(Op::EndStatement)?;
            }
        }
        if child {
            self.scopes.pop();
        }
        Some(live)
    }

    fn expr(&mut self, expr: &Expr) -> Option<Reg> {
        let project = self.project;
        let id = expr.id as usize;
        let kind = Kind::of(project.types.get(id)?)?;
        let resolution = project.resolutions.get(id)?;
        if let Res::None = resolution {
            if let ExprKind::Ident(name) = &expr.kind {
                let reg = *self.scopes.iter().rev().find_map(|scope| scope.get(name))?;
                return (self.kinds[reg.index()] == kind).then_some(reg);
            }
        }
        let dst = self.reg(kind)?;
        let op = match resolution {
            Res::None => match (&expr.kind, kind) {
                (ExprKind::Int(n), Kind::Integer) => Op::Const(dst, *n),
                (ExprKind::Bool(p), Kind::Bool) => Op::Const(dst, i64::from(*p)),
                _ => return None,
            },
            Res::Compute { op } => match op.bind(expr).ok()? {
                Inputs::Constant(bits) if op.integer == Some(Integer::Signed(IntTy::I64)) => {
                    Op::Const(dst, bits)
                }
                Inputs::Unary(operator, input) => Op::Unary {
                    dst,
                    operator,
                    input: self.expr(input)?,
                },
                Inputs::Binary(operator, left, right) => {
                    let left = self.expr(left)?;
                    let right = self.expr(right)?;
                    Op::Binary {
                        dst,
                        operator,
                        left,
                        right,
                        span: expr.span,
                    }
                }
                Inputs::StopOn(equals, left, right) => {
                    let left = self.expr(left)?;
                    self.emit(Op::Copy(dst, left))?;
                    let skip = self.emit(Op::If {
                        input: left,
                        equals,
                        target: usize::MAX,
                    })?;
                    let right = self.expr(right)?;
                    self.emit(Op::Copy(dst, right))?;
                    self.patch(skip);
                    return Some(dst);
                }
                _ => return None,
            },
            Res::Fn { .. } => {
                let call = Call::lower(expr, resolution)?;
                let CallTarget::Function {
                    module,
                    name,
                    is_extern: false,
                } = call.target
                else {
                    return None;
                };
                if call.requires_checked_direct_call() {
                    return None;
                }
                let target = project.functions.get(&format!("m{module}::{name}"))?;
                let (params, ret) = signature(target)?;
                if kind != ret || params.len() != call.arguments().len() {
                    return None;
                }
                let args = call
                    .operands()
                    .map(|arg| self.expr(arg))
                    .collect::<Option<Vec<_>>>()?;
                Op::Call {
                    dst,
                    module,
                    name: name.into(),
                    args: args.into_boxed_slice(),
                    span: expr.span,
                }
            }
            _ => return None,
        };
        self.emit(op)?;
        Some(dst)
    }
}
