//! Cranelift consumes an already verified graph for a bounded scalar subset.
//! No input expressions, source-name scopes or ownership decisions enter here.
use super::*;
use wang_core::ir::{
    checked_scalar_register_graph, ScalarRegisterGraph, ScalarRegisterKind, ScalarRegisterOp,
};

pub(super) struct Plan<'a> {
    graph: ScalarRegisterGraph<'a>,
    leaders: Vec<bool>,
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
        // Keep hosted, plugin, native-test and continuation execution on
        // their existing boundaries. This is a local Win64 self-link slice.
        if !self.self_link_win64
            || self.runtime.plugin.is_some()
            || self.test_mode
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
                | LoopNext { .. }
                | Call { .. } => return None,
            }
        }

        Some(Plan { graph, leaders })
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
                Return(reg) => {
                    let value = builder.use_var(vars[reg.index()]);
                    builder.ins().return_(&[value]);
                }
                RangeStart { .. }
                | RangeCheck { .. }
                | WhileHead { .. }
                | WhileCheck { .. }
                | LoopNext { .. }
                | Call { .. } => return Err("AOT scalar register preflight disagrees with emission".into()),
            }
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
    use cranelift_codegen::ir::{Function, Opcode};

    const SOURCE: &str = include_str!("../../../tests/fixtures/shared-native-scalar-cfg.wang");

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
        for key in ["m0::through_call", "m0::count_backedges"] {
            // These have real VM graphs, but are outside the first native slice.
            assert!(checked_scalar_register_graph(program, &program.functions[key]).is_some());
            assert_eq!(lower(&mut compiler, key).1, 0);
        }
        let cast = "m0::ordinary_cast";
        assert!(checked_scalar_register_graph(program, &program.functions[cast]).is_none());
        assert_eq!(lower(&mut compiler, cast).1, 0);
    }
}
