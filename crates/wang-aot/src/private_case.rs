//! Opt-in instrumentation for a *test instance* of the real Win64 compiler.
//! No environment flag, alternate launcher, or private import in normal images.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Hooks {
    pub(super) begin: RuntimeId,
    pub(super) end: RuntimeId,
    pub(super) handoff: Handoff,
}

#[derive(Clone, Copy)]
pub(super) enum Handoff {
    RawRollback(RuntimeId),
    ConsumeV1 { allocate: RuntimeId, disposition: RuntimeId },
}

impl AotCompiler<'_> {
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn enable_private_cases(&mut self, consume: bool) -> Result<(), String> {
        if !self.test_mode || !self.self_link_win64 || self.private_case.is_some() {
            return Err("private case probe requires a fresh self-linked Win64 test".into());
        }
        let begin = self.hosted_import("wang_probe_case_begin", &[], &[types::I32])?;
        let end = self.hosted_import("wang_probe_case_end", &[types::I32], &[types::I32])?;
        let handoff = if consume {
            Handoff::ConsumeV1 {
                allocate: self.hosted_import("wang_probe_case_ctx_v1", &[types::I64; 5], &[types::I64])?,
                disposition: self.hosted_import("wang_probe_case_run_v1", &[types::I64], &[types::I64])?,
            }
        } else {
            Handoff::RawRollback(self.hosted_import("wang_probe_case_rollback", &[types::I64], &[])?)
        };
        self.private_case = Some(Hooks { begin, end, handoff });
        Ok(())
    }

    pub(super) fn private_arc_context(&self) -> Option<RuntimeId> {
        match self.private_case?.handoff {
            Handoff::ConsumeV1 { allocate, .. } => Some(allocate),
            Handoff::RawRollback(_) => None,
        }
    }

    pub(super) fn private_arc_value(&self, expr: &Expr, ty: &Type) -> bool {
        if self.private_arc_context().is_none()
            || !matches!(ty, Type::Arc(t) if **t == Type::Int(wang_core::types::IntTy::I64))
        {
            return false;
        }
        match (&expr.kind, self.program.resolutions.get(expr.id as usize)) {
            (ExprKind::Ident(_), Some(Res::None)) => true,
            (ExprKind::Call { .. }, Some(Res::Builtin { name })) => name == "Arc.New",
            _ => false,
        }
    }

    pub(super) fn private_arc_stage(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        claim: Value,
    ) -> Result<(), String> {
        if self.private_arc_context().is_some() {
            // Only claims acquired on this prefix exist on a later operand exit.
            self.private_case_check_admission(builder, state, claim, None, "invalid case Arc capture")?;
            state.drops.push((claim, 222));
        }
        Ok(())
    }

    pub(super) fn private_case_guard(
        &mut self,
        builder: &mut FunctionBuilder,
        hook: RuntimeId,
        args: &[Value],
    ) {
        let stop = self.call_runtime(builder, hook, args).expect("case hook status");
        let failed = builder.ins().icmp_imm_s(IntCC::NotEqual, stop, 0);
        let abort = builder.create_block();
        let next = builder.create_block();
        builder.ins().brif(failed, abort, &[], next, &[]);
        builder.switch_to_block(abort);
        let one = builder.ins().iconst(types::I32, 1);
        builder.ins().return_(&[one]);
        builder.switch_to_block(next);
    }

    pub(super) fn private_case_check_spawn(
        &self,
        worker: &FnDef,
        launch: &TaskLaunch<'_>,
        args: &[Expr],
        state: &FnState,
        checked: Option<&ordinary_task::OrdinaryCapturePlan>,
    ) -> Result<(), String> {
        if self.private_arc_context().is_some() {
            if !(state.private_case_root || state.test_init_exit.is_some())
                || !matches!(launch, TaskLaunch::Ordinary(Some(_))) || checked.is_none()
                || !worker.params.iter().any(|(_, ty)| matches!(ty, Type::Arc(_)))
            {
                return Err("private case probe needs a checked ordinary root Arc invocation".into());
            }
            for (arg, (_, ty)) in args.iter().zip(&worker.params) {
                if matches!(ty, Type::Arc(_)) && !self.private_arc_value(arg, ty) {
                    return Err("private case probe needs a local Arc or direct Arc.New".into());
                }
            }
            return Ok(());
        }
        if !matches!(launch, TaskLaunch::Ordinary(_) | TaskLaunch::CheckedLeaf | TaskLaunch::Scoped)
            || worker.is_extern || worker.is_async || worker.ret != Type::Void
            || !worker.take_params.is_empty() || !worker.mutable_params.is_empty()
            || args.len() != worker.params.len()
        {
            return Err("private case probe requires ordinary tasks or direct scoped children".into());
        }
        // None from OrdinaryCapturePlan is not evidence of scalar ownership.
        for (arg, (_, ty)) in args.iter().zip(&worker.params) {
            let allowed = match ty {
                Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) => true,
                Type::Channel(payload) => matches!(payload.as_ref(), Type::Int(_)),
                _ => false,
            };
            if !allowed || &self.expr_type(arg.id)? != ty {
                return Err("private case probe requires non-owning captures".into());
            }
        }
        Ok(())
    }

    pub(super) fn private_case_check_admission(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &FnState,
        result: Value,
        rollback: Option<(RuntimeId, Value)>,
        reason: &str,
    ) -> Result<(), String> {
        let reject = builder.create_block();
        let accepted = builder.create_block();
        let missing = builder.ins().icmp_imm_s(IntCC::Equal, result, 0);
        builder.ins().brif(missing, reject, &[], accepted, &[]);
        builder.switch_to_block(reject);
        if let Some((hook, context)) = rollback {
            // No transfer on dispatch failure. A context is not a Wang string.
            self.call_runtime(builder, hook, &[context]);
        }
        self.emit_fail(builder, reason)?;
        let exit = state.cancel_block.or(state.test_init_exit).ok_or("missing case failure exit")?;
        self.cleanup(builder, state, 0);
        builder.ins().jump(exit, &[]);
        builder.switch_to_block(accepted);
        Ok(())
    }
}
