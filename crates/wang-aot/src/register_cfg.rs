//! Cranelift consumes an already verified graph for a bounded scalar subset.
//! No input expressions, source-name scopes or ownership decisions enter here.
use super::*;
use wang_core::ir::{
    checked_scalar_register_graph, ScalarRegisterGraph, ScalarRegisterKind, ScalarRegisterOp,
};

pub(super) struct Plan<'a> {
    graph: ScalarRegisterGraph<'a>,
    leaders: Vec<bool>,
    // Only checked Call PCs can carry a preflighted native function ID.
    calls: Vec<Option<FuncId>>,
}

fn carrier(kind: ScalarRegisterKind) -> ClType {
    match kind {
        ScalarRegisterKind::Bool => types::I8,
        ScalarRegisterKind::Integer(_) => types::I64,
    }
}

impl<'a> AotCompiler<'a> {
    pub(super) fn scalar_register_plan(
        &self,
        f: &FnDef,
        signature: &Signature,
        resuming: bool,
    ) -> Option<Plan<'a>> {
        // Keep hosted, plugin and continuation execution on their existing
        // boundaries. The native case wrapper and checked task frames remain
        // structured; only plain scalar helpers with calls join test mode.
        if !self.self_link_win64
            || self.runtime.plugin.is_some()
            || resuming
            || self.program.may_unwind_fallible_task(&f.key)
            || self.checked_leaf_workers.contains(f.key.as_str())
            || self.program.continuation(&f.key).is_some()
        {
            return None;
        }

        let graph = checked_scalar_register_graph(self.program, f)?;
        let params = graph.parameter_count();
        if signature.params.len() != params
            || !graph
                .register_kinds()
                .iter()
                .take(params)
                .zip(&signature.params)
                .all(|(&kind, abi)| carrier(kind) == abi.value_type)
            || !matches!(signature.returns.as_slice(), [abi] if carrier(graph.result()) == abi.value_type)
        {
            return None;
        }

        // The core verifier already proved every target/slot and reaching
        // definition. Classify this backend's complete opcode subset and
        // record its basic-block leaders before touching Cranelift.
        use ScalarRegisterOp::*;
        let instructions = graph.instructions();
        let mut leaders = vec![false; instructions.len()];
        let mut calls = vec![None; instructions.len()];
        *leaders.first_mut()? = true;
        for (pc, op) in instructions.iter().enumerate() {
            match op {
                If { target, .. } => {
                    *leaders.get_mut(*target)? = true;
                    *leaders.get_mut(pc + 1)? = true;
                }
                Jump(target) => *leaders.get_mut(*target)? = true,
                Statement(_) | EndStatement | Const(..) | Copy(..) | Unary { .. } | Binary { .. }
                | Return(_) => {}
                RangeStart { .. }
                | RangeCheck { .. }
                | WhileHead { .. }
                | WhileCheck { .. }
                | LoopNext { .. } => return None,
                Call {
                    dst,
                    module,
                    name,
                    args,
                    ..
                } => {
                    calls[pc] = Some(self.scalar_direct_target(
                        f.module,
                        *module,
                        name,
                        args,
                        *dst,
                        graph.register_kinds(),
                    )?);
                }
            }
        }

        if self.test_mode && calls.iter().all(Option::is_none) {
            return None;
        }
        Some(Plan { graph, leaders, calls })
    }

    fn scalar_direct_target(
        &self,
        caller_module: usize,
        module: usize,
        name: &str,
        args: &[wang_core::ir::ScalarRegister],
        dst: wang_core::ir::ScalarRegister,
        kinds: &[ScalarRegisterKind],
    ) -> Option<FuncId> {
        if caller_module != module {
            return None;
        }
        let key = format!("m{module}::{name}");
        let f = self.program.functions.get(&key)?;
        // This consumes the checked target, not its body. The callee can
        // already lower through either existing path, and its extent, drop
        // obligations and ordinary effects remain the callee's responsibility.
        if f.module != module
            || f.name != name
            || self.program.continuation(&key).is_some()
            || self.program.may_unwind_fallible_task(&key)
            || self.checked_leaf_workers.contains(key.as_str())
        {
            return None;
        }
        let (id, sig) = self.funcs.get(&key)?;
        let ret = *kinds.get(dst.index())?;
        if f.ret != ret.ty()
            || sig.call_conv != self.call_conv
            || sig.returns.as_slice() != [AbiParam::new(carrier(ret))]
            || args.len() != f.params.len()
            || args.len() != sig.params.len()
        {
            return None;
        }
        for ((reg, (_, ty)), abi) in args.iter().zip(&f.params).zip(&sig.params) {
            let actual = *kinds.get(reg.index())?;
            if actual.ty() != *ty || AbiParam::new(carrier(actual)) != *abi {
                return None;
            }
        }
        Some(*id)
    }

    pub(super) fn emit_scalar_register_graph(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        plan: Plan<'_>,
    ) -> Result<(), String> {
        use ScalarRegisterOp::*;
        let graph = plan.graph;
        let blocks: Vec<_> = plan
            .leaders
            .iter()
            .map(|&leader| leader.then(|| builder.create_block()))
            .collect();
        let target = |pc: usize| blocks[pc].expect("checked scalar block leader");
        let entry = target(0);
        let failed_case = self.test_mode.then(|| builder.create_block());
        // Existing test failure machinery uses this typed return destination.
        // This graph never admits a task frame or introduces a cancel poll.
        state.cancel_block = failed_case;
        builder.append_block_params_for_function_params(entry);
        builder.switch_to_block(entry);

        // Cranelift's variables construct SSA joins from the actual
        // predecessors. They are not stack allocations or Wang bindings.
        let kinds = graph.register_kinds();
        let vars: Vec<_> = kinds
            .iter()
            .map(|&kind| builder.declare_var(carrier(kind)))
            .collect();
        for (i, var) in vars.iter().take(graph.parameter_count()).enumerate() {
            builder.def_var(*var, builder.block_params(entry)[i]);
        }

        for (pc, op) in graph.instructions().iter().enumerate() {
            if pc != 0 {
                if let Some(block) = blocks[pc] {
                    jump_if_open(builder, block);
                    builder.switch_to_block(block);
                }
            }
            match *op {
                // There are no native statement-counter/cancellation polls
                // in this already admitted ordinary, acyclic scalar tier.
                Statement(_) | EndStatement => {}
                Const(dst, bits) => {
                    let value = builder.ins().iconst(carrier(kinds[dst.index()]), bits);
                    builder.def_var(vars[dst.index()], value);
                }
                Copy(dst, src) => {
                    let value = builder.use_var(vars[src.index()]);
                    builder.def_var(vars[dst.index()], value);
                }
                Unary {
                    dst,
                    operator,
                    input,
                } => {
                    let value = builder.use_var(vars[input.index()]);
                    let result = match operator {
                        UnOp::Neg => builder.ins().ineg(value),
                        UnOp::Not => builder.ins().icmp_imm(IntCC::Equal, value, 0),
                    };
                    builder.def_var(vars[dst.index()], result);
                }
                Binary {
                    dst,
                    operator,
                    left,
                    right,
                    width,
                    ..
                } => {
                    let lhs = builder.use_var(vars[left.index()]);
                    let rhs = builder.use_var(vars[right.index()]);
                    let lhs_ty = kinds[left.index()].ty();
                    let rhs_ty = kinds[right.index()].ty();
                    let value = self.binary(builder, state, lhs, &lhs_ty, operator, rhs, &rhs_ty, false)?;
                    // The old native arithmetic emits into an I64 carrier.
                    // Keep the checked scalar width via the same normalizer.
                    let value = Self::wrap_integer(builder, value, width);
                    builder.def_var(vars[dst.index()], value);
                }
                If {
                    input,
                    equals,
                    target: pc_target,
                } => {
                    let condition = builder.use_var(vars[input.index()]);
                    let (on_true, on_false) = if equals {
                        (target(pc_target), target(pc + 1))
                    } else {
                        (target(pc + 1), target(pc_target))
                    };
                    builder.ins().brif(condition, on_true, &[], on_false, &[]);
                }
                Jump(pc_target) => {
                    builder.ins().jump(target(pc_target), &[]);
                }
                Call { dst, ref args, .. } => {
                    let id = plan.calls[pc].ok_or("missing checked scalar direct target")?;
                    let words: Vec<_> = args
                        .iter()
                        .map(|arg| builder.use_var(vars[arg.index()]))
                        .collect();
                    let callee = self.module.declare_func_in_func(id, builder.func);
                    let call = builder.ins().call(callee, &words);
                    // In native cases the callee may return an ABI placeholder.
                    // Only the existing no-failure edge may see the result or
                    // execute the next operand, including another Call.
                    self.emit_test_failure_check(builder, state)?;
                    let value = builder.inst_results(call)[0];
                    builder.def_var(vars[dst.index()], value);
                }
                Return(reg) => {
                    let value = builder.use_var(vars[reg.index()]);
                    builder.ins().return_(&[value]);
                }
                RangeStart { .. }
                | RangeCheck { .. }
                | WhileHead { .. }
                | WhileCheck { .. }
                | LoopNext { .. } => return Err("AOT scalar register preflight disagrees with emission".into()),
            }
        }
        if let Some(exit) = failed_case {
            builder.switch_to_block(exit);
            self.emit_default_return(builder, &graph.result().ty())?;
        }
        #[cfg(test)]
        {
            state.scalar_register_op_count = graph.instructions().len();
        }
        Ok(())
    }
}

#[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
mod tests {
    use super::*;
    use cranelift_codegen::ir::{ExternalName, Function, Inst, InstructionData, Opcode, ValueDef};

    const SOURCE: &str = include_str!("../../../tests/fixtures/shared-native-scalar-cfg.wang");
    const CALLS: &str = include_str!("../../../tests/fixtures/shared-native-scalar-cfg-calls.wang");

    fn lower(compiler: &mut AotCompiler<'_>, key: &str) -> (Function, usize) {
        let f = compiler.program.functions[key].clone();
        let (id, sig) = compiler.funcs[key].clone();
        let mut func = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut fb = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut func, &mut fb);
        let mut state = FnState::new();
        compiler
            .compile_function_body(&mut builder, &mut state, &f, None)
            .unwrap();
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());
        (func, state.scalar_register_op_count)
    }

    fn reaches_opcode(func: &Function, start: Block, opcode: Opcode) -> bool {
        let mut pending = vec![start];
        let mut seen = HashSet::new();
        while let Some(block) = pending.pop() {
            if !seen.insert(block) {
                continue;
            }
            if func.layout.block_insts(block).any(|i| func.dfg.insts[i].opcode() == opcode) {
                return true;
            }
            if let Some(term) = func.layout.last_inst(block) {
                pending.extend(
                    func.dfg.insts[term]
                        .branch_destination(&func.dfg.jump_tables, &func.dfg.exception_tables)
                        .iter()
                        .map(|destination| destination.block(&func.dfg.value_lists)),
                );
            }
        }
        false
    }

    #[test]
    fn native_scalar_cfg_emits_the_guarded_branches_from_verified_registers() {
        let build = crate::tests::in_memory_build(SOURCE);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let program = build.program.as_ref();
        let key = "m0::guarded_mix";
        let graph = checked_scalar_register_graph(program, &program.functions[key]).unwrap();
        let (func, emitted) = lower(&mut compiler, key);
        assert!(emitted > 0);
        assert_eq!(emitted, graph.instructions().len());
        let entry = func.layout.entry_block().unwrap();
        let enabled = func.dfg.block_params(entry)[0];
        let branch = func.layout.last_inst(entry).unwrap();
        assert_eq!(func.dfg.insts[branch].opcode(), Opcode::Brif);
        assert_eq!(func.dfg.inst_args(branch).first().copied(), Some(enabled));
        let successors = func.dfg.insts[branch]
            .branch_destination(&func.dfg.jump_tables, &func.dfg.exception_tables);
        let on_true = successors[0].block(&func.dfg.value_lists);
        let on_false = successors[1].block(&func.dfg.value_lists);
        assert!(reaches_opcode(&func, on_true, Opcode::Sdiv));
        assert!(!reaches_opcode(&func, on_false, Opcode::Sdiv));
        assert!(reaches_opcode(&func, entry, Opcode::Srem));

        let key = "m0::high_word";
        let (func, emitted) = lower(&mut compiler, key);
        assert_eq!(
            emitted,
            checked_scalar_register_graph(program, &program.functions[key])
                .unwrap()
                .instructions()
                .len(),
        );
        assert!(emitted > 0);
        assert!(reaches_opcode(&func, func.layout.entry_block().unwrap(), Opcode::Icmp));
    }

    #[test]
    fn native_scalar_cfg_keeps_normal_fallback_before_any_emission() {
        let build = crate::tests::in_memory_build(SOURCE);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let program = build.program.as_ref();
        let loop_key = "m0::count_backedges";
        assert!(checked_scalar_register_graph(program, &program.functions[loop_key]).is_some());
        assert_eq!(lower(&mut compiler, loop_key).1, 0);
        let cast = "m0::ordinary_cast";
        assert!(checked_scalar_register_graph(program, &program.functions[cast]).is_none());
        assert_eq!(lower(&mut compiler, cast).1, 0);
    }

    fn successors(func: &Function, block: Block) -> Vec<Block> {
        let term = func.layout.last_inst(block).unwrap();
        func.dfg.insts[term]
            .branch_destination(&func.dfg.jump_tables, &func.dfg.exception_tables)
            .iter()
            .map(|dest| dest.block(&func.dfg.value_lists))
            .collect()
    }

    fn direct_calls(func: &Function, block: Block) -> Vec<(Inst, u32)> {
        func.layout.block_insts(block).filter_map(|inst| {
            let InstructionData::Call { func_ref, .. } = &func.dfg.insts[inst] else {
                return None;
            };
            let ExternalName::User(name) = &func.dfg.ext_funcs[*func_ref].name else {
                panic!("expected an actual declared Wang or runtime function");
            };
            Some((inst, func.params.user_named_funcs()[*name].index))
        }).collect()
    }

    fn call_result(func: &Function, call: Inst) -> Value {
        func.dfg.resolve_aliases(func.dfg.inst_results(call)[0])
    }

    fn call_arg(func: &Function, call: Inst, i: usize) -> Value {
        func.dfg.resolve_aliases(func.dfg.inst_args(call)[i])
    }

    fn constant(func: &Function, value: Value) -> i64 {
        let ValueDef::Result(inst, _) = func.dfg.value_def(func.dfg.resolve_aliases(value)) else {
            panic!("expected a checked literal argument");
        };
        let InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } = &func.dfg.insts[inst] else {
            panic!("expected a scalar constant");
        };
        imm.bits()
    }

    #[test]
    fn native_scalar_cfg_calls_consume_checked_slots_in_order() {
        let build = crate::tests::in_memory_build(CALLS);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let key = "m0::choose";
        let tag = compiler.funcs["m0::tag"].0.as_u32();
        let pair = compiler.funcs["m0::pair"].0.as_u32();
        // An effectful callee with a copied signature retains its own emitter.
        assert!(checked_scalar_register_graph(&build.program, &build.program.functions["m0::tag"]).is_none());
        let (func, count) = lower(&mut compiler, key);
        let graph = checked_scalar_register_graph(&build.program, &build.program.functions[key]).unwrap();
        assert_eq!(count, graph.instructions().len());
        assert!(count > 0);

        let entry = func.layout.entry_block().unwrap();
        let paths = successors(&func, entry);
        assert_eq!(paths.len(), 2);
        let calls = direct_calls(&func, paths[0]);
        assert_eq!(calls.iter().map(|&(_, target)| target).collect::<Vec<_>>(), [tag, tag, pair]);
        assert_eq!(constant(&func, call_arg(&func, calls[0].0, 0)), 1);
        assert_eq!(constant(&func, call_arg(&func, calls[1].0, 0)), 2);
        assert_eq!(call_arg(&func, calls[2].0, 0), call_result(&func, calls[0].0));
        assert_eq!(call_arg(&func, calls[2].0, 1), call_result(&func, calls[1].0));
        assert_eq!(call_arg(&func, calls[2].0, 2), func.dfg.block_params(entry)[0]);
        let alternate = direct_calls(&func, paths[1]);
        assert_eq!(alternate.len(), 1);
        assert_eq!(alternate[0].1, tag);
        assert_eq!(constant(&func, call_arg(&func, alternate[0].0, 0)), 3);
    }

    #[test]
    fn native_scalar_cfg_calls_guard_each_test_result_before_its_successor() {
        let build = crate::tests::in_memory_build(CALLS);
        let entries = select_tests(&build.program, None).unwrap();
        assert_eq!(entries.len(), 1);
        let case = entries[0].0.clone();
        let mut compiler = AotCompiler::new(&build, false, None, entries, false).unwrap();
        // The annotated entry itself uses the production preflight. Its
        // ordinary body needs global slots from the full object builder;
        // this CLIF harness compiles only the selected scalar helper.
        assert!(
            compiler
                .scalar_register_plan(
                    &compiler.program.functions[&case],
                    &compiler.funcs[&case].1,
                    false,
                )
                .is_none(),
            "annotated entry stays structured",
        );
        assert_eq!(lower(&mut compiler, "m0::pair").1, 0, "call-free test helper stays on its prior path");
        let (func, emitted) = lower(&mut compiler, "m0::choose");
        assert!(emitted > 0);
        let tag = compiler.funcs["m0::tag"].0.as_u32();
        let pair = compiler.funcs["m0::pair"].0.as_u32();
        let poll = compiler.runtime.imports.iter()
            .find(|entry| entry.name == "wang_test_failure_pending")
            .and_then(|entry| entry.bound)
            .unwrap().as_u32();

        let entry = func.layout.entry_block().unwrap();
        let paths = successors(&func, entry);
        assert_eq!(paths.len(), 2);
        let mut resume = paths[0];
        let mut returns = Vec::new();
        let mut failure = None;
        for target in [tag, tag, pair] {
            let calls = direct_calls(&func, resume);
            assert_eq!(calls.iter().map(|&(_, id)| id).collect::<Vec<_>>(), [target, poll]);
            let branch = func.layout.last_inst(resume).unwrap();
            assert_eq!(func.dfg.insts[branch].opcode(), Opcode::Brif);
            let predicate = call_arg(&func, branch, 0);
            let ValueDef::Result(check, _) = func.dfg.value_def(predicate) else {
                panic!("missing native failure predicate");
            };
            let InstructionData::IntCompare { opcode: Opcode::Icmp, cond, .. } =
                &func.dfg.insts[check]
            else {
                panic!("expected the existing native test status check");
            };
            assert_eq!(*cond, IntCC::NotEqual);
            assert_eq!(call_arg(&func, check, 0), call_result(&func, calls[1].0));
            assert_eq!(constant(&func, call_arg(&func, check, 1)), 0);

            let next = successors(&func, resume);
            assert_eq!(next.len(), 2);
            let exit = next[0];
            if let Some(previous) = failure {
                assert_eq!(exit, previous);
            }
            failure = Some(exit);
            assert!(successors(&func, exit).is_empty());
            assert!(direct_calls(&func, exit).is_empty());
            let abort = func.layout.last_inst(exit).unwrap();
            assert_eq!(func.dfg.insts[abort].opcode(), Opcode::Return);
            assert_eq!(constant(&func, call_arg(&func, abort, 0)), 0);
            if target == pair {
                assert_eq!(call_arg(&func, calls[0].0, 0), returns[0]);
                assert_eq!(call_arg(&func, calls[0].0, 1), returns[1]);
            }
            returns.push(call_result(&func, calls[0].0));
            resume = next[1];
        }
        let success = func.layout.last_inst(resume).unwrap();
        assert_eq!(func.dfg.insts[success].opcode(), Opcode::Return);
        assert_eq!(call_arg(&func, success, 0), returns[2]);
    }

    #[test]
    fn native_scalar_cfg_calls_keep_cross_module_edges_on_the_old_path() {
        let source = r#"
            import "foreign.wang" as foreign;
            fn imported(n: int) -> int { return foreign.Next(n); }
            fn main() { Io.Println(imported(45)); }
        "#;
        let project = wang_core::driver::build_sources("main.wang", &[
            ("main.wang".into(), source.into()),
            ("foreign.wang".into(), "pub fn Next(value: int) -> int { return value; }".into()),
        ]).unwrap();
        let build = Build::from_checked(project, PathBuf::new(), "direct_scalar_cfg", "0.1.0");
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let key = "m0::imported";
        let graph = checked_scalar_register_graph(&build.program, &build.program.functions[key]).unwrap();
        assert!(graph.instructions().iter().any(|op| matches!(op, ScalarRegisterOp::Call { .. })));
        let (func, emitted) = lower(&mut compiler, key);
        assert_eq!(emitted, 0);
        let target = compiler.funcs.iter().find_map(|(key, (id, _))| {
            key.ends_with("::Next").then_some(id.as_u32())
        }).unwrap();
        let entry = func.layout.entry_block().unwrap();
        let calls = direct_calls(&func, entry);
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].1, target);
    }
}
