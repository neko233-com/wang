use super::*;
use crate::ast::{Expr, ExprKind};
use crate::checker::Res;
use crate::ir::{
    Call, CallTarget, Inputs, Jump, LoopId, MatchPlan, PatternPlan, Place, RangeBounds, Statement,
    Store, StoreValue,
};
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
        module: f.module,
        kinds: params,
        scopes: vec![f
            .params
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.clone(), Reg(i as u8)))
            .collect()],
        ops: Vec::new(),
        loops: Vec::new(),
    };
    if lower.body(body, false)? {
        return None;
    }
    Some(Program {
        direct_leaf: false,
        params: count,
        kinds: lower.kinds.into_boxed_slice(),
        ops: lower.ops.into_boxed_slice(),
        result,
    })
}

struct Lower<'a> {
    project: &'a CheckedProject,
    module: usize,
    kinds: Vec<Kind>,
    scopes: Vec<HashMap<String, Reg>>,
    ops: Vec<Op>,
    loops: Vec<LoopEdges>,
}

struct LoopEdges {
    id: LoopId,
    breaks: Vec<usize>,
    continues: Vec<usize>,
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
            Op::RangeCheck { exit, .. } | Op::WhileHead { exit, .. } => *exit = next,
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
                Statement::Assign(store) => {
                    self.store(store, stmt.span)?;
                    true
                }
                Statement::Range {
                    id,
                    binding,
                    bounds,
                    body,
                } => {
                    self.range(*id, binding, bounds, body, stmt.span)?;
                    true
                }
                Statement::While {
                    id,
                    condition,
                    body,
                } => {
                    self.while_loop(*id, condition, body)?;
                    true
                }
                Statement::Jump(jump) => {
                    let at = self.emit(Op::Jump(usize::MAX))?;
                    let target = self.loops.last_mut()?;
                    if target.id != jump.loop_id() {
                        return None;
                    }
                    match jump {
                        Jump::Break(_) => target.breaks.push(at),
                        Jump::Continue(_) => target.continues.push(at),
                    }
                    false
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

    fn local(&self, name: &str) -> Option<Reg> {
        self.scopes
            .iter()
            .rev()
            .find_map(|scope| scope.get(name).copied())
    }

    fn store(&mut self, store: &Store, span: Span) -> Option<()> {
        let Place::Local(name) = store.destination() else {
            return None;
        };
        let dst = self.local(name)?;
        let kind = Kind::of(&store.ty)?;
        if self.kinds[dst.index()] != kind {
            return None;
        }
        match store.value_plan() {
            StoreValue::Set(rhs) => {
                let src = self.expr(rhs)?;
                self.emit(Op::Copy(dst, src))?;
            }
            StoreValue::Compound {
                read,
                operator,
                rhs,
            } => {
                let left = self.expr(read)?;
                let right = self.expr(rhs)?;
                self.emit(Op::Binary {
                    dst,
                    operator,
                    left,
                    right,
                    width: Some(kind.integer()?),
                    span,
                })?;
            }
        }
        Some(())
    }

    fn range(
        &mut self,
        id: LoopId,
        binding: &str,
        bounds: &RangeBounds,
        body: &Body,
        span: Span,
    ) -> Option<()> {
        if bounds.integer != Integer::Signed(IntTy::I64) {
            return None;
        }
        let start = self.expr(&bounds.start)?;
        let end = self.expr(&bounds.end)?;
        let cursor = self.reg(Kind::SIGNED64)?;
        let limit = self.reg(Kind::SIGNED64)?;
        self.emit(Op::RangeStart {
            cursor,
            limit,
            start,
            end,
        })?;
        let header = self.emit(Op::RangeCheck {
            cursor,
            limit,
            exit: usize::MAX,
            span,
        })?;
        self.scopes
            .push(HashMap::from([(binding.to_owned(), cursor)]));
        let breaks = self.loop_body(id, header, body)?;
        self.scopes.pop();
        self.patch_loop_exit(header, breaks);
        Some(())
    }

    fn while_loop(&mut self, id: LoopId, condition: &Expr, body: &Body) -> Option<()> {
        let header = self.emit(Op::WhileHead {
            check: usize::MAX,
            exit: usize::MAX,
            span: condition.span,
        })?;
        let input = self.expr(condition)?;
        let pc = self.emit(Op::WhileCheck { input, header })?;
        let Op::WhileHead { check, .. } = &mut self.ops[header] else {
            unreachable!("lowerer just emitted the header")
        };
        *check = pc;
        let breaks = self.loop_body(id, header, body)?;
        self.patch_loop_exit(header, breaks);
        Some(())
    }

    fn loop_body(&mut self, id: LoopId, header: usize, body: &Body) -> Option<Vec<usize>> {
        self.loops.push(LoopEdges {
            id,
            breaks: Vec::new(),
            continues: Vec::new(),
        });
        let body_live = self.body(body, true)?;
        let edges = self.loops.pop()?;
        if body_live || !edges.continues.is_empty() {
            for at in edges.continues {
                self.patch(at);
            }
            self.emit(Op::LoopNext { header })?;
        }
        Some(edges.breaks)
    }

    fn patch_loop_exit(&mut self, header: usize, breaks: Vec<usize>) {
        self.patch(header);
        for at in breaks {
            self.patch(at);
        }
    }

    fn match_value(&mut self, plan: MatchPlan<'_>, dst: Reg) -> Option<Reg> {
        let subject = self.expr(plan.subject)?;
        let mut successes = Vec::new();
        for arm in plan.arms() {
            let misses_pattern = match arm.pattern {
                PatternPlan::Any => None,
                PatternPlan::Constant(value) => {
                    let right = self.expr(value)?;
                    let input = self.reg(Kind::Bool)?;
                    self.emit(Op::Binary {
                        dst: input,
                        operator: BinOp::Eq,
                        left: subject,
                        right,
                        width: None,
                        span: value.span,
                    })?;
                    Some(self.emit(Op::If {
                        input,
                        equals: false,
                        target: usize::MAX,
                    })?)
                }
                _ => return None,
            };
            let misses_guard = if let Some(guard) = arm.guard {
                let input = self.expr(guard)?;
                Some(self.emit(Op::If {
                    input,
                    equals: false,
                    target: usize::MAX,
                })?)
            } else {
                None
            };
            let result = self.expr(arm.result)?;
            self.emit(Op::Copy(dst, result))?;
            if arm.is_fallback() {
                // The verifier sees one write on each predecessor, including
                // this unconditionally selected final arm.
                for jump in successes {
                    self.patch(jump);
                }
                return Some(dst);
            }
            successes.push(self.emit(Op::Jump(usize::MAX))?);
            for miss in misses_pattern.into_iter().chain(misses_guard) {
                self.patch(miss);
            }
        }
        None
    }

    fn expr(&mut self, expr: &Expr) -> Option<Reg> {
        let project = self.project;
        let id = expr.id as usize;
        let ty = project.types.get(id)?;
        let kind = Kind::of(ty)?;
        let resolution = project.resolutions.get(id)?;
        if let Res::None = resolution {
            if let ExprKind::Ident(name) = &expr.kind {
                let src = self.local(name)?;
                if kind != self.kinds[src.index()] {
                    return None; // contextual promotion is not a register copy
                }
                // Expressions capture a value, not the binding's mutable slot.
                // Bind can therefore safely own this expression register.
                let dst = self.reg(kind)?;
                self.emit(Op::Copy(dst, src))?;
                return Some(dst);
            }
        }
        if matches!(resolution, Res::None) {
            if let Some(plan) = MatchPlan::lower(expr) {
                if let Some(selected) = plan.literal_bool_arm(&project.types, &project.resolutions, ty) {
                    return self.expr(selected);
                }
                let dst = self.reg(kind)?;
                return self.match_value(plan.exact_scalar(&project.types, ty)?, dst);
            }
        }
        let dst = self.reg(kind)?;
        let op = match resolution {
            Res::None => match (&expr.kind, kind) {
                (ExprKind::Int(n), Kind::Integer(Integer::Signed(_))) => Op::Const(dst, *n),
                (ExprKind::Int(n), Kind::Integer(Integer::Unsigned(_))) if *n >= 0 => {
                    Op::Const(dst, *n)
                }
                (ExprKind::Bool(p), Kind::Bool) => Op::Const(dst, i64::from(*p)),
                _ => return None,
            },
            Res::Compute { op } => match op.bind(expr).ok()? {
                Inputs::Constant(bits) if op.integer.is_some() && op.integer == kind.integer() => {
                    Op::Const(dst, bits)
                }
                Inputs::Cast(input) => {
                    let from = Integer::of(project.types.get(input.id as usize)?)?;
                    let to = kind.integer()?;
                    // Compute recorded the written width before contextual
                    // coercion. A widened expression cannot replace that cast.
                    if op.integer != Some(to)
                        || Integer::of(ty) != Some(to)
                        || matches!(&input.kind, ExprKind::Int(_) | ExprKind::WideInt(_))
                    {
                        return None;
                    }
                    let input = self.expr(input)?;
                    if self.kinds[input.index()] != Kind::Integer(from) {
                        return None;
                    }
                    Op::CastInteger { dst, input }
                }
                Inputs::BooleanToInteger(input) => {
                    let to = kind.integer()?;
                    if op.integer != Some(to)
                        || Integer::of(ty) != Some(to)
                        || project.types.get(input.id as usize) != Some(&crate::Type::Bool)
                    {
                        return None;
                    }
                    let input = self.expr(input)?;
                    if self.kinds[input.index()] != Kind::Bool {
                        return None;
                    }
                    // Evaluate the checked operand once. Both outgoing paths
                    // define the same exact-width result, one as 0 and one as 1.
                    self.emit(Op::Const(dst, 0))?;
                    let when_false = self.emit(Op::If {
                        input,
                        equals: false,
                        target: usize::MAX,
                    })?;
                    self.emit(Op::Const(dst, 1))?;
                    self.patch(when_false);
                    return Some(dst);
                }
                Inputs::IntegerToBoolean(from, input) => {
                    if kind != Kind::Bool
                        || Integer::of(project.types.get(input.id as usize)?) != Some(from)
                    {
                        return None;
                    }
                    let input = self.expr(input)?;
                    let source = Kind::Integer(from);
                    if self.kinds[input.index()] != source {
                        return None;
                    }
                    // Existing integer lanes already carry canonical source bits.
                    // An exact typed zero compare neither narrows the lane nor erases it.
                    let zero = self.reg(source)?;
                    self.emit(Op::Const(zero, 0))?;
                    Op::Binary {
                        dst,
                        operator: BinOp::Ne,
                        left: input,
                        right: zero,
                        width: None,
                        span: expr.span,
                    }
                }
                Inputs::Unary(UnOp::Neg, input) if kind != Kind::SIGNED64 => {
                    let lane = kind.integer()?;
                    if op.integer != Some(lane)
                        || Integer::of(project.types.get(input.id as usize)?) != Some(lane)
                    {
                        return None;
                    }
                    let right = self.expr(input)?;
                    if self.kinds[right.index()] != kind {
                        return None;
                    }
                    // The operand has already executed once. Reuse checked
                    // fixed-width subtraction from a zero in the same lane.
                    let left = self.reg(kind)?;
                    self.emit(Op::Const(left, 0))?;
                    Op::Binary {
                        dst,
                        operator: BinOp::Sub,
                        left,
                        right,
                        width: Some(lane),
                        span: expr.span,
                    }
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
                        width: op.integer,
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
                let source_file = match &expr.kind {
                    ExprKind::Call { callee, .. } => match &callee.kind {
                        ExprKind::Field { base, name: member } if member == name => match &base.kind {
                            ExprKind::Ident(alias)
                                if source_file_call_matches(project, self.module, module, alias, name) =>
                            {
                                Some((self.module, alias.as_str().into()))
                            }
                            _ => None,
                        },
                        _ => None,
                    },
                    _ => None,
                };
                Op::Call {
                    dst,
                    module,
                    name: name.into(),
                    args: args.into_boxed_slice(),
                    source_file,
                    span: expr.span,
                }
            }
            _ => return None,
        };
        self.emit(op)?;
        Some(dst)
    }
}
