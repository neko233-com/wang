//! Native lowering for the bounded checked scalar task frame. The current
//! typed native dispatcher does not call this: activating it still requires
//! the original physical owner and separately qualified retirement runtime.

use super::*;

use wang_core::driver::FreestandingWin64Source;
use wang_core::ir::{
    CheckedScalarContinuation, CheckedScalarShape, ScalarContinuationBinding,
    ScalarContinuationCondition, ScalarContinuationExit, ScalarContinuationExpr,
    ScalarContinuationOp, ScalarContinuationRegion,
};

const LIMIT: usize = CheckedScalarShape::SLOT_CAPACITY;
const INVALID: &str = "E_TYPED_TASK_STATE: invalid native scalar continuation";
type Slots = [Option<Value>; LIMIT];

/// Compiler-owned mapping from checked sparse slots to compact Int32 words.
/// The result is independent of the spill words and has no input word.
pub(super) struct Layout {
    await_pc: usize,
    resume_pc: usize,
    result: usize,
    live: [usize; LIMIT],
    words: usize,
}

impl Layout {
    fn checked(shape: &CheckedScalarShape) -> Option<Self> {
        let result = shape.result_slot();
        if result >= LIMIT || shape.await_pc().checked_add(1)? != shape.resume_pc() {
            return None;
        }
        let mut live = [0; LIMIT];
        let mut words = 0;
        for slot in shape.live_slots() {
            if slot >= result || (words != 0 && live[words - 1] >= slot) { return None; }
            *live.get_mut(words)? = slot;
            words += 1;
        }
        if words == 0 { return None; }
        Some(Self { await_pc: shape.await_pc(), resume_pc: shape.resume_pc(), result, live, words })
    }

    pub(super) fn await_pc(&self) -> usize { self.await_pc }
    pub(super) fn resume_pc(&self) -> usize { self.resume_pc }
    pub(super) fn result_slot(&self) -> usize { self.result }
    pub(super) fn word_slots(&self) -> &[usize] { &self.live[..self.words] }
}

/// This only binds immutable lowering inputs. It does not admit a worker,
/// grant an entry point, issue a ticket, or authorize a runtime import.
pub(super) struct NativeScalarFrame<'a> {
    proof: CheckedScalarContinuation<'a>,
    layout: Layout,
}

impl<'a> NativeScalarFrame<'a> {
    pub(super) fn from_source(build: &'a Build, source: &FreestandingWin64Source) -> Option<Self> {
        if !std::ptr::eq(build, source.build()) || !is_win64_msvc(&Triple::host())
            || !build.pruned_modules.is_empty() || !build.program.uses_typed_tasks()
        {
            return None;
        }
        let project = build.program.as_ref();
        let main = project.functions.get(&project.main_key()?)?;
        let proof = CheckedScalarContinuation::checked(project, main)?;
        if !proof.handoff().matches_generation(project) { return None; }
        let layout = Layout::checked(proof.shape())?;
        Some(Self { proof, layout })
    }

    pub(super) fn layout(&self) -> &Layout { &self.layout }
    pub(super) fn proof(&self) -> &CheckedScalarContinuation<'a> { &self.proof }

    /// Compute only the pure prefix, in checked order, retaining only the
    /// packed live words. No call, storage address, runtime, or ticket.
    pub(super) fn emit_live_words(&self, b: &mut FunctionBuilder) -> Result<Vec<Value>, String> {
        let mut slots = [None; LIMIT];
        bindings(b, self.proof.shape().prefix(), &mut slots)?;
        self.layout.word_slots().iter().map(|&slot| read(&slots, slot)).collect()
    }

    /// Emit a fresh resume body. The future owning caller must authenticate
    /// the original retirement packet before supplying its signed result.
    /// Neither this method nor the frame accepts a raw readiness token.
    pub(super) fn emit_returning_suffix(
        &self, b: &mut FunctionBuilder, resume_pc: usize, live: &[Value], result: Value,
    ) -> Result<(), String> {
        if resume_pc != self.layout.resume_pc || live.len() != self.layout.words
            || b.func.signature.returns.as_slice() != [AbiParam::new(types::I32)]
            || b.func.dfg.value_type(result) != types::I32
            || live.iter().any(|&value| b.func.dfg.value_type(value) != types::I32)
        {
            return Err(INVALID.into());
        }
        let mut slots = [None; LIMIT];
        for (&slot, &word) in self.layout.word_slots().iter().zip(live) {
            put(&mut slots, slot, word)?;
        }
        put(&mut slots, self.layout.result, result)?;
        region(b, self.proof.shape().suffix(), slots)
    }
}

fn read(slots: &Slots, slot: usize) -> Result<Value, String> {
    slots.get(slot).copied().flatten().ok_or_else(|| INVALID.into())
}

fn put(slots: &mut Slots, slot: usize, value: Value) -> Result<(), String> {
    let target = slots.get_mut(slot).ok_or(INVALID)?;
    if target.is_some() { return Err(INVALID.into()); }
    *target = Some(value);
    Ok(())
}

fn scalar(b: &mut FunctionBuilder, expr: &ScalarContinuationExpr, slots: &Slots) -> Result<Value, String> {
    Ok(match expr.operation() {
        ScalarContinuationOp::Literal(n) => b.ins().iconst(types::I32, i64::from(*n)),
        ScalarContinuationOp::Read(slot) => read(slots, *slot)?,
        ScalarContinuationOp::Arithmetic(op, left, right) => {
            let left = scalar(b, left, slots)?;
            let right = scalar(b, right, slots)?;
            // I32 register arithmetic itself wraps before any enclosing
            // operation, regardless of the freestanding leaf's I64 carrier.
            match op {
                BinOp::Add => b.ins().iadd(left, right),
                BinOp::Sub => b.ins().isub(left, right),
                BinOp::Mul => b.ins().imul(left, right),
                _ => return Err(INVALID.into()),
            }
        }
    })
}

fn condition(
    b: &mut FunctionBuilder, tested: &ScalarContinuationCondition, slots: &Slots,
) -> Result<Value, String> {
    Ok(match tested {
        ScalarContinuationCondition::Literal(_, value) => b.ins().iconst(types::I8, i64::from(*value)),
        ScalarContinuationCondition::Compare(_, op, left, right) => {
            let left = scalar(b, left, slots)?;
            let right = scalar(b, right, slots)?;
            let flags = match op {
                BinOp::Eq => IntCC::Equal,
                BinOp::Ne => IntCC::NotEqual,
                BinOp::Lt => IntCC::SignedLessThan,
                BinOp::Le => IntCC::SignedLessThanOrEqual,
                BinOp::Gt => IntCC::SignedGreaterThan,
                BinOp::Ge => IntCC::SignedGreaterThanOrEqual,
                _ => return Err(INVALID.into()),
            };
            b.ins().icmp(flags, left, right)
        }
    })
}

fn bindings(b: &mut FunctionBuilder, bindings: &[ScalarContinuationBinding], slots: &mut Slots) -> Result<(), String> {
    for binding in bindings {
        let value = scalar(b, binding.init(), slots)?;
        put(slots, binding.slot(), value)?;
    }
    Ok(())
}

fn region(b: &mut FunctionBuilder, source: &ScalarContinuationRegion, mut slots: Slots) -> Result<(), String> {
    bindings(b, source.bindings(), &mut slots)?;
    match source.terminal() {
        ScalarContinuationExit::Return(value) => {
            let value = scalar(b, value, &slots)?;
            b.ins().return_(&[value]);
        }
        ScalarContinuationExit::Branch { condition: guard, yes, no } => {
            let tested = condition(b, guard, &slots)?;
            let yes_block = b.create_block();
            let no_block = b.create_block();
            b.ins().brif(tested, yes_block, &[], no_block, &[]);
            b.switch_to_block(yes_block);
            region(b, yes, slots)?;
            b.switch_to_block(no_block);
            region(b, no, slots)?;
        }
    }
    Ok(())
}
