//! Low scalar words of one produced-child observer. No pointer, owner,
//! terminal payload, or mutable accumulator is represented here.
use super::*;
use wang_core::ir::{ChildStart, ResumeRegion, MAX_CHILD_SPILLS, RESUME_SLOTS, RESUME_SPILLS};

const _: () = assert!(MAX_CHILD_SPILLS + 2 == RESUME_SPILLS);

fn offset(slot: usize) -> i32 {
    debug_assert!(slot < MAX_CHILD_SPILLS);
    ((RESUME_SLOTS + slot) * 8) as i32
}

impl AotCompiler<'_> {
    pub(super) fn check_child_locals(
        &self,
        child: &ChildStart,
        plan: &ContinuationPlan,
        body: &Body,
    ) -> Result<(), String> {
        let prefix = child.prefix(body).ok_or("missing typed child prefix")?;
        let saved = child.live();
        if saved.len() > MAX_CHILD_SPILLS
            || plan.spills.len() != saved.len()
            || child.live_mask() != (1i64 << saved.len()) - 1
            || saved
                .iter()
                .zip(saved.iter().skip(1))
                .any(|(earlier, later)| earlier.ordinal >= later.ordinal)
        {
            return Err("invalid typed child live layout".into());
        }
        for (local, spill) in saved.iter().zip(&plan.spills) {
            let op = prefix
                .get(local.ordinal)
                .ok_or("typed child local outside prefix")?;
            let Statement::Bind { name, init } = &op.op else {
                return Err("missing typed child local".into());
            };
            let actual = self.expr_type(init.id)?;
            let scalar = actual == local.ty
                || (local.ty == I32
                    && matches!(actual, Type::LitInt(n) if i32::try_from(n).is_ok()));
            if init.id != local.init
                || name != &local.binding
                || !scalar
                || (local.ty != I32 && local.ty != Type::Bool)
                || spill.ty != local.ty
                || spill.binding != local.binding
                || spill.region != ResumeRegion::ROOT
                || spill.mutable
            {
                return Err("typed child local identity or type mismatch".into());
            }
        }
        Ok(())
    }

    // Compare the full transport word before any narrowing. In particular,
    // 0xffff_ffff is not the sign-extended representation of -1.
    pub(super) fn canonical_child_word(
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

    fn guard_child_words(b: &mut FunctionBuilder, raw: Value, valid: Value, exit: Block) {
        let enter = b.create_block();
        let reject = b.create_block();
        b.ins().brif(valid, enter, &[], reject, &[]);
        b.switch_to_block(reject);
        let refusal = b.ins().iconst(types::I64, -1);
        b.ins()
            .store(MemFlagsData::trusted(), refusal, raw, Self::RESUME_ACTION);
        b.ins().jump(exit, &[]);
        b.switch_to_block(enter);
    }

    pub(super) fn save_child_locals(
        &self,
        b: &mut FunctionBuilder,
        state: &FnState,
        raw: Value,
        child: &ChildStart,
        argument: Value,
    ) -> Result<(), String> {
        let mut valid = Self::canonical_child_word(b, argument, &I32)?;
        let mut words = Vec::with_capacity(child.live().len());
        for local in child.live() {
            let var = state
                .lookup(&local.binding)
                .ok_or("missing live prefix register")?;
            if state.lookup_type(&local.binding) != Some(self.expr_type(local.init)?) {
                return Err("substituted live prefix register".into());
            }
            let value = b.use_var(var);
            let expected = cl_type(&local.ty)?.ok_or("void child spill")?;
            if b.func.dfg.value_type(value) != expected.ir() {
                return Err("invalid live prefix register width".into());
            }
            let word = Self::resume_bits(b, value)?;
            let canonical = Self::canonical_child_word(b, word, &local.ty)?;
            valid = b.ins().band(valid, canonical);
            words.push(word);
        }
        let exit = state.cancel_block.ok_or("missing typed child error exit")?;
        Self::guard_child_words(b, raw, valid, exit);
        // Only materialized SSA values reach this point. The existing action
        // is published last by PC0, after the entire payload and mask.
        for (slot, word) in words.into_iter().enumerate() {
            b.ins()
                .store(MemFlagsData::trusted(), word, raw, offset(slot));
        }
        b.ins()
            .store(MemFlagsData::trusted(), argument, raw, Self::CHILD_VALUE);
        let mask = b.ins().iconst(types::I64, child.live_mask());
        b.ins()
            .store(MemFlagsData::trusted(), mask, raw, Self::RESUME_MASK);
        Ok(())
    }

    pub(crate) fn read_child_locals(
        b: &mut FunctionBuilder,
        raw: Value,
        child: &ChildStart,
        exit: Block,
    ) -> Result<Vec<Value>, String> {
        let mask = b
            .ins()
            .load(types::I64, MemFlagsData::trusted(), raw, Self::RESUME_MASK);
        let mut valid = b.ins().icmp_imm_s(IntCC::Equal, mask, child.live_mask());
        let mut words = Vec::with_capacity(child.live().len());
        for slot in 0..MAX_CHILD_SPILLS {
            let word = b
                .ins()
                .load(types::I64, MemFlagsData::trusted(), raw, offset(slot));
            let canonical = if let Some(local) = child.live().get(slot) {
                words.push(word);
                Self::canonical_child_word(b, word, &local.ty)?
            } else {
                // The scheduler zeroes a new frame. Only the declared low
                // prefix and the two dedicated result words may be written.
                b.ins().icmp_imm_s(IntCC::Equal, word, 0)
            };
            valid = b.ins().band(valid, canonical);
        }
        Self::guard_child_words(b, raw, valid, exit);
        for (word, local) in words.iter_mut().zip(child.live()) {
            if local.ty == Type::Bool {
                *word = b.ins().ireduce(types::I8, *word);
            }
        }
        Ok(words)
    }

    // Control 2 is release-only, not a resume PC. It also runs on cancelled
    // and rejected frames. Never clear the producer's own (-1) frame.
    pub(crate) fn clear_child_locals(
        b: &mut FunctionBuilder,
        raw: Value,
        pc: Value,
        child: &ChildStart,
    ) {
        if child.live().is_empty() {
            return;
        }
        let owned = b.ins().icmp_imm_u(IntCC::UnsignedLessThanOrEqual, pc, 1);
        let clear = b.create_block();
        let finish = b.create_block();
        b.ins().brif(owned, clear, &[], finish, &[]);
        b.switch_to_block(clear);
        let zero = b.ins().iconst(types::I64, 0);
        for slot in 0..child.live().len() {
            b.ins()
                .store(MemFlagsData::trusted(), zero, raw, offset(slot));
        }
        b.ins()
            .store(MemFlagsData::trusted(), zero, raw, Self::RESUME_MASK);
        b.ins().jump(finish, &[]);
        b.switch_to_block(finish);
    }
}
