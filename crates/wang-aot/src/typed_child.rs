//! Ordinary-main only, private Win64 serial pair. This is deliberately not
//! a general async launcher or an enrollment mechanism for a native test case.
use super::*;
use wang_core::ir::{
    AsyncOutput, ContinuationPlan, ResumeEdge, ResumePc, ResumeSlot, TaskOutcomeCase,
    RESUME_PRODUCED_I32, TYPED_ASYNC_ENABLED,
};
use wang_core::types::IntTy;

mod serial;

const I32: Type = Type::Int(IntTy::I32);

pub(super) fn member(p: &CheckedProject, key: &str) -> bool {
    p.is_async_producer(key)
        || p.continuation(key)
            .is_some_and(|plan| plan.child_start.is_some() || plan.unit_await.is_some())
}

pub(super) fn check_target(p: &CheckedProject, direct_win64: bool) -> Result<(), String> {
    if !TYPED_ASYNC_ENABLED {
        return Err("private serial compiler and checked dialect disagree".into());
    }
    if !direct_win64 && p.functions.keys().any(|key| member(p, key)) {
        return Err("serial i32 requires ordinary self-linked Win64 main, without plugins".into());
    }
    Ok(())
}

pub(super) fn require_ordinary(p: &CheckedProject, key: &str) -> Result<(), String> {
    if member(p, key) {
        return Err("private typed target cannot use an ordinary call, task or Join".into());
    }
    Ok(())
}

impl AotCompiler<'_> {
    /// Refuse unsupported Unit, single-site and contradictory projections
    /// before ordinary codegen, including thunk-cache hits. A family bit is
    /// not enough: both sites have to identify the actual checked leaves.
    pub(super) fn check_serial_graphs(&self) -> Result<(), String> {
        let mut leaves = HashSet::new();
        for (key, f) in &self.program.functions {
            let Some(plan) = self.program.continuation(key) else {
                continue;
            };
            if plan.unit_await.is_some() {
                return Err("Unit continuations have no serial i32 lowering".into());
            }
            if plan.child_start.is_none() {
                continue;
            }
            if &f.key != key || self.program.is_async_producer(key) {
                return Err("inconsistent serial observer role".into());
            }
            self.serial_layout(f, plan)?;
            for site in &plan.sites {
                let child = plan.child_site(site.pc).ok_or("missing checked serial leaf")?;
                leaves.insert(child.target.as_str());
            }
        }
        for (key, f) in &self.program.functions {
            if self.program.is_async_producer(key)
                && (!leaves.contains(key.as_str()) || &f.key != key
                    || self.program.continuation(key).is_some())
            {
                return Err("typed producer is not an exclusive serial leaf".into());
            }
        }
        Ok(())
    }

    /// Exactly the compiler's ordinary checked root call. PC0 and PC1
    /// produce their own operands; neither of those calls goes through here.
    pub(super) fn emit_serial_call(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        source: &Expr,
        call: Call<'_>,
    ) -> Result<Value, String> {
        let CallTarget::Function { module, name, is_extern: false } = call.target else {
            return Err("serial start must name a checked free function".into());
        };
        let key = format!("m{module}::{name}");
        let p = self.program;
        let start = p.async_start(source.id).ok_or("missing checked serial start")?;
        if !state.serial_main || self.packets.is_some() || self.test_mode || !self.self_link_win64
            || start.target != key || start.result != AsyncOutput::Unit
            || self.expr_type(source.id)? != Type::Task
            || !matches!(&source.kind, ExprKind::Call { callee, .. }
                if matches!(&callee.kind, ExprKind::Ident(n) if n == name))
        {
            return Err("serial consumer requires a direct checked start in ordinary main".into());
        }
        self.require_builtin_module("Task", "serial i32 start")?;
        let worker = p.functions.get(&key).ok_or("missing serial observer")?;
        let plan = p.continuation(&key).ok_or("missing checked serial continuation")?;
        let layout = self.serial_layout(worker, plan)?;
        let args = call.arguments();
        if args.len() != worker.params.len() || args.len() != plan.slots.len() {
            return Err("serial capture count mismatch".into());
        }
        for (arg, (_, ty)) in args.iter().zip(&worker.params) {
            let actual = self.expr_type(arg.id)?;
            if actual != *ty && !(*ty == I32
                && matches!(actual, Type::LitInt(n) if i32::try_from(n).is_ok()))
            {
                return Err("serial capture type mismatch".into());
            }
            // Never reinterpret an arbitrary machine word as a Channel.
            if *ty != I32 && !matches!(&arg.kind, ExprKind::Ident(n)
                if state.lookup_type(n).as_ref() == Some(ty))
            {
                return Err("serial channel must be a checked local borrow".into());
            }
        }

        // serial_layout excludes every capture shape except i32 [, Channel<i32>].
        // Evaluate in source order exactly once, with no Arc or packet transfer.
        let zero = b.ins().iconst(types::I64, 0);
        let mut values = [zero; 2];
        for (slot, arg) in values.iter_mut().zip(args) {
            *slot = self.expr(b, state, arg)?;
            if b.func.dfg.value_type(*slot) != types::I64 {
                return Err("unexpected serial capture register".into());
            }
        }
        let task = self.emit_serial_start(b, &key, layout, values[0], values[1])?;
        let failed = b.ins().icmp_imm_s(IntCC::Equal, task, 0);
        let reject = b.create_block();
        let done = b.create_block();
        b.ins().brif(failed, reject, &[], done, &[]);
        b.switch_to_block(reject);
        self.emit_fail(b, "cannot register resumable Task")?;
        b.ins().trap(cranelift_codegen::ir::TrapCode::user(1).expect("valid trap code"));
        b.switch_to_block(done);
        Ok(task)
    }

    // Never narrow a malformed staged word into a plausible value.
    fn canonical_child_word(
        b: &mut FunctionBuilder,
        word: Value,
        ty: &Type,
    ) -> Result<Value, String> {
        if *ty == I32 {
            let signed = Self::normalize_number(b, word, &I32);
            Ok(b.ins().icmp(IntCC::Equal, signed, word))
        } else if *ty == Type::Bool {
            Ok(b.ins().icmp_imm_u(IntCC::UnsignedLessThanOrEqual, word, 1))
        } else {
            Err("unsupported child live register".into())
        }
    }
}
