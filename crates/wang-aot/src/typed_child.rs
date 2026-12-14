//! Native projection of one checked, scope-local signed child.
//! The private worker PC is never a Wang function value or a Task handle.
mod live;
mod serial;

use super::*;
use wang_core::ir::{
    AsyncOutput, ContinuationPlan, ResumeEdge, ResumePc, ResumeSlot, TaskOutcomeCase,
    RESUME_PRODUCED_I32, TYPED_ASYNC_ENABLED,
};
use wang_core::types::IntTy;

const I32: Type = Type::Int(IntTy::I32);

impl AotCompiler<'_> {
    // The last two spill lanes belong exclusively to the typed result.
    // Prefix locals never overlap these words, the mask, or the action.
    const CHILD_VALUE: i32 = Self::RESUME_MASK - 16;
    const CHILD_KIND: i32 = Self::RESUME_MASK - 8;

    pub(super) fn validate_child_plan(
        &self,
        f: &FnDef,
        plan: &ContinuationPlan,
    ) -> Result<(), String> {
        let Some(child) = &plan.child_start else {
            if self
                .program
                .continuation(&f.key)
                .is_some_and(|p| p.child_start.is_some())
            {
                return Err("missing checked child descriptor".into());
            }
            return Ok(());
        };
        let [site] = plan.sites.as_slice() else {
            return Err("typed child requires exactly one continuation".into());
        };
        let captures = match (f.params.as_slice(), plan.slots.as_slice()) {
            ([(_, input)], [ResumeSlot::Scalar]) => *input == I32,
            (
                [(_, input), (_, Type::Channel(inner))],
                [ResumeSlot::Scalar, ResumeSlot::Channel],
            ) => *input == I32 && **inner == I32,
            _ => false,
        };
        if !TYPED_ASYNC_ENABLED
            || child.live().len() > wang_core::ir::MAX_CHILD_SPILLS
            || !child.matches(self.program, f, plan)
            || plan.unit_await.is_some()
            || !captures
            || !f.is_async
            || f.ret != Type::Void
            || site.region != wang_core::ir::ResumeRegion::ROOT
            || plan.counted_loop.is_some()
            || plan.deadline_start.is_some()
            || site.pc != ResumePc::FIRST
            || !matches!(site.edge, ResumeEdge::Stop)
            || site.await_id != child.await_id
            || site.alternate_task.is_some()
            || site.incoming_mask != child.live_mask()
            || site.new_spill_mask != 0
            || site.writeback_mask != 0
            || site.outgoing_mask != child.live_mask()
            || plan.packed_targets() != RESUME_PRODUCED_I32
            || plan.packed_edges() != 0
        {
            return Err("invalid checked one-child continuation layout".into());
        }
        let body = executable_body(self.program, f)
            .map_err(|e| e.to_string())?
            .ok_or("missing typed child caller body")?;
        self.check_child_locals(child, plan, body)?;
        let arg = child
            .argument(body)
            .ok_or("typed child operand identity mismatch")?;
        let start_op = body
            .instructions
            .get(child.ordinal())
            .ok_or("typed child start outside body")?;
        let Statement::Bind {
            name: binding,
            init,
        } = &start_op.op
        else {
            return Err("typed child requires a local binding".into());
        };
        let call = self.call_plan(init)?;
        if binding != &child.binding
            || init.id != child.producer
            || !matches!(call.arguments(), [operand] if operand.id == arg.id)
        {
            return Err("typed child start/argument mismatch".into());
        }
        let CallTarget::Function {
            module,
            name,
            is_extern: false,
        } = call.target
        else {
            return Err("typed child requires a checked function".into());
        };
        let start = self
            .program
            .async_start(init.id)
            .ok_or("missing typed child start")?;
        let leaf = self
            .program
            .functions
            .get(&child.target)
            .ok_or("missing typed child producer")?;
        if child.target != format!("m{module}::{name}")
            || start.target != child.target
            || start.result != AsyncOutput::Int32
            || self.expr_type(arg.id)? != I32
            || !self.program.is_async_producer(&leaf.key)
            || !leaf.is_async
            || !matches!(leaf.params.as_slice(), [(_, t)] if *t == I32)
            || leaf.ret != I32
            || leaf.is_extern
            || leaf.generic_instance.is_some()
            || !self.program.may_unwind_fallible_task(&leaf.key)
            || !self.program.may_unwind_fallible_task(&f.key)
        {
            return Err("typed child producer identity or signature mismatch".into());
        }
        Ok(())
    }

    pub(super) fn emit_child_start(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        f: &FnDef,
        plan: &ContinuationPlan,
        raw: Value,
    ) -> Result<(), String> {
        let body = executable_body(self.program, f)
            .map_err(|e| e.to_string())?
            .ok_or("missing checked child start body")?;
        let child = plan
            .child_start
            .as_ref()
            .filter(|child| child.matches(self.program, f, plan))
            .ok_or("unverified typed child start")?;
        let prefix = child.prefix(body).ok_or("missing checked child prefix")?;
        let arg = child
            .argument(body)
            .ok_or("missing checked child argument")?;
        // PC0 owns these locals. Never re-run them at PC1, evaluate the call
        // synchronously, or publish a launch before its last operand succeeds.
        for instruction in prefix {
            state.temps.clear();
            self.emit_cancel_check(b, state)?;
            self.compile_stmt(b, state, &instruction.op)?;
            if is_terminated(b) {
                return Err("unexpected transfer in checked child prefix".into());
            }
        }
        state.temps.clear();
        self.emit_cancel_check(b, state)?;
        let value = self.expr(b, state, arg)?;
        if b.func.dfg.value_type(value) != types::I64 {
            return Err("bad typed child argument register".into());
        }
        self.save_child_locals(b, state, raw, child, value)?;
        let start = b.ins().iconst(types::I64, 1);
        b.ins()
            .store(MemFlagsData::trusted(), start, raw, Self::RESUME_ACTION);
        self.cleanup(b, state, 0);
        Ok(())
    }

    // Only a producer dispatched on its own task record may enter this arm.
    // Its checked function returns through its normal cleanup edges. Never
    // stage the typed placeholder of a failed or cancelled producer.
    pub(super) fn emit_child_worker(
        &mut self,
        b: &mut FunctionBuilder,
        target: &str,
        pc: Value,
        raw: Value,
        finish: Block,
    ) -> Result<(), String> {
        let worker = b.create_block();
        let observer = b.create_block();
        let is_worker = b.ins().icmp_imm_s(IntCC::Equal, pc, -1);
        b.ins().brif(is_worker, worker, &[], observer, &[]);
        b.switch_to_block(worker);
        let arg = Self::read_resume_slot(b, raw, 0, ClTy::I64)?;
        let (id, _) = self
            .funcs
            .get(target)
            .ok_or("typed producer is not compiled")?;
        let callee = self.module.declare_func_in_func(*id, b.func);
        let call = b.ins().call(callee, &[arg]);
        let value = b
            .inst_results(call)
            .first()
            .copied()
            .ok_or("missing producer value")?;
        if b.func.dfg.value_type(value) != types::I64 {
            return Err("invalid signed producer register".into());
        }
        let failed = self
            .call_runtime(b, self.runtime.task_failure_pending, &[])
            .ok_or("missing worker failure state")?;
        let cancelled = self
            .call_runtime(b, self.runtime.cancel_check, &[])
            .ok_or("missing worker cancellation state")?;
        let reject = b.ins().bor(failed, cancelled);
        let stage = b.create_block();
        b.ins().brif(reject, finish, &[], stage, &[]);
        b.switch_to_block(stage);
        b.ins()
            .store(MemFlagsData::trusted(), value, raw, Self::CHILD_VALUE);
        let done = b.ins().iconst(types::I64, 1);
        b.ins().return_(&[done]);
        b.switch_to_block(observer);
        Ok(())
    }

    pub(super) fn bind_child_delivery(
        &self,
        b: &mut FunctionBuilder,
        f: &FnDef,
        plan: &ContinuationPlan,
        body: &Body,
        raw: Value,
        invalid_exit: Block,
    ) -> Result<(u32, u32, Value), String> {
        let child = plan
            .child_start
            .as_ref()
            .ok_or("missing typed child descriptor")?;
        let [site] = plan.sites.as_slice() else {
            return Err("ambiguous typed child delivery".into());
        };
        if !child.matches(self.program, f, plan) || site.await_id != child.await_id {
            return Err("unverified typed child delivery".into());
        }
        let [wait, project, ..] = site
            .instructions(body)
            .ok_or("missing checked child site")?
        else {
            return Err("missing checked child projection".into());
        };
        let Statement::Bind {
            name: outcome,
            init,
        } = &wait.op
        else {
            return Err("child result requires a binding".into());
        };
        let Statement::Bind { init: matched, .. } = &project.op else {
            return Err("child projection requires a binding".into());
        };
        if matched.id != child.match_id()
            || !MatchPlan::checked(matched, &self.program.resolutions).is_some_and(|proof| {
                proof.subject.id == child.subject_id()
                    && matches!(&proof.subject.kind, ExprKind::Ident(name) if name == outcome)
            })
        {
            return Err("typed child match/subject mismatch".into());
        }
        let ExprKind::Await(inner) = &init.kind else {
            return Err("child result requires a checked await".into());
        };
        let ready = TaskOutcomeCase::Ready.descriptor(f.module);
        if init.id != child.await_id
            || inner.id != child.await_operand()
            || !matches!(&inner.kind, ExprKind::Ident(name) if name == &child.binding)
            || !matches!(self.expr_type(init.id)?, Type::PayloadEnum(key) if key == ready.enum_key())
            || self.expr_type(inner.id)? != Type::Task
        {
            return Err("typed child await/binding mismatch".into());
        }
        let kind = b
            .ins()
            .load(types::I64, MemFlagsData::trusted(), raw, Self::CHILD_KIND);
        let payload = b
            .ins()
            .load(types::I64, MemFlagsData::trusted(), raw, Self::CHILD_VALUE);
        // Private frame kinds are deliberately not the language's enum tags.
        let success = b.ins().icmp_imm_s(IntCC::Equal, kind, 1);
        let cancelled = b.ins().icmp_imm_s(IntCC::Equal, kind, 2);
        let failed = b.ins().icmp_imm_s(IntCC::Equal, kind, 3);
        let normalized = Self::normalize_number(b, payload, &I32);
        let valid_value = b.ins().icmp(IntCC::Equal, normalized, payload);
        let valid_ready = b.ins().band(success, valid_value);
        let empty = b.ins().icmp_imm_s(IntCC::Equal, payload, 0);
        let unit = b.ins().bor(cancelled, failed);
        let valid_unit = b.ins().band(unit, empty);
        let valid = b.ins().bor(valid_ready, valid_unit);
        let project = b.create_block();
        let reject = b.create_block();
        b.ins().brif(valid, project, &[], reject, &[]);
        b.switch_to_block(reject);
        let rejected = b.ins().iconst(types::I64, -1);
        b.ins()
            .store(MemFlagsData::trusted(), rejected, raw, Self::RESUME_ACTION);
        b.ins().jump(invalid_exit, &[]);
        b.switch_to_block(project);
        let ready_tag = b.ins().iconst(types::I64, ready.tag_word() as i64);
        let bits = b.ins().band_imm_u(payload, ready.lane().mask() as i64);
        let value = b.ins().bor(ready_tag, bits);
        let cancelled_tag = b.ins().iconst(
            types::I64,
            TaskOutcomeCase::Cancelled.descriptor(f.module).tag_word() as i64,
        );
        let failed_tag = b.ins().iconst(
            types::I64,
            TaskOutcomeCase::Failed.descriptor(f.module).tag_word() as i64,
        );
        let status = b.ins().select(cancelled, cancelled_tag, failed_tag);
        Ok((
            child.await_id,
            inner.id,
            b.ins().select(success, value, status),
        ))
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn child_plan_rejects_substituted_producer_binding_and_site() {
    assert!(TYPED_ASYNC_ENABLED, "requires the isolated typed compiler");
    let build = crate::tests::in_memory_build(
        r#"
        async fn score(n: int32) -> int32 { return n; }
        async fn consume(n: int32) {
            let child = score(n);
            let outcome = await child;
            let result: int32 = match (outcome) {
                TaskOutcome.Ready(value) => value,
                TaskOutcome.Cancelled() => -1,
                TaskOutcome.Failed() => -2
            };
            Io.Println(result);
        }
        fn main() { let job = consume(7); job.Join(); }
    "#,
    );
    let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let caller = &compiler.program.functions["m0::consume"];
    let checked = compiler.program.continuation(&caller.key).unwrap();
    compiler.validate_child_plan(caller, checked).unwrap();

    let mut wrong = checked.clone();
    wrong.child_start.as_mut().unwrap().target = caller.key.clone();
    assert!(compiler.validate_child_plan(caller, &wrong).is_err());
    let mut wrong = checked.clone();
    wrong
        .child_start
        .as_mut()
        .unwrap()
        .binding
        .push_str("_other");
    assert!(compiler.validate_child_plan(caller, &wrong).is_err());
    let mut wrong = checked.clone();
    wrong.sites.first_mut().unwrap().await_id = wrong.child_start.as_ref().unwrap().producer;
    assert!(compiler.validate_child_plan(caller, &wrong).is_err());
    let mut wrong = checked.clone();
    wrong.sites.first_mut().unwrap().incoming_mask = 1;
    assert!(compiler.validate_child_plan(caller, &wrong).is_err());
}
