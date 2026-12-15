//! A checked packed list has a stable private header. Only the owner enters
//! the cleanup stack: aliases share its identity, never a cached data pointer.
use super::*;
use cranelift_codegen::ir::TrapCode;
use wang_core::ir::{PackedBinding, PackedCall, PackedF32, PackedLoan, PackedOp, PackedPlace,
    PackedSpanBinding, PackedSpanCall, PACKED_CAP_ERROR, PACKED_ROW_ERROR};

#[derive(Clone, Copy)]
pub(super) struct Loan {
    identity: PackedLoan,
    start: Value,
    count: Value,
}

// Share the existing Math.Float32{To,From}Bits numeric contract, not the raw
// Bytes convention. In particular, both zero signs pass through unchanged.
fn canonical_bits(builder: &mut FunctionBuilder, bits: Value) -> Value {
    let magnitude = builder.ins().band_imm_s(bits, 0x7fff_ffff);
    let nan = builder.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, magnitude, 0x7f80_0000);
    let quiet = builder.ins().iconst(types::I32, 0x7fc0_0000);
    builder.ins().select(nan, quiet, bits)
}

pub(super) fn pack_f32(builder: &mut FunctionBuilder, value: Value) -> Value {
    let single = builder.ins().fdemote(types::F32, value);
    let bits = builder.ins().bitcast(types::I32, MemFlagsData::new(), single);
    canonical_bits(builder, bits)
}

pub(super) fn unpack_f32(builder: &mut FunctionBuilder, bits: Value) -> Value {
    let bits = canonical_bits(builder, bits);
    let single = builder.ins().bitcast(types::F32, MemFlagsData::new(), bits);
    builder.ins().fpromote(types::F64, single)
}

fn owner_handle(state: &FnState, place: PackedPlace) -> Result<Value, String> {
    state.drops.iter().find_map(|entry| match *entry {
        Cleanup::PackedList { owner, handle } if owner == place => Some(handle),
        _ => None,
    }).ok_or_else(|| "missing checked packed list owner".into())
}

// Only called for an already bounded capacity or index.
fn storage_size(builder: &mut FunctionBuilder, n: Value) -> Value {
    let width = builder.ins().iconst(types::I64, PackedF32::WIDTH);
    let bytes = builder.ins().imul(n, width);
    builder.ins().iadd_imm_s(bytes, PackedF32::HEADER)
}

fn lane_address(builder: &mut FunctionBuilder, data: Value, index: Value) -> Value {
    let offset = storage_size(builder, index);
    builder.ins().iadd(data, offset)
}

// Storage/header validation is complete before entering this emission.
// Prove the entire active view fits in the backing logical length, which
// then proves both subranges without forming unchecked absolute addresses.
fn copy_within_words(
    b: &mut FunctionBuilder, data: Value, len: Value, view_start: Value,
    view_count: Value, dst: Value, src: Value, count: Value,
) -> Value {
    let extent = b.create_block();
    let starts = b.create_block();
    let widths = b.create_block();
    let valid = b.create_block();
    let setup = b.create_block();
    let head = b.create_block();
    let word = b.create_block();
    let done = b.create_block();
    b.append_block_param(head, types::I64);
    b.append_block_param(done, types::I8);
    let no = b.ins().iconst(types::I8, 0);
    let yes = b.ins().iconst(types::I8, 1);
    let base_fits = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, view_start, len);
    b.ins().brif(base_fits, extent, &[], done, &[BlockArg::Value(no)]);

    b.switch_to_block(extent);
    let remaining = b.ins().isub(len, view_start);
    let view_fits = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, view_count, remaining);
    b.ins().brif(view_fits, starts, &[], done, &[BlockArg::Value(no)]);

    b.switch_to_block(starts);
    let d = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, dst, view_count);
    let s = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, src, view_count);
    let both = b.ins().band(d, s);
    b.ins().brif(both, widths, &[], done, &[BlockArg::Value(no)]);

    b.switch_to_block(widths);
    let d = b.ins().isub(view_count, dst);
    let s = b.ins().isub(view_count, src);
    let d = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, count, d);
    let s = b.ins().icmp(IntCC::UnsignedLessThanOrEqual, count, s);
    let both = b.ins().band(d, s);
    b.ins().brif(both, valid, &[], done, &[BlockArg::Value(no)]);

    b.switch_to_block(valid);
    let zero = b.ins().icmp_imm_s(IntCC::Equal, count, 0);
    let same = b.ins().icmp(IntCC::Equal, dst, src);
    let untouched = b.ins().bor(zero, same);
    b.ins().brif(untouched, done, &[BlockArg::Value(yes)], setup, &[]);

    b.switch_to_block(setup);
    // src + count is now bounded by view_count. A rightward overlap must
    // read high words first. Every other case can copy forward.
    let src_end = b.ins().iadd(src, count);
    let rightward = b.ins().icmp(IntCC::UnsignedGreaterThan, dst, src);
    let overlap = b.ins().icmp(IntCC::UnsignedLessThan, dst, src_end);
    let reverse = b.ins().band(rightward, overlap);
    let last = b.ins().iadd_imm_s(count, -1);
    let from = b.ins().iadd(view_start, src);
    let to = b.ins().iadd(view_start, dst);
    let zero = b.ins().iconst(types::I64, 0);
    b.ins().jump(head, &[BlockArg::Value(zero)]);

    b.switch_to_block(head);
    let i = b.block_params(head)[0];
    let more = b.ins().icmp(IntCC::UnsignedLessThan, i, count);
    b.ins().brif(more, word, &[], done, &[BlockArg::Value(yes)]);

    b.switch_to_block(word);
    let rev_i = b.ins().isub(last, i);
    let i_at = b.ins().select(reverse, rev_i, i);
    let src_index = b.ins().iadd(from, i_at);
    let dst_index = b.ins().iadd(to, i_at);
    let from = lane_address(b, data, src_index);
    let to = lane_address(b, data, dst_index);
    let bits = b.ins().load(types::I32, MemFlagsData::new(), from, 0);
    b.ins().store(MemFlagsData::new(), bits, to, 0);
    let next = b.ins().iadd_imm_s(i, 1);
    b.ins().jump(head, &[BlockArg::Value(next)]);

    b.switch_to_block(done);
    b.block_params(done)[0]
}

impl AotCompiler<'_> {
    fn packed_guard(
        &mut self, builder: &mut FunctionBuilder, state: &FnState, invalid: Value, message: &str,
    ) -> Result<(), String> {
        let fail = builder.create_block();
        let valid = builder.create_block();
        builder.ins().brif(invalid, fail, &[], valid, &[]);
        builder.switch_to_block(fail);
        self.emit_fail(builder, message)?;
        self.emit_test_failure_check(builder, state)?;
        builder.ins().trap(TrapCode::user(1).expect("valid trap code"));
        builder.switch_to_block(valid);
        Ok(())
    }

    pub(super) fn bind_packed_list(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState, plan: PackedBinding<'_>,
    ) -> Result<(), String> {
        if state.fallible_task_frame || !targets::is_win64_msvc(self.module.isa().triple()) {
            return Err("packed float32 lists require a checked synchronous Win64 frame".into());
        }
        match plan {
            PackedBinding::Alias { owner } => {
                owner_handle(state, owner)?;
            }
            PackedBinding::Allocate { owner, capacity } => {
                let active = state.drops.iter().filter(|entry| matches!(entry, Cleanup::PackedList { .. })).count();
                if active != owner.slot() {
                    return Err("packed owners must be created in checked declaration order".into());
                }
                self.require_builtin_module("List", "List.NewPackedFloat32")?;
                self.require_builtin_module("Bytes", "List.NewPackedFloat32")?;
                let cap = self.expr(builder, state, capacity)?;
                if builder.func.dfg.value_type(cap) != types::I64 {
                    return Err("invalid packed capacity carrier".into());
                }
                // Unsigned comparison excludes negative extents as well.
                let invalid = builder.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, cap, PackedF32::MAX);
                self.packed_guard(builder, state, invalid, PACKED_CAP_ERROR)?;
                let bytes = storage_size(builder, cap);
                let handle = self.bytes_call(builder, 0, &[bytes])?;
                self.emit_test_failure_check(builder, state)?;
                let missing = builder.ins().icmp_imm_s(IntCC::Equal, handle, 0);
                self.packed_guard(builder, state, missing, PACKED_CAP_ERROR)?;
                state.drops.push(Cleanup::PackedList { owner, handle });
            }
        }
        Ok(())
    }

    fn packed_storage(
        &mut self, builder: &mut FunctionBuilder, state: &FnState, handle: Value,
    ) -> Result<(Value, Value, Value), String> {
        let data = builder.ins().load(types::I64, MemFlagsData::new(), handle, 0);
        let len = builder.ins().load(types::I64, MemFlagsData::new(), handle, 8);
        let bytes = builder.ins().iadd_imm_s(len, -PackedF32::HEADER);
        let shift = builder.ins().iconst(types::I64, PackedF32::WIDTH.trailing_zeros() as i64);
        let cap = builder.ins().ushr(bytes, shift);
        let outside = builder.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, cap, PackedF32::MAX);
        let remainder = builder.ins().band_imm_s(bytes, PackedF32::WIDTH - 1);
        let partial = builder.ins().icmp_imm_s(IntCC::NotEqual, remainder, 0);
        let missing = builder.ins().icmp_imm_s(IntCC::Equal, data, 0);
        let invalid = builder.ins().bor(outside, partial);
        let invalid = builder.ins().bor(invalid, missing);
        self.packed_guard(builder, state, invalid, PACKED_CAP_ERROR)?;
        let word = builder.ins().load(types::I32, MemFlagsData::new(), data, 0);
        let count = builder.ins().uextend(types::I64, word);
        let too_many = builder.ins().icmp(IntCC::UnsignedGreaterThan, count, cap);
        self.packed_guard(builder, state, too_many, PACKED_CAP_ERROR)?;
        Ok((data, count, cap))
    }

    pub(super) fn bind_packed_span(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState, plan: PackedSpanBinding<'_>,
    ) -> Result<(), String> {
        let slot = plan.loan.owner.slot();
        if state.fallible_task_frame || state.packed_loans[slot].map(|loan| loan.identity) != plan.parent {
            return Err("packed span requires an available checked synchronous owner".into());
        }
        let start = self.expr(builder, state, plan.start)?;
        let count = self.expr(builder, state, plan.count)?;
        if builder.func.dfg.value_type(start) != types::I64 || builder.func.dfg.value_type(count) != types::I64 {
            return Err("invalid checked packed span operands".into());
        }
        let handle = owner_handle(state, plan.loan.owner)?;
        let parent = state.packed_loans[slot];
        if parent.map(|loan| loan.identity) != plan.parent {
            return Err("packed span parent is no longer active".into());
        }
        let len = match parent {
            Some(parent) => parent.count,
            None => self.packed_storage(builder, state, handle)?.1,
        };
        // Each unsigned test rejects negative values too. The subtraction is
        // performed only after the first range check; no start + count test.
        let bounds_error = plan.loan.mode.bounds_error();
        let outside = builder.ins().icmp(IntCC::UnsignedGreaterThan, start, len);
        self.packed_guard(builder, state, outside, bounds_error)?;
        let remaining = builder.ins().isub(len, start);
        let outside = builder.ins().icmp(IntCC::UnsignedGreaterThan, count, remaining);
        self.packed_guard(builder, state, outside, bounds_error)?;
        // Only a bounded relative start reaches this sum. Both parent and
        // child store element offsets, never a backing address.
        let start = match parent {
            Some(parent) => builder.ins().iadd(parent.start, start),
            None => start,
        };
        state.packed_loans[slot] = Some(Loan { identity: plan.loan, start, count });
        Ok(())
    }

    fn copy_packed_span(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState,
        dst_loan: PackedLoan, src_loan: PackedLoan, operands: [&Expr; 3],
    ) -> Result<Value, String> {
        let [dst_at, src_at, count] = operands;
        let dst_at = self.expr(builder, state, dst_at)?;
        let src_at = self.expr(builder, state, src_at)?;
        let count = self.expr(builder, state, count)?;
        if [dst_at, src_at, count].into_iter().any(|v| builder.func.dfg.value_type(v) != types::I64) {
            return Err("invalid packed copy scalar carrier".into());
        }
        let dst = state.packed_loans[dst_loan.owner.slot()].filter(|loan| loan.identity == dst_loan)
            .ok_or("expired packed copy destination")?;
        let src = state.packed_loans[src_loan.owner.slot()].filter(|loan| loan.identity == src_loan)
            .ok_or("expired packed copy source")?;
        let dst_handle = owner_handle(state, dst_loan.owner)?;
        let src_handle = owner_handle(state, src_loan.owner)?;
        let same = builder.ins().icmp(IntCC::Equal, dst_handle, src_handle);
        self.packed_guard(builder, state, same, "invalid checked packed copy")?;
        let (dst_bytes, dst_len, _) = self.packed_storage(builder, state, dst_handle)?;
        let (src_bytes, src_len, _) = self.packed_storage(builder, state, src_handle)?;
        let same = builder.ins().icmp(IntCC::Equal, dst_bytes, src_bytes);
        self.packed_guard(builder, state, same, "invalid checked packed copy")?;

        let relative_count = builder.create_block();
        let absolute_start = builder.create_block();
        let absolute_count = builder.create_block();
        let setup = builder.create_block();
        let head = builder.create_block();
        let row = builder.create_block();
        let done = builder.create_block();
        builder.append_block_param(head, types::I64);
        builder.append_block_param(done, types::I8);
        let no = builder.ins().iconst(types::I8, 0);
        let yes = builder.ins().iconst(types::I8, 1);

        // Unsigned comparisons also reject negative signed int32 operands.
        // Every subtraction happens only on a path where the start fit.
        let d = builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, dst_at, dst.count);
        let s = builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, src_at, src.count);
        let starts = builder.ins().band(d, s);
        builder.ins().brif(starts, relative_count, &[], done, &[BlockArg::Value(no)]);

        builder.switch_to_block(relative_count);
        let d = builder.ins().isub(dst.count, dst_at);
        let s = builder.ins().isub(src.count, src_at);
        let d = builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, count, d);
        let s = builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, count, s);
        let widths = builder.ins().band(d, s);
        builder.ins().brif(widths, absolute_start, &[], done, &[BlockArg::Value(no)]);

        builder.switch_to_block(absolute_start);
        let dst_at = builder.ins().iadd(dst.start, dst_at);
        let src_at = builder.ins().iadd(src.start, src_at);
        let d = builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, dst_at, dst_len);
        let s = builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, src_at, src_len);
        let starts = builder.ins().band(d, s);
        builder.ins().brif(starts, absolute_count, &[], done, &[BlockArg::Value(no)]);

        builder.switch_to_block(absolute_count);
        let d = builder.ins().isub(dst_len, dst_at);
        let s = builder.ins().isub(src_len, src_at);
        let d = builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, count, d);
        let s = builder.ins().icmp(IntCC::UnsignedLessThanOrEqual, count, s);
        let widths = builder.ins().band(d, s);
        builder.ins().brif(widths, setup, &[], done, &[BlockArg::Value(no)]);

        // All logical extents on BOTH physical owners are now proved.
        // Zero count never reaches the row block. No calls, bounds failures,
        // type conversions or runtime allocation occur in the copy loop.
        builder.switch_to_block(setup);
        let zero = builder.ins().iconst(types::I64, 0);
        builder.ins().jump(head, &[BlockArg::Value(zero)]);
        builder.switch_to_block(head);
        let i = builder.block_params(head)[0];
        let more = builder.ins().icmp(IntCC::UnsignedLessThan, i, count);
        builder.ins().brif(more, row, &[], done, &[BlockArg::Value(yes)]);
        builder.switch_to_block(row);
        let src_at = builder.ins().iadd(src_at, i);
        let dst_at = builder.ins().iadd(dst_at, i);
        let from = lane_address(builder, src_bytes, src_at);
        let to = lane_address(builder, dst_bytes, dst_at);
        let bits = builder.ins().load(types::I32, MemFlagsData::new(), from, 0);
        builder.ins().store(MemFlagsData::new(), bits, to, 0);
        let next = builder.ins().iadd_imm_s(i, 1);
        builder.ins().jump(head, &[BlockArg::Value(next)]);
        builder.switch_to_block(done);
        Ok(builder.block_params(done)[0])
    }

    fn copy_within_packed_span(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState,
        loan: PackedLoan, operands: [&Expr; 3],
    ) -> Result<Value, String> {
        let [dst_at, src_at, count] = operands;
        let dst_at = self.expr(builder, state, dst_at)?;
        let src_at = self.expr(builder, state, src_at)?;
        let count = self.expr(builder, state, count)?;
        if [dst_at, src_at, count].into_iter().any(|v| builder.func.dfg.value_type(v) != types::I64) {
            return Err("invalid packed within-copy scalar carrier".into());
        }
        let view = state.packed_loans[loan.owner.slot()].filter(|active| active.identity == loan)
            .ok_or("expired packed within-copy destination")?;
        let handle = owner_handle(state, loan.owner)?;
        let (data, len, _) = self.packed_storage(builder, state, handle)?;
        Ok(copy_within_words(builder, data, len, view.start, view.count, dst_at, src_at, count))
    }

    pub(super) fn packed_span_call(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState, plan: PackedSpanCall<'_>,
    ) -> Result<Value, String> {
        if let Some((source, operands)) = plan.copy() {
            return self.copy_packed_span(builder, state, plan.loan, source, operands);
        }
        if let Some(operands) = plan.copy_within() {
            return self.copy_within_packed_span(builder, state, plan.loan, operands);
        }
        let (op, args) = plan.lane().ok_or("invalid checked packed span call")?;
        let args = self.eval_args(builder, state, args)?;
        let loan = state.packed_loans[plan.loan.owner.slot()].filter(|loan| loan.identity == plan.loan
            && plan.loan.mode.allows_span(op)).ok_or("expired or invalid checked packed span")?;
        let handle = owner_handle(state, plan.loan.owner)?;
        match (op, args.as_slice()) {
            (PackedOp::Len, []) => Ok(loan.count),
            (PackedOp::Get, [index]) | (PackedOp::Set, [index, _]) => {
                if builder.func.dfg.value_type(*index) != types::I64
                    || (op == PackedOp::Set && builder.func.dfg.value_type(args[1]) != types::F64)
                {
                    return Err("invalid checked packed span operand carrier".into());
                }
                let index_error = plan.loan.mode.index_error();
                let outside = builder.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, *index, loan.count);
                self.packed_guard(builder, state, outside, index_error)?;
                let absolute = builder.ins().iadd(loan.start, *index);
                // Resolve the backing only after the scalar operands finish.
                // The lexical token carries indexes, never a storage address.
                let (data, len, _) = self.packed_storage(builder, state, handle)?;
                let outside = builder.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, absolute, len);
                self.packed_guard(builder, state, outside, index_error)?;
                let address = lane_address(builder, data, absolute);
                if op == PackedOp::Set {
                    let bits = pack_f32(builder, args[1]);
                    builder.ins().store(MemFlagsData::new(), bits, address, 0);
                    Ok(builder.ins().iconst(types::I64, 0))
                } else {
                    let bits = builder.ins().load(types::I32, MemFlagsData::new(), address, 0);
                    Ok(unpack_f32(builder, bits))
                }
            }
            _ => Err("invalid checked packed span method".into()),
        }
    }

    pub(super) fn packed_list_call(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState, plan: PackedCall<'_>,
    ) -> Result<Value, String> {
        let handle = owner_handle(state, plan.owner)?;
        let args = self.eval_args(builder, state, plan.args)?;
        let carriers: &[ClType] = match plan.op {
            PackedOp::Len | PackedOp::Capacity => &[],
            PackedOp::TryPush => &[types::F64],
            PackedOp::Get => &[types::I64],
            PackedOp::Set => &[types::I64, types::F64],
        };
        if !args.iter().map(|v| builder.func.dfg.value_type(*v)).eq(carriers.iter().copied()) {
            return Err("invalid packed list operand carrier".into());
        }

        // Operands may call back into this owner. Load both fields *after*
        // evaluating them. Only op0 and grow can set len = 4 + 4 * capacity,
        // and only a committed TryPush increments the initially zero prefix.
        if let Some(loan) = state.packed_loans[plan.owner.slot()]
            .filter(|loan| loan.identity.conflicts_with_owner(plan.owner, plan.op))
        {
            return Err(format!("{} still live", loan.identity.mode.label()));
        }
        let (data, count, cap) = self.packed_storage(builder, state, handle)?;
        match plan.op {
            PackedOp::Len => Ok(count),
            PackedOp::Capacity => Ok(cap),
            PackedOp::Get | PackedOp::Set => {
                let outside = builder.ins().icmp(IntCC::UnsignedGreaterThanOrEqual, args[0], count);
                self.packed_guard(builder, state, outside, PACKED_ROW_ERROR)?;
                let address = lane_address(builder, data, args[0]);
                if plan.op == PackedOp::Get {
                    let bits = builder.ins().load(types::I32, MemFlagsData::new(), address, 0);
                    Ok(unpack_f32(builder, bits))
                } else {
                    let bits = pack_f32(builder, args[1]);
                    builder.ins().store(MemFlagsData::new(), bits, address, 0);
                    Ok(builder.ins().iconst(types::I64, 0))
                }
            }
            PackedOp::TryPush => {
                let bits = pack_f32(builder, args[0]);
                self.push_packed_list(builder, handle, count, cap, bits)
            }
        }
    }

    fn push_packed_list(
        &mut self, builder: &mut FunctionBuilder, handle: Value, count: Value, cap: Value, bits: Value,
    ) -> Result<Value, String> {
        let decide = builder.create_block();
        let grow = builder.create_block();
        let commit = builder.create_block();
        let done = builder.create_block();
        builder.append_block_param(done, types::I8);
        let no = builder.ins().iconst(types::I8, 0);
        let at_limit = builder.ins().icmp_imm_s(IntCC::Equal, count, PackedF32::MAX);
        builder.ins().brif(at_limit, done, &[BlockArg::Value(no)], decide, &[]);

        builder.switch_to_block(decide);
        let full = builder.ins().icmp(IntCC::Equal, count, cap);
        builder.ins().brif(full, grow, &[], commit, &[]);

        builder.switch_to_block(grow);
        let one = builder.ins().iconst(types::I64, 1);
        let max = builder.ins().iconst(types::I64, PackedF32::MAX);
        let empty = builder.ins().icmp_imm_s(IntCC::Equal, cap, 0);
        let twice = builder.ins().iadd(cap, cap);
        let beyond = builder.ins().icmp(IntCC::UnsignedGreaterThan, twice, max);
        let bounded = builder.ins().select(beyond, max, twice);
        let next = builder.ins().select(empty, one, bounded);
        let size = storage_size(builder, next);
        let grown = self.bytes_call(builder, 14, &[handle, size])?;
        let ok = builder.ins().icmp_imm_s(IntCC::NotEqual, grown, 0);
        builder.ins().brif(ok, commit, &[], done, &[BlockArg::Value(no)]);

        // The old data pointer may now be stale. No callbacks or fallible
        // operations after reservation: install the value, then publish Len.
        builder.switch_to_block(commit);
        let data = builder.ins().load(types::I64, MemFlagsData::new(), handle, 0);
        let address = lane_address(builder, data, count);
        let next = builder.ins().iadd_imm_s(count, 1);
        let prefix = builder.ins().ireduce(types::I32, next);
        builder.ins().store(MemFlagsData::new(), bits, address, 0);
        builder.ins().store(MemFlagsData::new(), prefix, data, 0);
        let yes = builder.ins().iconst(types::I8, 1);
        builder.ins().jump(done, &[BlockArg::Value(yes)]);
        builder.switch_to_block(done);
        Ok(builder.block_params(done)[0])
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod copy_within_tests;
