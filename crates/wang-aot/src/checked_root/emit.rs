//! Private Win64 FS code-object producer. There is deliberately no path
//! here from build-bin, an environment variable, or the native cache.
//! No ordinary user declarations or synchronous worker are emitted.
//! A paired linker and the startup's authenticated grant are still required.

use super::{root_sites, ProofDomain, RootEnd, RootPlan, CONTRADICTION};
use crate::*;
use wang_core::ast::ExprId;
use wang_core::ir::ResumePc;

mod audit;
#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests;

pub(crate) const PC1: &str = "wang_fs_root_pc1_v1";
pub(crate) const RESUME: &str = "wang_fs_root_resume_v1";
const BODY: &str = "wang_fs_root_body_v1";
const IMAGE: &str = "wang_fs_root_image_v1";
const IMAGE_SIZE: usize = 80;
const SITES: usize = 16;
const UNPROVED: &str = "AOT image is not a checked Win64 FS task root";

// The optional cancellation pair is present by count, not by id value.
// Serialize the C record explicitly. Bytes [0,16) receive two function
// relocations; bytes [76,80) are padding, not another source role.
impl RootPlan {
    fn record(&self) -> [u8; IMAGE_SIZE] {
        let mut bytes = [0; IMAGE_SIZE];
        let header = [1, 60, u32::from(self.cancel.is_some()), ResumePc::FIRST.number() as u32, 0];
        for (slot, id) in bytes[SITES..76].chunks_exact_mut(4).zip(header.into_iter().chain(self.roles())) {
            slot.copy_from_slice(&id.to_le_bytes());
        }
        bytes
    }

    pub(crate) fn check_worker(&self, c: &AotCompiler<'_>, key: &str) -> Result<(), String> {
        self.verify(c)?;
        if key != self.worker || !c.funcs.is_empty() || !c.resume_thunk_ids.is_empty()
            || c.thunk_count != 0 || !c.thunks.is_empty()
        {
            return Err(CONTRADICTION.into());
        }
        Ok(())
    }

    pub(crate) fn worker_frame(&self, pc: Option<ResumePc>) -> Result<RootFrame, String> {
        if pc != Some(ResumePc::FIRST) {
            return Err(CONTRADICTION.into());
        }
        Ok(RootFrame::Worker { wait: self.wait, join: self.join, target: self.target })
    }
}

// Per-function state only. The grant is never a source variable, a task
// argument, a global, a spill or a value in either worker signature.
#[derive(Clone, Copy)]
pub(crate) enum RootFrame {
    Body(Value),
    Worker { wait: ExprId, join: ExprId, target: ExprId },
}

impl RootFrame {
    pub(crate) fn require_worker(self) -> Result<(), String> {
        match self {
            Self::Worker { .. } => Ok(()),
            Self::Body(_) => Err(CONTRADICTION.into()),
        }
    }

    pub(crate) fn consume(
        self, ready: Option<(ExprId, Value)>, expr: &Expr, operand: &Expr,
    ) -> Result<Value, String> {
        match (self, ready, &expr.kind) {
            (Self::Worker { wait, join, target }, Some((id, value)), ExprKind::Await(call))
                if id == wait && expr.id == wait && call.id == join && operand.id == target =>
                    Ok(value),
            _ => Err(CONTRADICTION.into()),
        }
    }
}

// C signatures from fs_root/startup.inc. Pointers and all site IDs cross
// the x64 ABI in full registers. Calls are bound only where actually used.
#[derive(Clone, Copy)]
enum Hook { Run, After, Observe, Cancel, BodyFault, WorkerStop, WorkerFault }

impl Hook {
    fn abi(self) -> (&'static str, usize, ClType) {
        match self {
            Hook::Run => ("wang_fs_root_run_v1", 3, types::I32),
            Hook::After => ("wang_fs_root_after_v1", 3, types::I64),
            Hook::Observe => ("wang_fs_root_observe_v1", 4, types::I64),
            Hook::Cancel => ("wang_fs_root_cancel_v1", 3, types::I64),
            Hook::BodyFault => ("wang_fs_root_body_fault_v1", 3, types::I32),
            Hook::WorkerStop => ("wang_fs_root_worker_stop_v1", 0, types::I64),
            Hook::WorkerFault => ("wang_fs_root_worker_fault_v1", 2, types::I64),
        }
    }
}

/// This is a requested, *required* pairing. A caller that wants ordinary
/// compatibility must decide that before it enters this constructor.
pub(crate) struct Selected<'a> {
    compiler: AotCompiler<'a>,
    proof: RootPlan,
}

impl<'a> Selected<'a> {
    #[allow(dead_code)] // No public selector or cache integration yet.
    pub(crate) fn prepare(build: &'a Build) -> Result<Self, String> {
        Self::prepare_for(build, ProofDomain::Ordinary)
    }

    fn prepare_for(build: &'a Build, domain: ProofDomain) -> Result<Self, String> {
        let mut compiler = AotCompiler::prepare_packages(
            build, false, None, Vec::new(), false, &BTreeSet::new(),
        )?;
        let proof = match domain {
            ProofDomain::Ordinary => compiler.root_plan.take().ok_or(UNPROVED)?,
            #[cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))]
            ProofDomain::AbortV3 => {
                // No overlap with the compatibility/cache classification.
                if compiler.root_plan.is_some() { return Err(CONTRADICTION.into()); }
                RootPlan::checked_for(&compiler, domain)?.ok_or(UNPROVED)?
            }
        };
        if compiler.module.target_config().pointer_type() != types::I64
            || compiler.call_conv != CallConv::WindowsFastcall
        {
            return Err(UNPROVED.into());
        }
        Ok(Self { compiler, proof })
    }

    // Only the private COFF gate can ask for this domain. Do not take
    // a caller-built tree alongside a different source fingerprint.
    #[cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn from_source(
        source: &'a wang_core::driver::CheckedNativeSource,
        cache: Option<&NativeObjectCache>,
        abort_v3: bool,
        mut field: impl FnMut(&[u8]),
    ) -> Result<(Self, Option<[u8; 32]>), String> {
        let selected = if abort_v3 {
            if cache.is_some() { return Err(UNPROVED.into()); }
            Self::prepare_for(source.build(), ProofDomain::AbortV3)?
        } else {
            Self::prepare(source.build())?
        };
        if let RootEnd::Abort { call, argument, text } = &selected.proof.end {
            // These are diagnostic operands, not an extra cancellation
            // site. Bind separately without using either unused role word.
            field(b"checked-root/body-fault-after-join/3");
            field(&call.to_le_bytes());
            field(&argument.to_le_bytes());
            field(text.as_bytes());
        }
        // The prepared compiler has removed its compat root. Bind the
        // selected role graph + exact image bytes, not the old compat tag.
        let compiler_key = cache.map(|cache| {
            crate::native_cache::key(crate::native_cache::store(cache), source, &selected.compiler)
        });
        field(source.fingerprint());
        field(selected.proof.entry.as_bytes());
        field(selected.proof.worker.as_bytes());
        field(&selected.proof.record());
        Ok((selected, compiler_key))
    }

    #[allow(dead_code)] // Produces an unlinked object only.
    pub(crate) fn emit(self) -> Result<Vec<u8>, String> {
        let Self { mut compiler, proof } = self;
        compiler.check_register_storage()?;
        // emit_resume_thunk re-proves the entire graph before defining PC1.
        let resume = compiler.emit_resume_thunk(&proof.worker, Some(&proof))?;
        let body = compiler.fs_root_body(&proof, resume)?;
        let record = proof.record();
        let data = compiler.fs_root_image(&record, body, resume)?;
        compiler.fs_root_main(body, resume, data)?;
        if !compiler.funcs.is_empty() || !compiler.resume_thunk_ids.is_empty()
            || !compiler.thunks.is_empty() || compiler.thunk_count != 1
        {
            return Err(CONTRADICTION.into());
        }
        let bytes = compiler.module.finish().emit().map_err(|e| e.to_string())?;
        audit::check(&bytes, &proof)?;
        Ok(bytes)
    }
}

impl AotCompiler<'_> {
    fn fs_root_call(
        &mut self, builder: &mut FunctionBuilder, hook: Hook, args: &[Value],
    ) -> Result<Value, String> {
        let (name, count, result) = hook.abi();
        if args.len() != count || args.iter().any(|v| builder.func.dfg.value_type(*v) != types::I64) {
            return Err(format!("checked FS ABI mismatch: {name}"));
        }
        let mut sig = Signature::new(self.call_conv);
        sig.params.extend((0..count).map(|_| AbiParam::new(types::I64)));
        sig.returns.push(AbiParam::new(result));
        let id = self.module.declare_function(name, Linkage::Import, &sig).map_err(|e| e.to_string())?;
        self.call_runtime(builder, RuntimeId::Bound(id), args).ok_or_else(|| CONTRADICTION.into())
    }

    pub(crate) fn fs_worker_stop(&mut self, builder: &mut FunctionBuilder) -> Result<Value, String> {
        self.fs_root_call(builder, Hook::WorkerStop, &[])
    }

    // No path here falls through to a trapping instruction, an old panic
    // helper or a synchronous Join. Dispatch control 2 never enters PC1.
    pub(crate) fn fs_root_fault(
        &mut self, builder: &mut FunctionBuilder, state: &FnState, role: RootFrame, message: &str,
    ) -> Result<(), String> {
        let ptr = self.make_c_str(builder, message.as_bytes())?;
        let len = builder.ins().iconst(types::I64, message.len() as i64);
        match role {
            RootFrame::Body(grant) => {
                if !state.drops.is_empty() || state.cancel_block.is_some() {
                    return Err(CONTRADICTION.into());
                }
                let code = self.fs_root_call(builder, Hook::BodyFault, &[grant, ptr, len])?;
                builder.ins().return_(&[code]);
            }
            RootFrame::Worker { .. } => {
                let exit = state.cancel_block.ok_or(CONTRADICTION)?;
                // Both "recorded" and "held" stop this worker. Only the
                // receiver can validate the turn and publish the terminal.
                self.fs_root_call(builder, Hook::WorkerFault, &[ptr, len])?;
                self.cleanup(builder, state, 0);
                builder.ins().jump(exit, &[]);
            }
        }
        Ok(())
    }

    pub(crate) fn fs_worker_effect(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState, role: RootFrame, expr: &Expr,
    ) -> Result<(), String> {
        role.require_worker()?;
        let call = self.call_plan(expr)?;
        match (call.target, call.arguments()) {
            (CallTarget::Builtin("Io.Print" | "Io.Println"), [_]) => {
                self.expr(builder, state, expr)?;
                Ok(())
            }
            (CallTarget::Builtin("Panic"), [arg]) => {
                let ExprKind::Str(parts) = &arg.kind else { return Err(CONTRADICTION.into()) };
                if self.expr_type(arg.id)? != Type::Str { return Err(CONTRADICTION.into()); }
                let mut message = String::new();
                for part in parts {
                    let StrSeg::Text(text) = part else { return Err(CONTRADICTION.into()) };
                    message.push_str(text);
                }
                self.fs_root_fault(builder, state, role, &message)
            }
            _ => Err(CONTRADICTION.into()),
        }
    }

    fn fs_root_function(
        &mut self,
        name: &str,
        linkage: Linkage,
        params: &[ClType],
        emit: impl FnOnce(&mut Self, &mut FunctionBuilder, Block) -> Result<(), String>,
    ) -> Result<FuncId, String> {
        let mut sig = Signature::new(self.call_conv);
        sig.params.extend(params.iter().copied().map(AbiParam::new));
        sig.returns.push(AbiParam::new(types::I32));
        let id = self.module.declare_function(name, linkage, &sig).map_err(|e| e.to_string())?;
        let mut ctx = Context::new();
        ctx.func = cranelift_codegen::ir::Function::with_name_signature(
            UserFuncName::user(0, id.as_u32()), sig,
        );
        let mut fctx = FunctionBuilderContext::new();
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut fctx);
        let entry = b.create_block();
        b.append_block_params_for_function_params(entry);
        b.switch_to_block(entry);
        emit(self, &mut b, entry)?;
        b.seal_all_blocks();
        b.finalize(self.module.target_config());
        self.module.define_function(id, &mut ctx).map_err(|e| format!("cannot define {name}: {e:?}"))?;
        Ok(id)
    }

    fn fs_root_body(&mut self, plan: &RootPlan, resume: FuncId) -> Result<FuncId, String> {
        let p = self.program;
        let f = p.functions.get(&plan.entry).ok_or(CONTRADICTION)?;
        let sites = root_sites(p, f, plan.end.domain())?.ok_or(CONTRADICTION)?;
        let body = executable_body(p, f).map_err(|e| e.to_string())?.ok_or(CONTRADICTION)?;
        if sites.timer.id != plan.timer || sites.delay.id != plan.delay
            || sites.launch.id != plan.launch || sites.function.id != plan.function
            || sites.capture.id != plan.capture || sites.cancel != plan.cancel || sites.end != plan.end
            || self.fn_key_of(sites.function).as_deref() != Some(plan.worker.as_str())
        {
            return Err(CONTRADICTION.into());
        }
        let tail = usize::from(sites.cancel.is_some() || sites.end != RootEnd::Return);
        let prefix = body.instructions.len().checked_sub(2 + tail).ok_or(CONTRADICTION)?;

        self.fs_root_function(BODY, Linkage::Local, &[types::I64], |c, b, entry| {
            let mut state = FnState::new();
            let grant = b.block_params(entry)[0];
            state.root_frame = Some(RootFrame::Body(grant));
            state.source_module = Some(f.module);
            for inst in &body.instructions[..prefix] {
                state.temps.clear();
                c.compile_stmt(b, &mut state, &inst.op)?;
            }
            let delay = c.expr(b, &mut state, sites.delay)?;
            if !state.drops.is_empty() || state.fallible_task_frame {
                return Err(CONTRADICTION.into());
            }

            // Exactly one SSA definition of the target, including a genuine
            // Failed registration. Neither a let nor a discarded result can
            // bypass the reject edge, issue another start, or undo a take.
            let error = b.create_block();
            let site = b.ins().iconst(types::I64, i64::from(plan.timer));
            let target = c.fs_root_call(b, Hook::After, &[grant, site, delay])?;
            let missing = b.ins().icmp_imm_s(IntCC::Equal, target, 0);
            let observe = b.create_block();
            b.ins().brif(missing, error, &[], observe, &[]);
            b.switch_to_block(observe);
            let thunk = c.module.declare_func_in_func(resume, b.func);
            let addr = b.ins().func_addr(types::I64, thunk);
            let site = b.ins().iconst(types::I64, i64::from(plan.launch));
            let task = c.fs_root_call(b, Hook::Observe, &[grant, site, addr, target])?;
            let missing = b.ins().icmp_imm_s(IntCC::Equal, task, 0);
            let next = b.create_block();
            b.ins().brif(missing, error, &[], next, &[]);
            b.switch_to_block(next);
            if let Some((call, _)) = plan.cancel {
                let site = b.ins().iconst(types::I64, i64::from(call));
                let answer = c.fs_root_call(b, Hook::Cancel, &[grant, site, target])?;
                // 0 = late; 1 = applied. Never treat -1 as true.
                let bad = b.ins().icmp_imm_u(IntCC::UnsignedGreaterThan, answer, 1);
                let done = b.create_block();
                b.ins().brif(bad, error, &[], done, &[]);
                b.switch_to_block(done);
            }
            match &plan.end {
                RootEnd::Return => {
                    let ok = b.ins().iconst(types::I32, 0);
                    b.ins().return_(&[ok]);
                }
                #[cfg(all(test, windows, target_arch = "x86_64", target_env = "msvc"))]
                RootEnd::Abort { text, .. } => {
                    // Only both real non-null receipts reach this block.
                    // Reuse the guard's first-diagnostic/nonzero return,
                    // not a process trap or a special cancellation hook.
                    c.fs_root_fault(b, &state, RootFrame::Body(grant), text)?;
                }
            }
            b.switch_to_block(error);
            let failed = b.ins().iconst(types::I32, 1);
            b.ins().return_(&[failed]);
            Ok(())
        })
    }

    fn fs_root_image(
        &mut self, record: &[u8; IMAGE_SIZE], body: FuncId, resume: FuncId,
    ) -> Result<cranelift_module::DataId, String> {
        let id = self.module.declare_data(IMAGE, Linkage::Export, false, false)
            .map_err(|e| e.to_string())?;
        let mut data = DataDescription::new();
        data.set_align(8);
        data.define(record.to_vec().into_boxed_slice());
        for (offset, func) in [(0, body), (8, resume)] {
            let address = self.module.declare_func_in_data(func, &mut data);
            data.write_function_addr(offset, address);
        }
        self.module.define_data(id, &data).map_err(|e| e.to_string())?;
        Ok(id)
    }

    fn fs_root_main(
        &mut self, body: FuncId, resume: FuncId, image: cranelift_module::DataId,
    ) -> Result<(), String> {
        self.fs_root_function("main", Linkage::Export, &[types::I32, types::I64], |c, b, entry| {
            c.capture_host_args(b, entry)?;
            // Independent references, never values loaded through the anchor.
            let body = c.module.declare_func_in_func(body, b.func);
            let resume = c.module.declare_func_in_func(resume, b.func);
            let data = c.module.declare_data_in_func(image, b.func);
            let call_body = b.ins().func_addr(types::I64, body);
            let callback = b.ins().func_addr(types::I64, resume);
            let base = b.ins().symbol_value(types::I64, data);
            let sites = b.ins().iadd_imm_s(base, SITES as i64);
            let code = c.fs_root_call(b, Hook::Run, &[call_body, callback, sites])?;
            b.ins().return_(&[code]);
            Ok(())
        })?;
        Ok(())
    }
}
