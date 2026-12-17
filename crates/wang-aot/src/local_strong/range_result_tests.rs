//! Checked admission, emitted cleanup edges, and a small VM control for while.
use super::*;
use crate::tests::in_memory_build;

const SOURCE: &str = include_str!("../../../../tests/fixtures/range-result-local-strong.wang");
const SIGNED: &str = include_str!("../../../../tests/fixtures/range-result-owner-widths.wang");
const SIGNED_WIDTHS: [(&str, Integer); 2] = [
    ("collect_i32", Integer::Signed(IntTy::I32)),
    ("collect_i64", Integer::Signed(IntTy::I64)),
];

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
        "lo: int16, end: int16, fail_at: int16");
    let unsigned_narrow = replace_once(SOURCE, "lo: int64, end: int64, fail_at: int64",
        "lo: uint16, end: uint16, fail_at: uint16");
    let while_loop = replace_once(SOURCE, RANGE, "    while (false) {\n        let i: int64 = lo;\n");
    let opaque = replace_once(SOURCE, SITE, &SITE.replace("decide_batch(", "forward_batch("));
    let opaque = opaque +
        "\nfn forward_batch(ok: bool, value: int64) -> Result<int64, int32> { return decide_batch(ok, value); }\n";
    for source in [two_sites, nested, narrow, unsigned_narrow, while_loop, opaque] {
        let build = in_memory_build(&source);
        assert!(checked(&build, "collect_batches").is_none(), "{source}");
    }

    // Both unsigned widths can qualify with a direct cursor/formal
    // comparison. An otherwise valid computed cursor does not qualify.
    use wang_core::types::UIntTy;
    for (label, width) in [("uint32", UIntTy::U32), ("uint64", UIntTy::U64)] {
        let source = replace_once(SOURCE, "lo: int64, end: int64, fail_at: int64",
            &format!("lo: {label}, end: {label}, fail_at: {label}"));
        let source = replace_once(&source, "i != fail_at", "(i + 1) != fail_at");
        let build = in_memory_build(&source);
        let p = build.program.as_ref();
        let f = &p.functions["m0::collect_batches"];
        let body = executable_body(p, f).unwrap().unwrap();
        let ranges: Vec<_> = body.instructions.iter().filter_map(|inst| match &inst.op {
            Statement::Range { bounds, .. } => Some(bounds.integer),
            _ => None,
        }).collect();
        assert_eq!(ranges, [Integer::Unsigned(width)]);
        assert!(checked(&build, "collect_batches").is_none(), "{label}");
    }
}

#[test]
fn local_strong_range_width_binds_both_checked_endpoints_and_one_result_site() {
    let build = in_memory_build(SIGNED);
    let p = build.program.as_ref();
    for (name, integer) in SIGNED_WIDTHS {
        let f = &p.functions[&format!("m0::{name}")];
        let body = executable_body(p, f).unwrap().unwrap();
        let ranges: Vec<_> = body.instructions.iter().filter_map(|inst| match &inst.op {
            Statement::Range { bounds, .. } => Some(bounds),
            _ => None,
        }).collect();
        let [range] = ranges.as_slice() else { panic!("one checked range in {name}") };
        let source = f.body.as_ref().unwrap();
        let Stmt::For { start, end, .. } = &source.stmts[1] else { panic!("paired source range in {name}") };
        assert_eq!((range.start.id, range.end.id, range.integer), (start.id, end.id, integer));
        for id in [start.id, end.id] {
            assert_eq!(p.types.get(id as usize), Some(&integer.ty()));
        }
        let plan = checked(&build, name)
            .unwrap_or_else(|| panic!("{name}: closed frame with static, paired result site"));
        assert_eq!((plan.bindings.len(), plan.writes.len()), (2, 1));
    }
}

#[test]
fn local_strong_range_width_keeps_mixed_bounds_a_source_type_error() {
    let source = r"
        fn main() {
            let lo: int32 = -1;
            let hi: uint32 = 1;
            for cursor in lo..hi {
                Assert(cursor == cursor);
            }
        }
    ";
    // Type-only control, never build an AOT image or invoke it.
    let Err(errors) = wang_core::driver::build_sources(
        "main.wang", &[("main.wang".into(), source.into())],
    ) else { panic!("a mixed range cannot have checked endpoints") };
    let rendered = wang_core::source::render_diagnostics(&errors);
    assert!(rendered.contains("cannot mix signed and unsigned operands; add an explicit cast"), "{rendered}");
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[test]
fn local_strong_range_result_routes_cleanup_before_return_and_never_reenters_on_err() {
    assert_clif_edges(&in_memory_build(SOURCE), "collect_batches", Integer::Signed(IntTy::I64), true);
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[test]
fn local_strong_range_width_emits_signed_edges_with_the_same_cleanup() {
    let build = in_memory_build(SIGNED);
    for (name, integer) in SIGNED_WIDTHS {
        assert_clif_edges(&build, name, integer, true);
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[test]
fn local_strong_while_result_try_cleans_the_iteration_and_live_outer_on_first_err() {
    let source = replace_once(
        SOURCE, "    for i in lo..end {\n",
        "    let step: int64 = 1;\n    var i: int64 = lo;\n    while (i < end) {\n",
    );
    let source = replace_once(
        &source,
        "        AssertEq(accepted, running.Get() + batch.Get());\n",
        "        AssertEq(accepted, running.Get() + batch.Get());\n        i = i + step;\n",
    );
    let source = replace_once(&source, "range result owner cleanup passed", "while result owner cleanup passed");
    let build = in_memory_build(&source);
    let plan = checked(&build, "collect_batches").expect("one checked propagation and an exact counter rebind");
    assert_eq!((plan.bindings.len(), plan.writes.len()), (2, 1));
    assert_clif_edges(&build, "collect_batches", Integer::Signed(IntTy::I64), false);

    let mut vm = wang_core::Vm::new(wang_core::BufferHost::new());
    vm.load(build.program.clone(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().out, "while result owner cleanup passed\n");

    // The checked sources still compile to IR, but they do not get the
    // native ownership proof or run here.
    let wrong_counter = replace_once(
        &source,
        "    while (i < end) {\n",
        "    while (i < end) {\n        var i: int64 = lo;\n",
    );
    let twice = replace_once(
        &source,
        "        let accepted = Result.Try(decide_batch(i != fail_at, running.Get() + batch.Get()));",
        "        let accepted = Result.Try(decide_batch(i != fail_at, running.Get() + batch.Get()));\n        let extra = Result.Try(decide_batch(i != fail_at, batch.Get()));",
    );
    let inferred_shadow = replace_once(
        &source,
        "    while (i < end) {\n",
        "    while (i < end) {\n        var i = 5000000000;\n",
    );
    let build = in_memory_build(&inferred_shadow);
    let program = build.program.as_ref();
    let body = program.functions["m0::collect_batches"].body.as_ref().unwrap();
    let shadow = body.stmts.iter().find_map(|stmt| match stmt {
        Stmt::While { body, .. } => match body.stmts.first()? {
            Stmt::Let { name, init, .. } if name == "i" => Some(init),
            _ => None,
        },
        _ => None,
    }).expect("direct inferred counter shadows the while guard's declaration");
    assert_eq!(program.types.get(shadow.id as usize), Some(&Type::LitInt(5000000000)));
    assert!(checked(&build, "collect_batches").is_none());
    for candidate in [wrong_counter, twice] {
        let build = in_memory_build(&candidate);
        assert!(checked(&build, "collect_batches").is_none());
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
fn assert_clif_edges(build: &Build, name: &str, integer: Integer, range: bool) {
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
            ValueDef::Param(block, _) if Some(block) == f.layout.entry_block() =>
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

    fn i64_zero(f: &Function, value: Value) -> bool {
        let value = f.dfg.resolve_aliases(value);
        if f.dfg.value_type(value) != types::I64 { return false; }
        let ValueDef::Result(inst, _) = f.dfg.value_def(value) else { return false };
        matches!(f.dfg.insts[inst], InstructionData::UnaryImm { opcode: Opcode::Iconst, imm }
            if imm.bits() == 0)
    }

    let mut compiler = AotCompiler::new(build, false, None, Vec::new(), false).unwrap();
    let key = format!("m0::{name}");
    let function = compiler.program.functions[&key].clone();
    let ty = integer.ty();
    assert_eq!(function.params.iter().map(|(_, ty)| ty).collect::<Vec<_>>(), [&ty, &ty, &ty]);
    let (id, sig) = compiler.funcs[&key].clone();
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
    let cancel = match compiler.runtime.cancel_check {
        RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap(),
        RuntimeId::Bound(id) => id,
    }.as_u32();
    let mut polls = Vec::new();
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
            if callee == cancel { polls.push(inst); }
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

    // The established loop-entry poll is distinct from Result.Err. The
    // header's true arm polls before any body owner exists; only its clear
    // path reaches the iteration allocations and the checked helper.
    let [poll] = polls.as_slice() else { panic!("expected one actual loop-entry poll") };
    let header_branch = f.layout.last_inst(*header).unwrap();
    assert_eq!(f.dfg.insts[header_branch].opcode(), Opcode::Brif);
    if range {
        let predicate = f.dfg.resolve_aliases(f.dfg.inst_args(header_branch)[0]);
        let ValueDef::Result(bounds_check, _) = f.dfg.value_def(predicate)
            else { panic!("the range branch must use its checked comparison") };
        assert_eq!(block_of(bounds_check), *header);
        let condition = match integer {
            Integer::Signed(_) => IntCC::SignedLessThan,
            Integer::Unsigned(_) => IntCC::UnsignedLessThan,
        };
        assert_eq!(f.dfg.insts[bounds_check].cond_code(), Some(condition));
        let [cursor, limit] = f.dfg.inst_args(bounds_check)
            else { panic!("a range must compare the cursor and saved upper limit") };
        let cursor = f.dfg.resolve_aliases(*cursor);
        let ValueDef::Param(cursor_header, slot) = f.dfg.value_def(cursor)
            else { panic!("the cursor must be carried by the checked range header") };
        assert_eq!(cursor_header, *header);
        let entry = f.layout.entry_block().unwrap();
        let [lower, upper, _fail_at] = f.dfg.block_params(entry)
            else { panic!("two bounds and the application failure position") };
        assert_eq!(f.dfg.value_type(cursor), types::I64);
        assert_eq!(f.dfg.value_type(*limit), types::I64);
        assert_eq!(definitions(*limit, bounds_check), HashSet::from([*upper]));
        let mut initial = None;
        let mut next = None;
        for pred in cfg.pred_iter(*header).filter(|pred| dom.is_reachable(pred.block)) {
            let dests = f.dfg.insts[pred.inst].branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables);
            let [to] = dests else { panic!("one actual jump per range predecessor") };
            assert_eq!(to.block(&f.dfg.value_lists), *header);
            let Some(BlockArg::Value(arg)) = to.args(&f.dfg.value_lists).nth(slot)
                else { panic!("missing cursor from actual predecessor") };
            if pred.inst == *latch {
                assert!(next.replace(arg).is_none());
            } else {
                assert!(initial.replace(definitions(arg, pred.inst)).is_none(), "multiple initial cursor edges");
            }
        }
        assert_eq!(initial, Some(HashSet::from([*lower])));
        let step = f.dfg.resolve_aliases(next.expect("cursor needs one real backedge"));
        let ValueDef::Result(add, _) = f.dfg.value_def(step)
            else { panic!("the latch must compute its next cursor") };
        assert_eq!(block_of(add), block_of(*latch));
        // Cranelift 0.138's iadd_imm_s is an Iadd with a materialized constant.
        assert_eq!(f.dfg.insts[add].opcode(), Opcode::Iadd);
        let [arg, one] = f.dfg.inst_args(add) else { panic!("the latch must add exactly one") };
        assert_eq!(f.dfg.resolve_aliases(*arg), cursor);
        let one = f.dfg.resolve_aliases(*one);
        assert_eq!(f.dfg.value_type(one), types::I64);
        let ValueDef::Result(constant, _) = f.dfg.value_def(one)
            else { panic!("the cursor step must be a constant") };
        assert!(matches!(f.dfg.insts[constant], InstructionData::UnaryImm { opcode: Opcode::Iconst, imm }
            if imm.bits() == 1));
    }

    let [enter, exhausted] = f.dfg.insts[header_branch]
        .branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables)
        else { panic!("range header has no true/false targets") };
    assert_eq!(enter.block(&f.dfg.value_lists), block_of(*poll));
    let exhausted = exhausted.block(&f.dfg.value_lists);
    let poll_branch = f.layout.last_inst(block_of(*poll)).unwrap();
    assert_eq!(f.dfg.insts[poll_branch].opcode(), Opcode::Brif);
    let flag = f.dfg.resolve_aliases(f.dfg.inst_args(poll_branch)[0]);
    let ValueDef::Result(compare, _) = f.dfg.value_def(flag)
        else { panic!("poll must be tested by its actual comparison") };
    assert_eq!(f.dfg.insts[compare].cond_code(), Some(IntCC::NotEqual));
    let [runtime_flag, zero] = f.dfg.inst_args(compare)
        else { panic!("poll comparison must test its original flag against zero") };
    assert_eq!(f.dfg.resolve_aliases(*runtime_flag), f.dfg.inst_results(*poll)[0]);
    assert!(i64_zero(&f, *zero));
    let [stopping, body] = f.dfg.insts[poll_branch]
        .branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables)
        else { panic!("poll must have distinct cancel and continue successors") };
    let stopping = stopping.block(&f.dfg.value_lists);
    let body = body.block(&f.dfg.value_lists);
    assert_ne!(stopping, body);
    for inst in [*batch_at, *replace_at, *call] {
        assert!(dom.dominates(body, block_of(inst), &f.layout));
        assert!(!dom.dominates(stopping, block_of(inst), &f.layout));
    }
    let cancel_drops: Vec<_> = drops.iter().filter(|(i, _)| block_of(*i) == stopping).collect();
    let [(release_cancel, cancel_owner)] = cancel_drops.as_slice()
        else { panic!("poll must release only the outer owner before entering any iteration") };
    assert_eq!(definitions(*cancel_owner, *release_cancel), carried);
    let only_call: Vec<_> = f.layout.block_insts(stopping)
        .filter(|&inst| f.dfg.insts[inst].opcode() == Opcode::Call)
        .collect();
    assert_eq!(only_call, [*release_cancel]);
    let cancel_jump = f.layout.last_inst(stopping).unwrap();
    assert_eq!(f.dfg.insts[cancel_jump].opcode(), Opcode::Jump);
    assert!(dom.dominates(*release_cancel, cancel_jump, &f.layout));
    let [cancel_exit] = f.dfg.insts[cancel_jump]
        .branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables)
        else { panic!("cancel cleanup must lead only to its own exit") };
    let cancel_exit = cancel_exit.block(&f.dfg.value_lists);
    let cancel_preds: Vec<_> = cfg.pred_iter(cancel_exit).filter(|p| dom.is_reachable(p.block))
        .map(|pred| pred.inst).collect();
    assert_eq!(cancel_preds, [cancel_jump]);
    let cancel_ret = f.layout.last_inst(cancel_exit).unwrap();
    assert_ne!(cancel_ret, err_ret);
    assert_ne!(cancel_exit, block_of(*latch));
    assert_eq!(f.dfg.insts[cancel_ret].opcode(), Opcode::Return);
    let [fallback] = f.dfg.inst_args(cancel_ret) else { panic!("expected original typed default") };
    let layout = function.ret.direct_inline_sum().expect("checked Result ABI layout");
    assert_eq!(layout.carrier(), wang_core::types::SumCarrier::SplitU64);
    let expected_register = inline_sum::register(layout).ir();
    assert_eq!(expected_register, types::I32X4);
    assert_eq!(f.signature.returns.len(), 1);
    assert_eq!(f.signature.returns[0].value_type, expected_register);
    // emit_default_return uses zero_value for the private split Result
    // carrier: all lanes are the same canonical I32 zero, not a scalar word.
    let fallback = f.dfg.resolve_aliases(*fallback);
    assert_eq!(f.dfg.value_type(fallback), expected_register);
    let ValueDef::Result(splat, _) = f.dfg.value_def(fallback)
        else { panic!("fallback vector must come from the typed zero producer") };
    assert_eq!(f.dfg.insts[splat].opcode(), Opcode::Splat);
    let [word] = f.dfg.inst_args(splat) else { panic!("zero vector must splat one word") };
    let word = f.dfg.resolve_aliases(*word);
    assert_eq!(f.dfg.value_type(word), types::I32);
    let ValueDef::Result(zero, _) = f.dfg.value_def(word)
        else { panic!("zero lane must be a checked integer constant") };
    assert!(matches!(f.dfg.insts[zero], InstructionData::UnaryImm { opcode: Opcode::Iconst, imm }
        if imm.bits() == 0));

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

    assert_eq!((returns.len(), drops.len()), (3, 6));
    let natural: Vec<_> = returns.iter().copied().filter(|&ret| ret != err_ret && ret != cancel_ret).collect();
    let [exit] = natural.as_slice() else { panic!("one natural/exhausted return required") };
    assert!(dom.dominates(exhausted, block_of(*exit), &f.layout));
    let final_drops: Vec<_> = drops.iter().filter(|(i, _)| block_of(*i) == block_of(*exit)).collect();
    let [(release_final, outer_arg)] = final_drops.as_slice()
        else { panic!("natural or empty exit must release only the final outer owner") };
    assert_eq!(definitions(*outer_arg, *release_final), carried);
    assert!(dom.dominates(*release_final, *exit, &f.layout));
}
