//! Sealed, one-shot Win64 FS image. The ticket never has a Wang ABI or local.
//! No generic Task lowering, object-cache hit, or hosted linker is legal here.
use super::*;
use wang_core::ir::{
    typed_task_leaf, CheckedTypedAwait, CheckedTypedHandoff, CheckedTypedLaunch,
    TypedTaskKind, TypedTaskValueLayout,
};

pub(super) const EXECUTOR: &str =
    "E_TYPED_TASK_EXECUTOR: expected fresh Win64 MSVC self-linked console source without plugins, pruning or cache";
const SHAPE: &str =
    "E_TYPED_TASK_CONTEXT: expected global-free main, literal or one immutable int32 capture, adjacent launch and await, and direct print or return of the int32 result";
const STATE: &str = "E_TYPED_TASK_STATE: inconsistent checked native task image";

pub(super) struct Plan {
    pub(super) launch: CheckedTypedLaunch,
    wait: CheckedTypedAwait,
    prior: Option<wang_core::ast::ExprId>,
    return_value: Option<wang_core::ast::ExprId>,
}

#[derive(Default)]
pub(super) enum Phase {
    #[default]
    Outside,
    InitCapture,
    Ready,
    Pending(Value),
    Consumed,
}

fn local_i32(p: &CheckedProject, expr: &Expr, name: &str) -> bool {
    matches!(&expr.kind, ExprKind::Ident(id) if id == name)
        && matches!(p.resolutions.get(expr.id as usize), Some(Res::None))
        && p.types.get(expr.id as usize) == Some(&TypedTaskKind::Int32.value_type())
}

fn int32_literal(p: &CheckedProject, expr: &Expr) -> bool {
    if p.types.get(expr.id as usize) != Some(&TypedTaskKind::Int32.value_type()) {
        return false;
    }
    let n = match (&expr.kind, p.resolutions.get(expr.id as usize)) {
        (ExprKind::Int(n), Some(Res::None)) => Some(*n),
        (ExprKind::Unary { op: UnOp::Neg, expr: magnitude }, Some(Res::Compute { op }))
            if op.code == wang_core::ir::Code::Unary(UnOp::Neg) && op.integer.is_none()
                && matches!(p.resolutions.get(magnitude.id as usize), Some(Res::None))
                && p.types.get(magnitude.id as usize) == Some(&Type::Int(wang_core::types::IntTy::I64)) =>
        {
            match &magnitude.kind {
                ExprKind::Int(n) if *n >= 0 => n.checked_neg(),
                _ => None,
            }
        }
        _ => None,
    };
    n.is_some_and(|n| i32::try_from(n).is_ok())
}

impl Plan {
    pub(super) fn entry_phase(&self) -> Phase {
        if self.prior.is_some() { Phase::InitCapture } else { Phase::Ready }
    }

    pub(super) fn permits_return(&self, value: Option<&Expr>) -> bool {
        self.return_value.is_some() && self.return_value == value.map(|v| v.id)
    }

    pub(super) fn checked(p: &CheckedProject) -> Result<Self, String> {
        // The only production caller has already admitted the original
        // FreestandingWin64Source Build and passes that Build's program
        // borrow to this constructor and to the compiler. A handoff alone
        // is not a source grant and cannot admit a cloned graph or an ABI.
        let key = p.main_key().ok_or(SHAPE)?;
        let main = p.functions.get(&key).ok_or(SHAPE)?;
        if !p.globals.is_empty() || main.key != key || main.module != p.entry
            || main.is_extern || main.is_async || main.dll.is_some()
            || (main.ret != Type::Void && main.ret != TypedTaskKind::Int32.value_type())
            || !main.annotations.is_empty() || !main.params.is_empty() || !main.type_params.is_empty()
            || main.generic_instance.is_some() || p.continuation(&key).is_some()
        {
            return Err(SHAPE.into());
        }
        let body = executable_body(p, main).map_err(|e| e.to_string())?.ok_or(SHAPE)?;
        let instructions = body.instructions.as_ref();
        let (prior, tail) = match instructions {
            [first, tail @ ..] if matches!(&first.op, Statement::Bind { init, .. }
                if p.typed_task_launch(init).is_none()) =>
            {
                let Statement::Bind { name, init } = &first.op else { return Err(STATE.into()) };
                // Mutability does not appear in executable Bind. Rebind it
                // against the identical first lexical declaration, not a name
                // search or a newly reconstructed source expression.
                let declared = main.body.as_ref().and_then(|body| body.stmts.first());
                if !matches!(declared, Some(wang_core::ast::Stmt::Let {
                    name: local, mutable: false, init: source, ..
                }) if local == name && source.id == init.id)
                    || !int32_literal(p, init)
                {
                    return Err(SHAPE.into());
                }
                (Some((name, init.id)), tail)
            }
            _ => (None, instructions),
        };
        let [first, next, rest @ ..] = tail else { return Err(SHAPE.into()); };
        let Statement::Bind { name, init } = &first.op else { return Err(SHAPE.into()) };
        let Statement::Bind { name: result, init: observe } = &next.op else { return Err(SHAPE.into()) };
        let handoff = CheckedTypedHandoff::checked(p, main, init, observe).ok_or(SHAPE)?;
        let launch = handoff.launch();
        let wait = handoff.wait();
        let value_layout = TypedTaskValueLayout { bytes: 4, alignment: 4 };
        if !handoff.matches_generation(p) || handoff.capture_layout() != value_layout
            || handoff.result_layout() != value_layout || launch.result != TypedTaskKind::Int32
        {
            return Err(STATE.into());
        }
        // Preserve the native prior/return exclusion against every exact
        // handoff expression, not just the result binding's spelling.
        let capture = handoff.capture();
        let ExprKind::Call { args, .. } = &init.kind else { return Err(STATE.into()); };
        let [target, _] = args.as_slice() else { return Err(STATE.into()); };
        let ids = [launch.site, target.id, capture.id, wait.site, wait.task_use];
        let capture_ok = match prior {
            Some((local, init_id)) => !ids.contains(&init_id) && local != name && local != result
                && local_i32(p, capture, local),
            None => int32_literal(p, capture),
        };
        if !capture_ok { return Err(SHAPE.into()); }
        let worker = handoff.worker();
        if worker.key != launch.worker || worker.module != main.module || worker.key == key
            || worker.dll.is_some() || p.continuation(&worker.key).is_some()
            || !typed_task_leaf(p, worker, launch.result)
        {
            return Err(SHAPE.into());
        }
        let return_value = match rest {
            [] if main.ret == Type::Void => None,
            [last] => match &last.op {
                Statement::Return(Some(value)) if main.ret == launch.result.value_type()
                    && local_i32(p, value, result) && !ids.contains(&value.id)
                    && !prior.is_some_and(|(_, init)| init == value.id) =>
                {
                    Some(value.id)
                }
                Statement::Evaluate(print) if main.ret == Type::Void => {
                    let call = Call::lower(print, p.resolutions.get(print.id as usize).ok_or(STATE)?)
                        .ok_or(SHAPE)?;
                    let (CallTarget::Builtin("Io.Println"), [arg]) = (call.target, call.arguments())
                        else { return Err(SHAPE.into()); };
                    if !local_i32(p, arg, result) { return Err(SHAPE.into()); }
                    None
                }
                _ => return Err(SHAPE.into()),
            },
            _ => return Err(SHAPE.into()),
        };
        Ok(Self { launch: launch.clone(), wait: wait.clone(), prior: prior.map(|(_, id)| id), return_value })
    }
}

impl AotCompiler<'_> {
    fn typed_guard(&mut self, b: &mut FunctionBuilder, ok: Value, tag: Value) {
        let pass = b.create_block();
        let fail = b.create_block();
        b.ins().brif(ok, pass, &[], fail, &[]);
        b.switch_to_block(fail);
        self.call_runtime(b, self.runtime.typed_fail, &[tag]);
        // Even a broken runtime or a foreign owner must never reach a result bind.
        b.ins().trap(cranelift_codegen::ir::TrapCode::user(1).expect("valid trap code"));
        b.switch_to_block(pass);
    }

    pub(super) fn typed_enter(&mut self, b: &mut FunctionBuilder) -> Result<(), String> {
        let status = self.call_runtime(b, self.runtime.typed_enter, &[]).ok_or(STATE)?;
        let ok = b.ins().icmp_imm_s(IntCC::Equal, status, 1);
        let owner = b.ins().iconst(types::I64, 6);
        self.typed_guard(b, ok, owner);
        Ok(())
    }

    pub(super) fn typed_bind(
        &mut self, b: &mut FunctionBuilder, state: &mut FnState, name: &str, init: &Expr,
    ) -> Result<(), String> {
        let plan = self.typed_plan.as_ref().ok_or(STATE)?;
        match state.typed_phase {
            Phase::InitCapture => {
                if plan.prior != Some(init.id) || !int32_literal(self.program, init) {
                    return Err(STATE.into());
                }
                let value = self.expr(b, state, init)?;
                if b.func.dfg.value_type(value) != types::I64 { return Err(STATE.into()); }
                let local = state.bind_typed(b, name, ClTy::I64, TypedTaskKind::Int32.value_type());
                b.def_var(local, value);
                state.typed_phase = Phase::Ready;
            }
            Phase::Ready => {
                if self.program.typed_task_launch(init) != Some(&plan.launch) { return Err(STATE.into()); }
                let ExprKind::Call { args, .. } = &init.kind else { return Err(STATE.into()) };
                let [_, capture] = args.as_slice() else { return Err(STATE.into()) };
                let (worker, sig) = self.funcs.get(&plan.launch.worker).ok_or(STATE)?;
                if sig.call_conv != self.call_conv || sig.params.len() != 1 || sig.returns.len() != 1
                    || sig.params[0].value_type != types::I64 || sig.returns[0].value_type != types::I64
                {
                    return Err(STATE.into());
                }
                let func = self.module.declare_func_in_func(*worker, b.func);
                let entry = b.ins().func_addr(types::I64, func);
                let raw = self.expr(b, state, capture)?;
                if b.func.dfg.value_type(raw) != types::I64 { return Err(STATE.into()); }
                let arg = b.ins().ireduce(types::I32, raw);
                let ticket = self.call_runtime(b, self.runtime.typed_submit, &[entry, arg]).ok_or(STATE)?;
                let ok = b.ins().icmp_imm_s(IntCC::NotEqual, ticket, 0);
                let denied = b.ins().iconst(types::I64, 7);
                self.typed_guard(b, ok, denied);
                state.typed_phase = Phase::Pending(ticket);
            }
            Phase::Pending(ticket) => {
                if self.program.typed_task_await(init) != Some(&plan.wait) { return Err(STATE.into()); }
                let ty = plan.wait.result.value_type();
                let packet = self.call_runtime(b, self.runtime.typed_observe, &[ticket]).ok_or(STATE)?;
                let shift = b.ins().iconst(types::I64, 32);
                let tag = b.ins().ushr(packet, shift);
                let completed = b.ins().icmp_imm_s(IntCC::Equal, tag, 1);
                self.typed_guard(b, completed, tag);
                let bits = b.ins().ireduce(types::I32, packet);
                let value = b.ins().sextend(types::I64, bits);
                let local = state.bind_typed(b, name, ClTy::I64, ty);
                b.def_var(local, value);
                state.typed_phase = Phase::Consumed;
            }
            _ => return Err(STATE.into()),
        }
        Ok(())
    }
}
