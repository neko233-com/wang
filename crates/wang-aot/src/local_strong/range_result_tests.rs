//! Only checked admission and actual compiler IR; these tests execute no Wang code.
use super::*;
use crate::tests::in_memory_build;

const SOURCE: &str = include_str!("../../../../tests/fixtures/range-result-local-strong.wang");

fn checked(build: &Build, name: &str) -> Option<Box<Plan>> {
    let p = build.program.as_ref();
    let f = &p.functions[&format!("m0::{name}")];
    Plan::checked(p, f, executable_body(p, f).unwrap().unwrap())
}

fn replace_once(source: &str, old: &str, new: &str) -> String {
    assert_eq!(source.matches(old).count(), 1, "{old}");
    source.replacen(old, new, 1)
}

#[test]
fn local_strong_range_result_checks_the_current_replacement_and_preserves_non_loop() {
    let build = in_memory_build(SOURCE);
    let plan = checked(&build, "collect_batches").unwrap();
    assert_eq!(plan.bindings.len(), 2);
    assert_eq!(plan.writes.len(), 1);
    assert!(plan.writes.values().next().unwrap().clone_from.is_none());

    let old = in_memory_build(include_str!("../../../../tests/f2-result-local-strong.test.wang"));
    let prior = checked(&old, "with_replacement").unwrap();
    assert_eq!((prior.bindings.len(), prior.writes.len()), (3, 1));
    assert!(prior.writes.values().next().unwrap().clone_from.is_some());
}

#[test]
fn local_strong_range_result_does_not_admit_a_second_site_or_other_loop_shapes() {
    const RANGE: &str = "    for i in lo..end {\n";
    const SITE: &str =
        "        let accepted = Result.Try(decide_batch(i != fail_at, running.Get() + batch.Get()));";
    let two_sites = replace_once(
        SOURCE,
        SITE,
        &format!("{SITE}\n        let extra = Result.Try(decide_batch(i != fail_at, batch.Get()));"),
    );
    let nested = replace_once(SOURCE, RANGE, "    for j in lo..end {\n    for i in lo..end {\n");
    let nested = replace_once(
        &nested,
        "    }\n    return Result.Ok(running.Get());",
        "    }\n    }\n    return Result.Ok(running.Get());",
    );
    let narrow = replace_once(SOURCE, "lo: int64, end: int64, fail_at: int64",
        "lo: int32, end: int32, fail_at: int32");
    let unsigned = replace_once(SOURCE, "lo: int64, end: int64, fail_at: int64",
        "lo: uint64, end: uint64, fail_at: uint64");
    let while_loop = replace_once(SOURCE, RANGE, "    while (false) {\n        let i: int64 = lo;\n");
    let opaque = replace_once(SOURCE, SITE, &SITE.replace("decide_batch(", "forward_batch("));
    let opaque = opaque +
        "\nfn forward_batch(ok: bool, value: int64) -> Result<int64, int32> { return decide_batch(ok, value); }\n";
    for source in [two_sites, nested, narrow, unsigned, while_loop, opaque] {
        let build = in_memory_build(&source);
        assert!(checked(&build, "collect_batches").is_none(), "{source}");
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[test]
fn local_strong_range_result_routes_cleanup_before_return_and_never_reenters_on_err() {
    use cranelift_codegen::dominator_tree::DominatorTree;
    use cranelift_codegen::flowgraph::ControlFlowGraph;
    use cranelift_codegen::ir::{ExternalName, Function, Inst, InstructionData, Opcode, ValueDef};

    // Preserve all actual reachable predecessor values through a join.
    // This is necessary for the live owner before replacement and after the range.
    fn origins(
        f: &Function, cfg: &ControlFlowGraph, dom: &DominatorTree, value: Value,
        at: Inst, path: &mut HashSet<Value>,
    ) -> Option<HashSet<Value>> {
        let value = f.dfg.resolve_aliases(value);
        if !path.insert(value) { return None; }
        let out = (|| match f.dfg.value_def(value) {
            ValueDef::Result(def, _) if def != at && dom.dominates(def, at, &f.layout) =>
                Some(HashSet::from([value])),
            ValueDef::Param(block, slot) if dom.dominates(block, at, &f.layout) => {
                let mut set = HashSet::new();
                for pred in cfg.pred_iter(block).filter(|p| dom.is_reachable(p.block)) {
                    let mut seen = false;
                    for to in f.dfg.insts[pred.inst]
                        .branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables)
                    {
                        if to.block(&f.dfg.value_lists) != block { continue; }
                        seen = true;
                        let BlockArg::Value(input) = to.args(&f.dfg.value_lists).nth(slot)?
                            else { return None };
                        set.extend(origins(f, cfg, dom, input, pred.inst, path)?);
                    }
                    if !seen { return None; }
                }
                (!set.is_empty()).then_some(set)
            }
            _ => None,
        })();
        path.remove(&value);
        out
    }

    fn depends(f: &Function, value: Value, expected: Value, path: &mut HashSet<Value>) -> bool {
        let value = f.dfg.resolve_aliases(value);
        if value == expected { return true; }
        if !path.insert(value) { return false; }
        let found = match f.dfg.value_def(value) {
            ValueDef::Result(inst, _) => f.dfg.inst_args(inst).iter()
                .any(|&arg| depends(f, arg, expected, path)),
            _ => false,
        };
        path.remove(&value);
        found
    }

    let build = in_memory_build(SOURCE);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let function = compiler.program.functions["m0::collect_batches"].clone();
    let (id, sig) = compiler.funcs["m0::collect_batches"].clone();
    let helper = compiler.funcs["m0::decide_batch"].0.as_u32();
    let mut f = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut f, &mut context);
    compiler.compile_function_body(&mut builder, &mut FnState::new(), &function, None).unwrap();
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());

    let cfg = ControlFlowGraph::with_function(&f);
    let dom = DominatorTree::with_function(&f, &cfg);
    let block_of = |i| f.layout.inst_block(i).expect("instruction in function");
    let definitions = |value, at| origins(&f, &cfg, &dom, value, at, &mut HashSet::new())
        .unwrap_or_else(|| panic!("no checked origin for {value} at {at}"));
    let own = match compiler.runtime.own_call {
        RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap(),
        RuntimeId::Bound(id) => id,
    }.as_u32();
    let mut calls = Vec::new();
    let mut acquired = Vec::new();
    let mut drops = Vec::new();
    let mut backedges = Vec::new();
    let mut returns = Vec::new();
    for block in f.layout.blocks().filter(|&b| dom.is_reachable(b)) {
        for inst in f.layout.block_insts(block) {
            let op = f.dfg.insts[inst].opcode();
            if op == Opcode::Return { returns.push(inst); }
            if matches!(op, Opcode::Jump | Opcode::Brif) {
                for to in f.dfg.insts[inst]
                    .branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables)
                {
                    let to = to.block(&f.dfg.value_lists);
                    if dom.dominates(to, block, &f.layout) { backedges.push((inst, to)); }
                }
            }
            let InstructionData::Call { func_ref, .. } = &f.dfg.insts[inst] else { continue };
            let ExternalName::User(key) = &f.dfg.ext_funcs[*func_ref].name else { continue };
            let callee = f.params.user_named_funcs()[*key].index;
            if callee == helper { calls.push(inst); }
            if callee != own { continue; }
            let args = f.dfg.inst_args(inst);
            let ValueDef::Result(at, _) = f.dfg.value_def(args[0]) else { panic!("missing own opcode") };
            let InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } = f.dfg.insts[at]
                else { panic!("nonconstant own opcode") };
            match imm.bits() {
                220 => acquired.push((inst, f.dfg.inst_results(inst)[0])),
                222 => drops.push((inst, args[1])),
                _ => {}
            }
        }
    }

    let [call] = calls.as_slice() else { panic!("expected one static helper call") };
    let [(latch, header)] = backedges.as_slice() else { panic!("expected a single loop latch") };
    assert_eq!(f.dfg.insts[*latch].opcode(), Opcode::Jump);
    assert!(dom.dominates(*header, block_of(*call), &f.layout));
    let branch = f.layout.last_inst(block_of(*call)).unwrap();
    assert_eq!(f.dfg.insts[branch].opcode(), Opcode::Brif);
    assert!(depends(&f, f.dfg.inst_args(branch)[0], f.dfg.inst_results(*call)[0], &mut HashSet::new()));
    let [err, ok] = f.dfg.insts[branch].branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables)
        else { panic!("checked Result branch has no Err and Ok targets") };
    let err = err.block(&f.dfg.value_lists);
    let ok = ok.block(&f.dfg.value_lists);
    assert_ne!(err, ok);
    let err_ret = f.layout.last_inst(err).unwrap();
    assert_eq!(f.dfg.insts[err_ret].opcode(), Opcode::Return);
    assert!(!dom.dominates(err, block_of(*latch), &f.layout));

    let [(start_at, initial), (batch_at, batch), (replace_at, current)] = acquired.as_slice()
        else { panic!("expected exactly initial, iteration-local, and replacement allocations") };
    assert!(!dom.dominates(*header, block_of(*start_at), &f.layout));
    assert!(dom.dominates(*header, block_of(*batch_at), &f.layout));
    assert!(dom.dominates(*batch_at, *replace_at, &f.layout));
    assert!(dom.dominates(*replace_at, *call, &f.layout));
    let carried = HashSet::from([*initial, *current]);

    let retired: Vec<_> = drops.iter().filter(|(i, _)| dom.dominates(*i, *call, &f.layout)).collect();
    let [(retire, old)] = retired.as_slice() else { panic!("one pre-call retirement required") };
    assert!(dom.dominates(*replace_at, *retire, &f.layout));
    assert_eq!(definitions(*old, *retire), carried);
    let error_drops: Vec<_> = drops.iter().filter(|(i, _)| block_of(*i) == err).collect();
    let [(release_batch, batch_arg), (release_live, live_arg)] = error_drops.as_slice()
        else { panic!("Err must release iteration and live outer owners before returning") };
    assert_eq!(definitions(*batch_arg, *release_batch), HashSet::from([*batch]));
    assert_eq!(definitions(*live_arg, *release_live), HashSet::from([*current]));
    assert!(dom.dominates(*release_live, err_ret, &f.layout));

    let ok_drops: Vec<_> = drops.iter().filter(|(i, _)| dom.dominates(ok, block_of(*i), &f.layout)).collect();
    let [(release_iteration, local_arg)] = ok_drops.as_slice()
        else { panic!("Ok releases only the iteration owner on the route to the latch") };
    assert_eq!(definitions(*local_arg, *release_iteration), HashSet::from([*batch]));
    assert!(dom.dominates(*release_iteration, *latch, &f.layout));

    assert_eq!((returns.len(), drops.len()), (2, 5));
    let exit = *returns.iter().find(|&&ret| ret != err_ret).unwrap();
    let final_drops: Vec<_> = drops.iter().filter(|(i, _)| block_of(*i) == block_of(exit)).collect();
    let [(release_final, outer_arg)] = final_drops.as_slice()
        else { panic!("natural or empty exit must release only the final outer owner") };
    assert_eq!(definitions(*outer_arg, *release_final), carried);
    assert!(dom.dominates(*release_final, exit, &f.layout));
}
