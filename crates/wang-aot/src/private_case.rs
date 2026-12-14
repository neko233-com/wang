//! Opt-in instrumentation for a *test instance* of the real Win64 compiler.
//! No environment flag, alternate launcher, or private import in normal images.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Hooks {
    pub(super) begin: RuntimeId,
    pub(super) end: RuntimeId,
    pub(super) rollback: RuntimeId,
}

impl AotCompiler<'_> {
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn enable_private_cases(&mut self) -> Result<(), String> {
        if !self.test_mode || !self.self_link_win64 || self.private_case.is_some() {
            return Err("private case probe requires a fresh self-linked Win64 test".into());
        }
        let begin = self.hosted_import("wang_probe_case_begin", &[], &[types::I32])?;
        let end = self.hosted_import("wang_probe_case_end", &[types::I32], &[types::I32])?;
        let rollback = self.hosted_import("wang_probe_case_rollback", &[types::I64], &[])?;
        self.private_case = Some(Hooks { begin, end, rollback });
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
    ) -> Result<(), String> {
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
    ) -> Result<(), String> {
        let reject = builder.create_block();
        let accepted = builder.create_block();
        let missing = builder.ins().icmp_imm_s(IntCC::Equal, result, 0);
        builder.ins().brif(missing, reject, &[], accepted, &[]);
        builder.switch_to_block(reject);
        if let Some((hook, context)) = rollback {
            // No transfer on dispatch failure. A context is not a Wang string.
            self.call_runtime(builder, hook, &[context]);
            self.emit_fail(builder, "case task dispatch rejected")?;
        } else {
            self.emit_fail(builder, "case task context unavailable")?;
        }
        let exit = state.cancel_block.or(state.test_init_exit).ok_or("missing case failure exit")?;
        self.cleanup(builder, state, 0);
        builder.ins().jump(exit, &[]);
        builder.switch_to_block(accepted);
        Ok(())
    }
}
