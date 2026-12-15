//! Narrow Win64 test-only proof adapter. No public enablement or stock object.
use super::*;
use cranelift_codegen::ir::{ExternalName, Function, InstructionData, Opcode};
use wang_core::ast::ExprId;
use wang_core::ir::{Call, CallTarget};
use wang_core::types::IntTy;
use super::ordinary_task::{StageAction, StagedInvocation};

pub(super) const SPAWN: &str = "wang_task_spawn_ordinary_owned_v1";
pub(super) const THUNK: &str = "wang_probe_ordinary_owned_thunk_v1";
const SOURCE: &str = include_str!("../tests/fixtures/private_ordinary_owned.wang.txt");

pub(super) struct Probe {
    site: ExprId,
    worker: String,
    emitted: bool,
    verified: bool,
}

pub(super) fn emit_fixture() -> Result<Vec<u8>, String> {
    let build = tests::in_memory_build(SOURCE);
    let p = build.program.as_ref();
    let entry = p.functions.get(&format!("m{}::main", p.entry)).ok_or("missing probe entry")?;
    let body = executable_body(p, entry).map_err(|e| e.to_string())?.ok_or("missing entry body")?;
    let mut sites = body.executable_prefix().iter().filter_map(|i| match &i.op {
        Statement::Bind { name, init } if name == "task" => Some(init.id),
        _ => None,
    });
    let site = sites.next().ok_or("missing sole probe launch binding")?;
    if sites.next().is_some() || !p.globals.is_empty() {
        return Err("ambiguous probe root".into());
    }
    let plan = StagedInvocation::for_entry_site(p, site, true)?.ok_or("missing checked probe staging")?;
    let slots: Vec<_> = plan.slots().map(|s| (s.context_offset, s.action)).collect();
    if slots != [(8, StageAction::CopyI64), (16, StageAction::RetainArcI64)]
        || plan.worker.name != "witness"
    {
        return Err("wrong private launch shape".into());
    }
    let bounded = executable_body(p, plan.worker).map_err(|e| e.to_string())?.ok_or("missing worker body")?;
    let [only] = bounded.instructions.as_ref() else { return Err("wrong worker instructions".into()); };
    let Statement::Evaluate(e) = &only.op else { return Err("not a worker observation".into()); };
    let call = Call::lower(e, &p.resolutions[e.id as usize]).ok_or("missing worker call")?;
    let [arg] = call.arguments() else { return Err("wrong worker print arity".into()); };
    if !matches!(call.target, CallTarget::Builtin("Io.Println")) || p.types[arg.id as usize] != Type::Bool {
        return Err("worker can print only the proved Bool".into());
    }
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false)?;
    if !compiler.self_link_win64 || compiler.runtime.plugin.is_some() || compiler.test_mode {
        return Err("not the private local Win64 object route".into());
    }
    compiler.ordinary_owned_probe = Some(Probe {
        site, worker: plan.worker.key.clone(), emitted: false, verified: false,
    });
    let (object, legacy, _) = compiler.compile()?;
    if !legacy.is_empty() { return Err("probe must not generate C thunks".into()); }
    Ok(object)
}

fn only_direct_call(function: &Function, data: &InstructionData) -> Option<u32> {
    let InstructionData::Call { func_ref, .. } = data else { return None; };
    let ExternalName::User(name) = &function.dfg.ext_funcs[*func_ref].name else { return None; };
    Some(function.params.user_named_funcs()[*name].index)
}

impl AotCompiler<'_> {
    pub(super) fn ordinary_owned_site(&self, id: ExprId) -> bool {
        self.ordinary_owned_probe.as_ref().is_some_and(|p| p.site == id)
    }

    fn probe_bound(&self, runtime: RuntimeId) -> Option<u32> {
        match runtime {
            RuntimeId::Bound(id) => Some(id.as_u32()),
            RuntimeId::Slot(index) => self.runtime.imports[index].bound.map(|id| id.as_u32()),
        }
    }

    /// Inspect the real pre-lowering CLIF only for the exact fixture's worker.
    /// Unknown instructions/calls fail this proof, not ordinary program compilation.
    pub(super) fn verify_ordinary_owned_worker(&mut self, key: &str, f: &Function) -> Result<(), String> {
        let Some(p) = &self.ordinary_owned_probe else { return Ok(()); };
        if p.worker != key { return Ok(()); }
        if p.verified || f.signature.returns.len() != 0
            || !f.signature.params.iter().map(|v| v.value_type).eq([types::I64, types::I64])
        {
            return Err("wrong private worker ABI".into());
        }
        let print = self.probe_bound(self.runtime.println_bool).ok_or("missing bool print")?;
        let cancel = self.probe_bound(self.runtime.cancel_check);
        let mut seen = 0;
        for block in f.layout.blocks() {
            for inst in f.layout.block_insts(block) {
                let data = &f.dfg.insts[inst];
                match data.opcode() {
                    Opcode::Call => {
                        let id = only_direct_call(f, data).ok_or("not a known direct worker call")?;
                        if id == print { seen += 1; }
                        else if Some(id) != cancel { return Err("unapproved worker call".into()); }
                    }
                    Opcode::Iconst | Opcode::Icmp | Opcode::IcmpImm | Opcode::Ireduce
                    | Opcode::Uextend | Opcode::Brif | Opcode::Jump | Opcode::Return => {}
                    _ => return Err(format!("unapproved private worker opcode {}", data.opcode())),
                }
            }
        }
        if seen != 1 { return Err("not exactly one verified worker observation".into()); }
        self.ordinary_owned_probe.as_mut().ok_or("missing private proof")?.verified = true;
        Ok(())
    }

    pub(super) fn verify_ordinary_owned_emitted(&self) -> Result<(), String> {
        if self.ordinary_owned_probe.as_ref().is_some_and(|p| !p.emitted || !p.verified) {
            return Err("private route or worker proof was not emitted".into());
        }
        Ok(())
    }

    pub(super) fn emit_ordinary_owned_fixture_launch(
        &mut self, b: &mut FunctionBuilder, state: &mut FnState, site: ExprId, key: &str,
    ) -> Result<Value, String> {
        let expected = self.ordinary_owned_probe.as_ref().ok_or("missing private route")?;
        if expected.site != site || expected.worker != key || expected.emitted {
            return Err("private callback not one checked entry site".into());
        }
        let project = self.program;
        let plan = StagedInvocation::for_entry_site(project, site, self.self_link_win64)?
            .ok_or("private staging disappeared")?;
        let slots: Vec<_> = plan.slots().collect();
        let [n, owner] = slots.as_slice() else { return Err("wrong capture count".into()); };
        if (n.context_offset, n.action, owner.context_offset, owner.action)
            != (8, StageAction::CopyI64, 16, StageAction::RetainArcI64)
            || plan.worker.params[1].1 != Type::Arc(Box::new(Type::Int(IntTy::I64)))
            || StagedInvocation::CONTEXT_WORDS != 5
        {
            return Err("wrong private context layout".into());
        }
        let staged = plan.rollback(2).ok_or("missing checked rollback inventory")?.collect::<Vec<_>>();
        if staged.len() != 1 || staged[0].argument.id != owner.argument.id || staged[0].context_offset != 16 {
            return Err("wrong private rollback".into());
        }
        self.ordinary_owned_probe.as_mut().ok_or("missing private route")?.emitted = true;

        let callback = self.ordinary_owned_fixture_thunk(key)?;
        let scalar = self.expr(b, state, n.argument)?;
        let borrowed = self.expr(b, state, owner.argument)?;
        if [scalar, borrowed].into_iter().any(|v| b.func.dfg.value_type(v) != types::I64) {
            return Err("private captures are not exact i64 carriers".into());
        }
        let arc = self.own(b, 221, borrowed, None);
        let retained = b.ins().icmp_imm(IntCC::NotEqual, arc, 0);
        let allocate = b.create_block();
        let context_ready = b.create_block();
        let context_refused = b.create_block();
        let done = b.create_block();
        b.append_block_param(done, types::I64);
        let zero = b.ins().iconst(types::I64, 0);
        b.ins().brif(retained, allocate, &[], done, &[zero.into()]);
        b.switch_to_block(allocate);
        let count = b.ins().iconst(types::I64, 2);
        let context = self.call_runtime(b, self.runtime.task_ctx_new, &[count, scalar, arc, zero, zero])
            .ok_or("missing arena context result")?;
        let allocated = b.ins().icmp_imm(IntCC::NotEqual, context, 0);
        b.ins().brif(allocated, context_ready, &[], context_refused, &[]);
        b.switch_to_block(context_refused);
        // Exactly the descriptor's initialized Arc slot, still owned by caller.
        self.own(b, 222, arc, None);
        b.ins().jump(done, &[zero.into()]);

        b.switch_to_block(context_ready);
        let ptr = self.module.target_config().pointer_type();
        let mut sig = Signature::new(self.call_conv);
        sig.params.extend([AbiParam::new(ptr), AbiParam::new(ptr)]);
        sig.returns.push(AbiParam::new(types::I64));
        let bridge = self.module.declare_function(SPAWN, Linkage::Import, &sig).map_err(|e| e.to_string())?;
        let entry = self.module.declare_func_in_func(callback, b.func);
        let address = b.ins().func_addr(ptr, entry);
        let bridge = self.module.declare_func_in_func(bridge, b.func);
        // Valid initialized pair: C owns BOTH results of this handoff, including 0.
        let call = b.ins().call(bridge, &[address, context]);
        let h = b.inst_results(call)[0];
        b.ins().jump(done, &[h.into()]);
        b.switch_to_block(done);
        Ok(b.block_params(done)[0])
    }

    fn ordinary_owned_fixture_thunk(&mut self, key: &str) -> Result<FuncId, String> {
        let (worker, semantic) = self.funcs.get(key).cloned().ok_or("missing declared private worker")?;
        if !semantic.params.iter().map(|v| v.value_type).eq([types::I64, types::I64])
            || !semantic.returns.is_empty()
        {
            return Err("wrong checked private worker signature".into());
        }
        let ptr = self.module.target_config().pointer_type();
        let mut sig = Signature::new(self.call_conv);
        sig.params.extend([AbiParam::new(ptr), AbiParam::new(types::I64)]);
        let id = self.module.declare_function(THUNK, Linkage::Local, &sig).map_err(|e| e.to_string())?;
        let mut ctx = Context::new();
        ctx.func = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut fbc = FunctionBuilderContext::new();
        {
            let mut b = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = b.create_block();
            let verify_cancel = b.create_block();
            let invoke = b.create_block();
            let release = b.create_block();
            b.append_block_params_for_function_params(entry);
            b.switch_to_block(entry);
            let raw = b.block_params(entry)[0];
            let mode = b.block_params(entry)[1];
            let arc = b.ins().load(types::I64, MemFlagsData::trusted(), raw, 16);
            let run = b.ins().icmp_imm(IntCC::Equal, mode, 0);
            b.ins().brif(run, verify_cancel, &[], release, &[]);

            b.switch_to_block(verify_cancel);
            let cancel = self.call_runtime(&mut b, self.runtime.cancel_check, &[]).ok_or("missing cancellation check")?;
            let stop = b.ins().icmp_imm(IntCC::NotEqual, cancel, 0);
            b.ins().brif(stop, release, &[], invoke, &[]);

            b.switch_to_block(invoke);
            let n = b.ins().load(types::I64, MemFlagsData::trusted(), raw, 8);
            let f = self.module.declare_func_in_func(worker, b.func);
            b.ins().call(f, &[n, arc]);
            b.ins().jump(release, &[]);

            b.switch_to_block(release);
            self.own(&mut b, 222, arc, None);
            b.ins().return_(&[]);
            b.seal_all_blocks();
            b.finalize(self.module.target_config());
        }
        // Check actual generated callback ABI and each distinct guarded call.
        let f = &ctx.func;
        if !f.signature.params.iter().map(|v| v.value_type).eq([ptr, types::I64])
            || !f.signature.returns.is_empty()
        {
            return Err("wrong private C callback signature".into());
        }
        let expected = [
            None,
            Some(self.probe_bound(self.runtime.cancel_check).ok_or("missing cancel relocation")?),
            Some(worker.as_u32()),
            Some(self.probe_bound(self.runtime.own_call).ok_or("missing capture release relocation")?),
        ];
        let blocks: Vec<_> = f.layout.blocks().collect();
        if blocks.len() != expected.len() { return Err("wrong private callback flow".into()); }
        for (block, wanted) in blocks.into_iter().zip(expected) {
            let mut calls = Vec::new();
            for inst in f.layout.block_insts(block) {
                let data = &f.dfg.insts[inst];
                match data.opcode() {
                    Opcode::Call => calls.push(only_direct_call(f, data).ok_or("unbound callback call")?),
                    Opcode::Load | Opcode::Iconst | Opcode::Icmp | Opcode::IcmpImm
                    | Opcode::Brif | Opcode::Jump | Opcode::Return => {}
                    _ => return Err(format!("unapproved private callback opcode {}", data.opcode())),
                }
            }
            if !calls.into_iter().eq(wanted) { return Err("unexpected private callback calls".into()); }
        }
        self.module.define_function(id, &mut ctx).map_err(|e| e.to_string())?;
        Ok(id)
    }
}
