//! One private V1 callback. The scheduler owns raw and the old observer;
//! generated code may publish only a complete candidate in a separate stage.
use super::*;

const INVOKE: i64 = 0x5310;
const START_ONE: i64 = 0x5301;
const START_TWO: i64 = 0x5302;
const STAGE_LEAF: i64 = 0x5303;
const WORDS: usize = RESUME_SLOTS + MAX_CHILD_SPILLS + 4;

#[derive(Clone, Copy)]
struct Invocation {
    raw: Value,
    pc: Value,
    op: Value,
    token: Value,
    stage: Value,
    reject: Block,
    stop: Block,
}

fn require(b: &mut FunctionBuilder, condition: Value, reject: Block) {
    let ok = b.create_block();
    b.ins().brif(condition, ok, &[], reject, &[]);
    b.switch_to_block(ok);
}

fn finish(b: &mut FunctionBuilder, action: i64) {
    let word = b.ins().iconst(types::I64, action);
    b.ins().return_(&[word]);
}

fn stage(b: &mut FunctionBuilder, base: Value, slot: usize, value: Value) {
    debug_assert!(slot < 13);
    b.ins()
        .store(MemFlagsData::new(), value, base, (slot * 8) as i32);
}

impl AotCompiler<'_> {
    pub(crate) fn serial_thunk(&mut self, key: &str) -> Result<FuncId, String> {
        let plan = self
            .program
            .continuation(key)
            .cloned()
            .ok_or("missing serial plan")?;
        let f = self
            .program
            .functions
            .get(key)
            .cloned()
            .ok_or("missing serial caller")?;
        self.serial_layout(&f, &plan)?;
        if let Some(id) = self.serial_thunk_ids.get(key) {
            return Ok(*id);
        }
        let mut sig = Signature::new(self.call_conv);
        sig.params.extend([AbiParam::new(types::I64); 5]);
        sig.returns.push(AbiParam::new(types::I64));
        let name = format!("wang_serial_callback_v1_{}", self.serial_thunk_ids.len());
        let id = self
            .module
            .declare_function(&name, Linkage::Local, &sig)
            .map_err(|e| e.to_string())?;
        let mut ctx = Context::new();
        ctx.func = cranelift_codegen::ir::Function::with_name_signature(
            UserFuncName::user(0, id.as_u32()),
            sig,
        );
        let mut fc = FunctionBuilderContext::new();
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut fc);
        self.serial_callback(&mut b, &f, &plan)?;
        b.seal_all_blocks();
        b.finalize(self.module.target_config());
        self.module
            .define_function(id, &mut ctx)
            .map_err(|e| format!("cannot define serial callback: {e:?}"))?;
        self.serial_thunk_ids.insert(key.to_owned(), id);
        Ok(id)
    }

    fn serial_callback(
        &mut self,
        b: &mut FunctionBuilder,
        f: &FnDef,
        plan: &ContinuationPlan,
    ) -> Result<(), String> {
        let [a, c] = plan.sites.as_slice() else {
            return Err("serial callback requires two sites".into());
        };
        let first = plan.child_site(a.pc).ok_or("missing serial PC1")?;
        let second = plan.child_site(c.pc).ok_or("missing serial PC2")?;
        let body = executable_body(self.program, f)
            .map_err(|e| e.to_string())?
            .ok_or("missing serial body")?;
        let entry = b.create_block();
        b.append_block_params_for_function_params(entry);
        b.switch_to_block(entry);
        let &[raw, pc, op, token, stage] = b.block_params(entry) else {
            return Err("wrong serial callback ABI".into());
        };
        let reject = b.create_block();
        let stop = b.create_block();
        let call = Invocation {
            raw,
            pc,
            op,
            token,
            stage,
            reject,
            stop,
        };
        // A token may numerically equal a legacy release code. Never use it as
        // a control word, and never fall back to the three-argument thunk.
        let operation = b.ins().icmp_imm_s(IntCC::Equal, op, INVOKE);
        let issued = b.ins().icmp_imm_s(IntCC::NotEqual, token, 0);
        let valid = b.ins().band(operation, issued);
        require(b, valid, reject);
        for (role, current, next) in [
            (0, None, Some(first)),
            (1, Some(first), Some(second)),
            (2, Some(second), None),
            (-1, Some(first), None),
            (-2, Some(second), None),
        ] {
            let selected = b.create_block();
            let other = b.create_block();
            let matched = b.ins().icmp_imm_s(IntCC::Equal, pc, role);
            b.ins().brif(matched, selected, &[], other, &[]);
            b.switch_to_block(selected);
            let await_id = b
                .ins()
                .iconst(types::I64, current.map_or(0, |d| i64::from(d.await_id)));
            let entered = self
                .call_runtime(
                    b,
                    self.runtime.serial_enter,
                    &[call.raw, call.pc, call.op, call.token, call.stage, await_id],
                )
                .ok_or("missing serial enter result")?;
            let allowed = b.ins().icmp_imm_s(IntCC::Equal, entered, 1);
            require(b, allowed, reject);
            let mut state = FnState::new();
            state.cancel_block = Some(stop);
            state.fallible_task_frame = true;
            self.emit_cancel_check(b, &state)?;
            // Only an authenticated, currently running callback may access
            // this address. Neither the token nor the PC alone grants access.
            let words: [Value; WORDS] = std::array::from_fn(|i| {
                b.ins()
                    .load(types::I64, MemFlagsData::new(), raw, (i * 8) as i32)
            });
            let incoming = if role > 0 { current } else { None };
            let captures = if role < 0 { 1 } else { f.params.len() };
            Self::serial_check_words(b, call, &words, captures, incoming)?;
            if role < 0 {
                let leaf = current.ok_or("missing serial worker target")?;
                self.serial_leaf(b, &state, call, leaf, words[0])?;
            } else {
                for ((name, ty), value) in f.params.iter().zip(words.iter()) {
                    let var = state.bind_typed(b, name, ClTy::I64, ty.clone());
                    b.def_var(var, *value);
                }
                let instructions = if let Some(child) = incoming {
                    self.serial_receive(b, &mut state, call, f, child, &words, await_id)?;
                    let site = if role == 1 { a } else { c };
                    site.instructions(body)
                        .ok_or("invalid serial instruction range")?
                } else {
                    first.prefix(body).ok_or("missing serial prefix")?
                };
                for instruction in instructions {
                    state.temps.clear();
                    self.emit_cancel_check(b, &state)?;
                    self.compile_stmt(b, &mut state, &instruction.op)?;
                    if is_terminated(b) {
                        return Err("unexpected transfer in serial body".into());
                    }
                }
                if state.child_delivery.is_some() {
                    return Err("unconsumed serial delivery".into());
                }
                if let Some(start) = next {
                    self.serial_stage_start(b, &mut state, call, start, body)?;
                    finish(b, if role == 0 { START_ONE } else { START_TWO });
                } else {
                    self.cleanup(b, &state, 0);
                    b.ins().jump(stop, &[]);
                }
            }
            b.switch_to_block(other);
        }
        b.ins().jump(reject, &[]);
        b.switch_to_block(reject);
        finish(b, -1);
        b.switch_to_block(stop);
        finish(b, 0);
        Ok(())
    }

    fn serial_check_words(
        b: &mut FunctionBuilder,
        call: Invocation,
        words: &[Value; WORDS],
        captures: usize,
        incoming: Option<&ChildStart>,
    ) -> Result<(), String> {
        let mut valid = Self::canonical_child_word(b, words[0], &I32)?;
        if captures == 2 {
            let channel = b.ins().icmp_imm_s(IntCC::NotEqual, words[1], 0);
            valid = b.ins().band(valid, channel);
        }
        for &word in &words[captures..RESUME_SLOTS] {
            let empty = b.ins().icmp_imm_s(IntCC::Equal, word, 0);
            valid = b.ins().band(valid, empty);
        }
        for (slot, &word) in words[RESUME_SLOTS..14].iter().enumerate() {
            let check = if let Some(def) = incoming.and_then(|d| d.live_at(slot)) {
                Self::canonical_child_word(b, word, &def.ty)?
            } else {
                b.ins().icmp_imm_s(IntCC::Equal, word, 0)
            };
            valid = b.ins().band(valid, check);
        }
        let mask = incoming.map_or(0, ChildStart::live_mask);
        let initialized = b.ins().icmp_imm_s(IntCC::Equal, words[16], mask);
        valid = b.ins().band(valid, initialized);
        let clear = b.ins().icmp_imm_s(IntCC::Equal, words[17], 0);
        valid = b.ins().band(valid, clear);
        if incoming.is_none() {
            for &word in &words[14..16] {
                let empty = b.ins().icmp_imm_s(IntCC::Equal, word, 0);
                valid = b.ins().band(valid, empty);
            }
        }
        require(b, valid, call.reject);
        Ok(())
    }

    fn serial_leaf(
        &mut self,
        b: &mut FunctionBuilder,
        state: &FnState,
        call: Invocation,
        child: &ChildStart,
        arg: Value,
    ) -> Result<(), String> {
        let (target, _) = self
            .funcs
            .get(&child.target)
            .ok_or("missing compiled serial leaf")?;
        let callee = self.module.declare_func_in_func(*target, b.func);
        let inst = b.ins().call(callee, &[arg]);
        let value = b
            .inst_results(inst)
            .first()
            .copied()
            .ok_or("missing serial leaf value")?;
        self.emit_task_failure_check(b, state)?;
        self.emit_cancel_check(b, state)?;
        let canonical = Self::canonical_child_word(b, value, &I32)?;
        require(b, canonical, call.reject);
        stage(b, call.stage, 10, value);
        finish(b, STAGE_LEAF);
        Ok(())
    }
}

impl AotCompiler<'_> {
    fn serial_receive(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        call: Invocation,
        f: &FnDef,
        child: &ChildStart,
        words: &[Value; WORDS],
        await_id: Value,
    ) -> Result<(), String> {
        let payload = words[14];
        let kind = words[15];
        let ready = b.ins().icmp_imm_s(IntCC::Equal, kind, 1);
        let cancelled = b.ins().icmp_imm_s(IntCC::Equal, kind, 2);
        let failed = b.ins().icmp_imm_s(IntCC::Equal, kind, 3);
        let signed = Self::canonical_child_word(b, payload, &I32)?;
        let valid_ready = b.ins().band(ready, signed);
        let unit = b.ins().bor(cancelled, failed);
        let empty = b.ins().icmp_imm_s(IntCC::Equal, payload, 0);
        let valid_unit = b.ins().band(unit, empty);
        let valid = b.ins().bor(valid_ready, valid_unit);
        require(b, valid, call.reject);
        // The real scheduler checks the frozen terminal and closes the ticket.
        // Its observer pin and committed layout stay intact until the next
        // atomic commit or discard. The caller never writes the old frame.
        let ack = self
            .call_runtime(
                b,
                self.runtime.serial_consume,
                &[call.raw, call.pc, call.token, await_id, kind, payload],
            )
            .ok_or("missing serial acknowledgement")?;
        let accepted = b.ins().icmp_imm_s(IntCC::Equal, ack, 1);
        require(b, accepted, call.reject);
        for (slot, &word) in words[RESUME_SLOTS..14].iter().enumerate() {
            let Some(local) = child.live_at(slot) else {
                continue;
            };
            let register = cl_type(&local.ty)?.ok_or("void serial local")?;
            let value = if local.ty == Type::Bool {
                b.ins().ireduce(types::I8, word)
            } else {
                word
            };
            let var = state.bind_typed(b, &local.binding, register, local.ty.clone());
            b.def_var(var, value);
        }
        let descriptor = TaskOutcomeCase::Ready.descriptor(f.module);
        let tag = b.ins().iconst(types::I64, descriptor.tag_word() as i64);
        let bits = b.ins().band_imm_u(payload, descriptor.lane().mask() as i64);
        let result = b.ins().bor(tag, bits);
        let cancelled_tag = b.ins().iconst(
            types::I64,
            TaskOutcomeCase::Cancelled.descriptor(f.module).tag_word() as i64,
        );
        let failed_tag = b.ins().iconst(
            types::I64,
            TaskOutcomeCase::Failed.descriptor(f.module).tag_word() as i64,
        );
        let status = b.ins().select(cancelled, cancelled_tag, failed_tag);
        let delivery = b.ins().select(ready, result, status);
        state.child_delivery = Some((child.await_id, child.await_operand(), delivery));
        Ok(())
    }

    fn serial_stage_start(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        call: Invocation,
        child: &ChildStart,
        body: &Body,
    ) -> Result<(), String> {
        // The front end excludes the next launch from this PC's instructions.
        // Its one checked argument is read once from the current lexical SSA.
        state.temps.clear();
        self.emit_cancel_check(b, state)?;
        let arg = child.argument(body).ok_or("unverified serial argument")?;
        let argument = self.expr(b, state, arg)?;
        if b.func.dfg.value_type(argument) != types::I64 {
            return Err("invalid serial argument width".into());
        }
        let mut valid = Self::canonical_child_word(b, argument, &I32)?;
        let mut saved = Vec::with_capacity(child.live().len());
        for slot in 0..MAX_CHILD_SPILLS {
            let Some(local) = child.live_at(slot) else {
                continue;
            };
            let var = state
                .lookup(&local.binding)
                .ok_or("missing live serial local")?;
            let actual = state
                .lookup_type(&local.binding)
                .ok_or("untyped serial binding")?;
            let correct = actual == local.ty
                || (local.ty == I32
                    && matches!(actual,Type::LitInt(n) if i32::try_from(n).is_ok()));
            if !correct {
                return Err("serial binding changed type".into());
            }
            let value = b.use_var(var);
            if b.func.dfg.value_type(value) != cl_type(&local.ty)?.ok_or("void serial slot")?.ir() {
                return Err("serial live register width changed".into());
            }
            let word = Self::resume_bits(b, value)?;
            let canonical = Self::canonical_child_word(b, word, &local.ty)?;
            valid = b.ins().band(valid, canonical);
            saved.push((slot, word));
        }
        require(b, valid, call.reject);
        self.emit_task_failure_check(b, state)?;
        self.emit_cancel_check(b, state)?;
        self.cleanup(b, state, 0);
        // C supplied an exclusive zeroed stage. No stage read and no fallible
        // operation after the first store. In particular carry/kill/birth can
        // reuse physical slots even when the two occupancy masks are equal.
        for (slot, word) in saved {
            stage(b, call.stage, slot, word);
        }
        stage(b, call.stage, 10, argument);
        let live = b.ins().iconst(types::I64, child.live_mask());
        let bools = b.ins().iconst(types::I64, bool_mask(child));
        stage(b, call.stage, 11, live);
        stage(b, call.stage, 12, bools);
        Ok(())
    }
}
