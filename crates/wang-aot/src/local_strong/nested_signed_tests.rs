//! Checked-only refusal controls and the real structured Win64 CFG.
use super::*;
use crate::tests::in_memory_build;

const FIXTURE: &str = include_str!("../../../../tests/fixtures/range-result-nested-signed-zones.wang");

fn plan(build: &Build) -> Option<Box<Plan>> {
    let p = build.program.as_ref();
    let f = &p.functions["m0::collect_zones"];
    Plan::checked(p, f, executable_body(p, f).unwrap().unwrap())
}

#[test]
fn nested_signed_owner_range_proves_both_ranges_and_the_same_inner_site() {
    let build = in_memory_build(FIXTURE);
    let p = build.program.as_ref();
    let f = &p.functions["m0::collect_zones"];
    let body = executable_body(p, f).unwrap().unwrap();
    let checked = NestedSigned::checked(p, f.body.as_ref().unwrap(), body).unwrap();
    assert_ne!(checked.outer.id, checked.inner.id);
    assert_ne!(checked.outer.endpoints, checked.inner.endpoints);
    let actual = plan(&build).expect("checked nested, local Result owner plan");
    assert_eq!((actual.bindings.len(), actual.writes.len()), (3, 1));
}

#[test]
fn nested_signed_owner_range_other_width_or_third_level_gains_no_plan() {
    fn edit(source: &str, old: &str, new: &str) -> String {
        assert_eq!(source.matches(old).count(), 1);
        source.replacen(old, new, 1)
    }
    let narrower = edit(FIXTURE, "first_slot: int64, last_slot: int64,",
        "first_slot: int32, last_slot: int32,");
    let narrower = edit(&narrower, "fail_zone: int64, fail_slot: int64,", "fail_zone: int64, fail_slot: int32,");
    let third = edit(FIXTURE, "        for slot in first_slot..last_slot {",
        "        for layer in lo..hi {\n        for slot in first_slot..last_slot {");
    let third = edit(&third, "        AssertEq(row_view.StrongCount(), 1);",
        "        }\n        AssertEq(row_view.StrongCount(), 1);");
    for source in [narrower, third] {
        // Both are lawful Wang source. Never send either to a backend.
        assert!(plan(&in_memory_build(&source)).is_none());
    }
}

#[cfg(all(target_os = "windows", target_env = "msvc", target_arch = "x86_64"))]
#[test]
fn nested_signed_owner_range_emits_exact_cleanup_for_inner_jump_and_result() {
    use cranelift_codegen::dominator_tree::DominatorTree;
    use cranelift_codegen::flowgraph::ControlFlowGraph;
    use cranelift_codegen::ir::{Block, ExternalName, Function, Inst, InstructionData, Opcode, ValueDef};

    let build = in_memory_build(FIXTURE);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let key = "m0::collect_zones";
    let function = compiler.program.functions[key].clone();
    let (id, sig) = compiler.funcs[key].clone();
    let helper = compiler.funcs["m0::accept_slot"].0.as_u32();
    let mut f = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
    let mut ctx = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut f, &mut ctx);
    compiler.compile_function_body(&mut builder, &mut FnState::new(), &function, None).unwrap();
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());
    let real = |r| match r {
        RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap().as_u32(),
        RuntimeId::Bound(id) => id.as_u32(),
    };
    let cancel = real(compiler.runtime.cancel_check);
    let own = real(compiler.runtime.own_call);
    let cfg = ControlFlowGraph::with_function(&f);
    let dom = DominatorTree::with_function(&f, &cfg);
    let dfg = &f.dfg;
    let block_of = |i| f.layout.inst_block(i).unwrap();
    let dests = |i: Inst| dfg.insts[i].branch_destination(&dfg.jump_tables, &dfg.exception_tables);
    let targets = |i| dests(i).iter().map(|j| j.block(&dfg.value_lists)).collect::<Vec<_>>();
    let definition = |v| match dfg.value_def(dfg.resolve_aliases(v)) {
        ValueDef::Result(i, _) => i,
        _ => panic!("expected actual instruction result"),
    };
    let callees = |i| {
        let InstructionData::Call { func_ref, .. } = &dfg.insts[i] else { return None };
        let ExternalName::User(key) = &dfg.ext_funcs[*func_ref].name else { return None };
        Some(f.params.user_named_funcs()[*key].index)
    };
    let own_op = |i, op| callees(i) == Some(own)
        && matches!(dfg.insts[definition(dfg.inst_args(i)[0])],
            InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } if imm.bits() == op);
    let exact_origins_from = |v, leaves: &[Value], within: Option<Block>| {
        // A reachable header phi may carry itself. All reachable leaves must
        // be actual owner values, and each phi must reach such a leaf.
        // For an iteration owner, also reject transport through a block
        // outside the dominating acquisition, including the prior iteration.
        let mut pending = vec![v];
        let mut seen = HashSet::new();
        let mut edges = Vec::new();
        let mut anchored: HashSet<_> = leaves.iter().map(|&v| dfg.resolve_aliases(v)).collect();
        while let Some(v) = pending.pop() {
            let v = dfg.resolve_aliases(v);
            if !seen.insert(v) || anchored.contains(&v) { continue; }
            let ValueDef::Param(block, slot) = dfg.value_def(v) else { return false; };
            if within.is_some_and(|region| !dom.dominates(region, block, &f.layout)) {
                return false;
            }
            let mut any = false;
            for pred in cfg.pred_iter(block).filter(|p| dom.is_reachable(p.block)) {
                if within.is_some_and(|region| !dom.dominates(region, pred.block, &f.layout)) {
                    return false;
                }
                let mut matched = false;
                for edge in dests(pred.inst) {
                    if edge.block(&dfg.value_lists) != block { continue; }
                    let Some(BlockArg::Value(input)) = edge.args(&dfg.value_lists).nth(slot)
                        else { return false; };
                    let incoming = dfg.resolve_aliases(input);
                    pending.push(incoming);
                    edges.push((v, incoming));
                    matched = true;
                }
                if !matched { return false; }
                any = true;
            }
            if !any { return false; }
        }
        loop {
            let n = anchored.len();
            for &(value, input) in &edges {
                if anchored.contains(&input) { anchored.insert(value); }
            }
            if anchored.len() == n { return seen.is_subset(&anchored); }
        }
    };
    let exact_origins = |v, leaves: &[Value]| exact_origins_from(v, leaves, None);
    let all: Vec<_> = f.layout.blocks().filter(|&b| dom.is_reachable(b))
        .flat_map(|b| f.layout.block_insts(b)).collect();
    let calls = |id| all.iter().copied().filter(|&i| callees(i) == Some(id)).collect::<Vec<_>>();
    let invocation = calls(helper);
    let [invocation] = invocation.as_slice() else { panic!("unique static Result helper") };
    let polls = calls(cancel);
    assert_eq!(polls.len(), 2);
    let mut loops = Vec::new();
    for &inst in &all {
        if dfg.insts[inst].opcode() != Opcode::Jump { continue; }
        for header in targets(inst) {
            if dom.dominates(header, block_of(inst), &f.layout) {
                loops.push((header, inst));
            }
        }
    }
    let [(a, a_latch), (b, b_latch)] = loops.as_slice() else { panic!("two actual latches") };
    let (outer, outer_latch, inner, inner_latch) = if dom.dominates(*a, *b, &f.layout) {
        (*a, *a_latch, *b, *b_latch)
    } else {
        assert!(dom.dominates(*b, *a, &f.layout));
        (*b, *b_latch, *a, *a_latch)
    };
    assert_ne!(outer, inner);
    let header = |loop_head, latch| {
        let branch = f.layout.last_inst(loop_head).unwrap();
        let cmp = definition(dfg.inst_args(branch)[0]);
        assert_eq!(block_of(cmp), loop_head);
        assert_eq!(dfg.insts[cmp].cond_code(), Some(IntCC::SignedLessThan));
        let cursor = dfg.resolve_aliases(dfg.inst_args(cmp)[0]);
        let ValueDef::Param(owner_head, slot) = dfg.value_def(cursor)
            else { panic!("range cursor is the checked header phi") };
        assert_eq!(owner_head, loop_head);
        let [back] = dests(latch) else { panic!("one actual latch destination") };
        assert_eq!(back.block(&dfg.value_lists), loop_head);
        let Some(BlockArg::Value(next)) = back.args(&dfg.value_lists).nth(slot)
            else { panic!("loop latch supplies its cursor") };
        let add = definition(next);
        assert_eq!(block_of(add), block_of(latch));
        assert_eq!(dfg.insts[add].opcode(), Opcode::Iadd);
        let [from, by] = dfg.inst_args(add) else { panic!("cursor increment") };
        assert!(exact_origins(*from, &[cursor]));
        assert!(matches!(dfg.insts[definition(*by)], InstructionData::UnaryImm { opcode: Opcode::Iconst, imm }
            if imm.bits() == 1 && dfg.value_type(*by) == types::I64));
        let edges = targets(branch);
        let [enter, exit] = edges.as_slice() else { panic!("range true/false") };
        let poll: Vec<_> = polls.iter().filter(|&&i| block_of(i) == *enter).copied().collect();
        let [poll] = poll.as_slice() else { panic!("true range edge polls once") };
        let poll_branch = f.layout.last_inst(*enter).unwrap();
        let cmp = definition(dfg.inst_args(poll_branch)[0]);
        assert_eq!(dfg.insts[cmp].cond_code(), Some(IntCC::NotEqual));
        assert_eq!(dfg.resolve_aliases(dfg.inst_args(cmp)[0]), dfg.inst_results(*poll)[0]);
        let edges = targets(poll_branch);
        let [cancelled, body] = edges.as_slice() else { panic!("poll cancel/body") };
        (*exit, *cancelled, *body)
    };
    let (outer_exit, outer_cancel, outer_body) = header(outer, outer_latch);
    let (inner_exit, inner_cancel, inner_body) = header(inner, inner_latch);
    assert!(dom.dominates(outer_body, inner, &f.layout));
    assert!(dom.dominates(inner_body, block_of(*invocation), &f.layout));

    let allocs: Vec<_> = all.iter().copied().filter(|&i| own_op(i, 220)).collect();
    let [root, row, item, replacement] = allocs.as_slice()
        else { panic!("root, row, item and new root owner") };
    assert!(!dom.dominates(outer, block_of(*root), &f.layout));
    assert!(dom.dominates(outer_body, block_of(*row), &f.layout));
    assert!(!dom.dominates(inner, block_of(*row), &f.layout));
    assert!(dom.dominates(inner_body, block_of(*item), &f.layout));
    assert!(dom.dominates(*item, *replacement, &f.layout));
    assert!(dom.dominates(*replacement, *invocation, &f.layout));
    let value = |i| dfg.inst_results(i)[0];
    let initial = value(*root);
    let current = value(*replacement);
    let this_iteration = |handle, allocation: Inst, egress: Block| {
        let block = block_of(allocation);
        dom.dominates(allocation, f.layout.last_inst(egress).unwrap(), &f.layout)
            && exact_origins_from(handle, &[value(allocation)], Some(block))
    };

    let result = f.layout.last_inst(block_of(*invocation)).unwrap();
    let edges = targets(result);
    let [err, ok] = edges.as_slice() else { panic!("checked Err / Ok branches") };
    assert_eq!(dfg.insts[f.layout.last_inst(*err).unwrap()].opcode(), Opcode::Return);
    assert!(!dom.dominates(*err, block_of(inner_latch), &f.layout)
        && !dom.dominates(*err, block_of(outer_latch), &f.layout));
    let releases = |block| f.layout.block_insts(block).filter(|&i| own_op(i, 222))
        .map(|i| dfg.resolve_aliases(dfg.inst_args(i)[1])).collect::<Vec<_>>();
    let err_drops = releases(*err);
    let [err_item, err_row, err_root] = err_drops.as_slice()
        else { panic!("Err must release exactly item, row, and the replaced root") };
    assert!(this_iteration(*err_item, *item, *err));
    assert!(this_iteration(*err_row, *row, *err));
    assert_eq!(*err_root, current);

    let inner_step = block_of(inner_latch);
    let inner_preds: Vec<_> = cfg.pred_iter(inner_step).filter(|p| dom.is_reachable(p.block)).collect();
    assert_eq!(inner_preds.len(), 2); // direct continue and normal loop-body exit
    let mut continues = 0;
    for pred in inner_preds {
        assert_eq!(targets(pred.inst), [inner_step]);
        let drops = releases(pred.block);
        let [item_edge] = drops.as_slice() else { panic!("inner latch edge must drop only the item") };
        assert!(this_iteration(*item_edge, *item, pred.block));
        if !dom.dominates(*ok, pred.block, &f.layout) { continues += 1; }
    }
    assert_eq!(continues, 1);
    let inner_breaks: Vec<_> = cfg.pred_iter(inner_exit).filter(|p|
        dom.is_reachable(p.block) && p.block != inner
    ).collect();
    let [exit] = inner_breaks.as_slice() else { panic!("one checked break to inner exit") };
    assert!(dom.dominates(*ok, exit.block, &f.layout));
    assert_eq!(targets(exit.inst), [inner_exit]);
    let break_drops = releases(exit.block);
    let [break_item] = break_drops.as_slice() else { panic!("inner break must drop only the item") };
    assert!(this_iteration(*break_item, *item, exit.block));

    assert_eq!(releases(block_of(outer_latch)), Vec::<Value>::new());
    let outer_preds: Vec<_> = cfg.pred_iter(block_of(outer_latch)).filter(|p| dom.is_reachable(p.block)).collect();
    let [row_end] = outer_preds.as_slice() else { panic!("one normal row cleanup") };
    assert!(dom.dominates(inner_exit, row_end.block, &f.layout));
    let row_drops = releases(row_end.block);
    let [last_row] = row_drops.as_slice() else { panic!("outer latch edge must drop only the row") };
    assert!(this_iteration(*last_row, *row, row_end.block));

    let carried = [initial, current];
    let outer_cancel_drops = releases(outer_cancel);
    let [outer_root] = outer_cancel_drops.as_slice() else { panic!("outer poll precedes row allocation") };
    assert!(exact_origins(*outer_root, &carried));
    let inner_cancel_drops = releases(inner_cancel);
    let [cancel_row, inner_root] = inner_cancel_drops.as_slice()
        else { panic!("inner poll sees the row but precedes item allocation") };
    assert!(this_iteration(*cancel_row, *row, inner_cancel));
    assert!(exact_origins(*inner_root, &carried));
    let exits: Vec<_> = all.iter().copied().filter(|&i|
        dfg.insts[i].opcode() == Opcode::Return && dom.dominates(outer_exit, block_of(i), &f.layout)
    ).collect();
    let [finish] = exits.as_slice() else { panic!("one natural outer exit") };
    let roots = releases(block_of(*finish));
    let [root] = roots.as_slice() else { panic!("only root owner survives outer exit") };
    assert!(exact_origins(*root, &carried));
    let shared_cancel = |block| targets(f.layout.last_inst(block).unwrap());
    let cancel_target = shared_cancel(outer_cancel);
    assert_eq!(shared_cancel(inner_cancel), cancel_target);
    assert_ne!(cancel_target, [outer_exit]);
    let [cancel_target] = cancel_target.as_slice() else { panic!("typed common cancellation") };
    let cancelled_ret = f.layout.last_inst(*cancel_target).unwrap();
    assert_eq!(dfg.insts[cancelled_ret].opcode(), Opcode::Return);
    let layout = function.ret.direct_inline_sum().unwrap();
    assert_eq!(dfg.value_type(dfg.inst_args(cancelled_ret)[0]), inline_sum::register(layout).ir());
}
