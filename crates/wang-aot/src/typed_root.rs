//! Sealed, one-shot Win64 FS image. The ticket never has a Wang ABI or local.
//! No generic Task lowering, object-cache hit, or hosted linker is legal here.
use super::*;
use wang_core::ir::{typed_task_leaf, CheckedTypedAwait, CheckedTypedLaunch, TypedTaskKind};

pub(super) const EXECUTOR: &str =
    "E_TYPED_TASK_EXECUTOR: expected fresh Win64 MSVC self-linked console source without plugins, pruning or cache";
const SHAPE: &str =
    "E_TYPED_TASK_CONTEXT: expected one global-free main with adjacent literal launch and await, optional Io.Println(result), and an int32 leaf";
const STATE: &str = "E_TYPED_TASK_STATE: inconsistent checked native task image";

pub(super) struct Plan {
    pub(super) launch: CheckedTypedLaunch,
    wait: CheckedTypedAwait,
}

#[derive(Default)]
pub(super) enum Phase {
    #[default]
    Outside,
    Ready,
    Pending(Value),
    Consumed,
}

impl Plan {
    pub(super) fn checked(p: &CheckedProject) -> Result<Self, String> {
        let key = p.main_key().ok_or(SHAPE)?;
        let main = p.functions.get(&key).ok_or(SHAPE)?;
        if !p.globals.is_empty() || main.key != key || main.module != p.entry
            || main.is_extern || main.is_async || main.dll.is_some() || main.ret != Type::Void
            || !main.annotations.is_empty() || !main.params.is_empty() || !main.type_params.is_empty()
            || main.generic_instance.is_some() || p.continuation(&key).is_some()
        {
            return Err(SHAPE.into());
        }
        let body = executable_body(p, main).map_err(|e| e.to_string())?.ok_or(SHAPE)?;
        let [first, next, rest @ ..] = body.instructions.as_ref() else { return Err(SHAPE.into()) };
        let Statement::Bind { name, init } = &first.op else { return Err(SHAPE.into()) };
        let Statement::Bind { name: result, init: observe } = &next.op else { return Err(SHAPE.into()) };
        let launch = p.typed_task_launch(init).ok_or(SHAPE)?;
        let wait = p.typed_task_await(observe).ok_or(SHAPE)?;
        let ExprKind::Await(local) = &observe.kind else { return Err(STATE.into()) };
        if launch.owner_entry != key || wait.owner_entry != key || launch.site != init.id
            || wait.site != observe.id || wait.launch != launch.site || wait.task_use != local.id
            || launch.result != TypedTaskKind::Int32 || wait.result != launch.result
            || !matches!(&local.kind, ExprKind::Ident(id) if id == name) || result == name
        {
            return Err(STATE.into());
        }
        let ExprKind::Call { args, .. } = &init.kind else { return Err(STATE.into()) };
        let [target, capture] = args.as_slice() else { return Err(STATE.into()) };
        let ids = [launch.site, target.id, capture.id, wait.site, wait.task_use];
        if ids.into_iter().collect::<HashSet<_>>().len() != ids.len() || capture.id != launch.capture {
            return Err(STATE.into());
        }
        // Exclude nested producers and indirect calls without evaluating a capture twice.
        let number = match &capture.kind {
            ExprKind::Int(n) => Some(*n),
            ExprKind::Unary { op: UnOp::Neg, expr } => match &expr.kind {
                ExprKind::Int(n) => n.checked_neg(),
                _ => None,
            },
            _ => None,
        };
        if number.and_then(|n| i32::try_from(n).ok()).is_none() { return Err(SHAPE.into()); }
        let worker = p.functions.get(&launch.worker).ok_or(STATE)?;
        if worker.key != launch.worker || worker.module != main.module || worker.key == key
            || worker.dll.is_some() || p.continuation(&worker.key).is_some()
            || !typed_task_leaf(p, worker, launch.result)
        {
            return Err(SHAPE.into());
        }
        match rest {
            [] => {}
            [last] => {
                let Statement::Evaluate(print) = &last.op else { return Err(SHAPE.into()) };
                let call = Call::lower(print, p.resolutions.get(print.id as usize).ok_or(STATE)?)
                    .ok_or(SHAPE)?;
                let (CallTarget::Builtin("Io.Println"), [arg]) = (call.target, call.arguments())
                    else { return Err(SHAPE.into()) };
                if !matches!(&arg.kind, ExprKind::Ident(id) if id == result)
                    || !matches!(p.resolutions.get(arg.id as usize), Some(Res::None))
                    || p.types.get(arg.id as usize) != Some(&launch.result.value_type())
                {
                    return Err(SHAPE.into());
                }
            }
            _ => return Err(SHAPE.into()),
        }
        Ok(Self { launch: launch.clone(), wait: wait.clone() })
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
