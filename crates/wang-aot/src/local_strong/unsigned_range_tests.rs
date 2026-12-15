//! Source checks and actual non-executed compiler output for this private proof.
use super::*;
use crate::tests::in_memory_build;

const SOURCE: &str = include_str!("../../../../tests/fixtures/range-result-unsigned-zones.wang");
const CASES: [(&str, UIntTy); 2] = [("collect_u32", UIntTy::U32), ("collect_u64", UIntTy::U64)];

fn checked(build: &Build, name: &str) -> bool {
    let p = build.program.as_ref();
    let f = &p.functions[&format!("m0::{name}")];
    let body = executable_body(p, f).unwrap().unwrap();
    Plan::checked(p, f, body).is_some()
}

#[test]
fn unsigned_owner_range_admits_only_the_checked_site_in_each_width() {
    let build = in_memory_build(SOURCE);
    let p = build.program.as_ref();
    for (name, width) in CASES {
        let f = &p.functions[&format!("m0::{name}")];
        let body = executable_body(p, f).unwrap().unwrap();
        let proof = UnsignedRange::checked(p, f, f.body.as_ref().unwrap(), body)
            .unwrap_or_else(|| panic!("missing exact proof for {name}"));
        assert_eq!(proof.width, width);
        assert_ne!(proof.start, proof.end);
        assert_ne!(proof.operands[0], proof.operands[1]);
        assert!(checked(&build, name), "full Result/owner proof for {name}");
    }
}

#[test]
fn unsigned_owner_range_rejects_other_checked_unsigned_reads_without_execution() {
    let source = SOURCE.split_once("fn collect_u64(").unwrap().0;
    let edit = |old: &str, new: &str| {
        assert_eq!(source.matches(old).count(), 1);
        source.replacen(old, new, 1)
    };
    let pred = "i != fail_at";
    let bind = "        let accepted = Result.Try(";
    for (reason, text) in [
        ("formals without cursor", edit(pred, "lo != fail_at")),
        ("arithmetic cursor", edit(pred, "(i + 1) != fail_at")),
        ("not a direct edge bound", edit("for i in lo..end {", "for i in lo..(end - 1) {")),
        ("unused formal", edit("fail_at: uint32)", "fail_at: uint32, extra: uint32)")),
        ("shadowed cursor", edit(bind, &format!("        let i: uint32 = fail_at;\n{bind}"))),
        ("extra unsigned use", edit(bind, &format!("        Assert(i != fail_at);\n{bind}"))),
    ] {
        let build = in_memory_build(&(text + "\nfn main() {}"));
        assert!(!checked(&build, "collect_u32"), "{reason}");
    }
}

#[cfg(all(target_os = "windows", target_env = "msvc", target_arch = "x86_64"))]
#[test]
fn unsigned_owner_range_emits_actual_unsigned_cursor_and_exact_bool_argument() {
    use cranelift_codegen::dominator_tree::DominatorTree;
    use cranelift_codegen::flowgraph::ControlFlowGraph;
    use cranelift_codegen::ir::{ExternalName, Function, Inst, InstructionData, Opcode, ValueDef};

    let build = in_memory_build(SOURCE);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    // Every reachable input must carry the same original SSA word. A loop
    // phi may carry itself, but no cycle qualifies without an anchored input.
    fn only_anchored_origin(func: &Function, cfg: &ControlFlowGraph, dom: &DominatorTree,
        value: Value, expected: Value) -> bool
    {
        let dfg = &func.dfg;
        let expected = dfg.resolve_aliases(expected);
        let mut pending = vec![value];
        let mut seen = HashSet::new();
        let mut edges = Vec::new();
        while let Some(value) = pending.pop() {
            let value = dfg.resolve_aliases(value);
            if !seen.insert(value) || value == expected { continue; }
            let ValueDef::Param(block, ordinal) = dfg.value_def(value) else { return false; };
            if !dom.is_reachable(block) { return false; }
            let mut has_predecessor = false;
            for pred in cfg.pred_iter(block).filter(|p| dom.is_reachable(p.block)) {
                let mut has_edge = false;
                for target in dfg.insts[pred.inst]
                    .branch_destination(&dfg.jump_tables, &dfg.exception_tables)
                {
                    if target.block(&dfg.value_lists) != block { continue; }
                    let Some(BlockArg::Value(incoming)) = target.args(&dfg.value_lists).nth(ordinal)
                        else { return false; };
                    let incoming = dfg.resolve_aliases(incoming);
                    edges.push((value, incoming));
                    pending.push(incoming);
                    has_edge = true;
                }
                if !has_edge { return false; }
                has_predecessor = true;
            }
            if !has_predecessor { return false; }
        }

        let mut anchored = HashSet::from([expected]);
        loop {
            let prior = anchored.len();
            for &(value, incoming) in &edges {
                if anchored.contains(&incoming) { anchored.insert(value); }
            }
            if anchored.len() == prior { return seen.is_subset(&anchored); }
        }
    }

    let runtime_id = |compiler: &AotCompiler<'_>, id| match id {
        RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap().as_u32(),
        RuntimeId::Bound(id) => id.as_u32(),
    };
    for ((name, _), helper, cmp_kind, cursor_first) in [
        (CASES[0], "m0::allow_batch", IntCC::NotEqual, true),
        (CASES[1], "m0::stop_batch", IntCC::Equal, false),
    ] {
        let key = format!("m0::{name}");
        let function = compiler.program.functions[&key].clone();
        let (id, sig) = compiler.funcs[&key].clone();
        let helper = compiler.funcs[helper].0.as_u32();
        let mut func = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut ctx = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut func, &mut ctx);
        compiler.compile_function_body(&mut builder, &mut FnState::new(), &function, None)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());
        let cancel = runtime_id(&compiler, compiler.runtime.cancel_check);
        let own = runtime_id(&compiler, compiler.runtime.own_call);

        let cfg = ControlFlowGraph::with_function(&func);
        let dom = DominatorTree::with_function(&func, &cfg);
        let dfg = &func.dfg;
        let block_of = |i| func.layout.inst_block(i).unwrap();
        let ends = |i: Inst| dfg.insts[i].branch_destination(&dfg.jump_tables, &dfg.exception_tables);
        let branches = |i: Inst| ends(i).iter().map(|dest| dest.block(&dfg.value_lists)).collect::<Vec<_>>();
        let def = |v| match dfg.value_def(dfg.resolve_aliases(v)) {
            ValueDef::Result(i, _) => i,
            _ => panic!("{name}: SSA value should be an instruction result"),
        };
        let call_id = |i| {
            let InstructionData::Call { func_ref, .. } = &dfg.insts[i] else { return None };
            let ExternalName::User(key) = &dfg.ext_funcs[*func_ref].name else { return None };
            Some(func.params.user_named_funcs()[*key].index)
        };
        let entry = func.layout.entry_block().unwrap();
        let [low, upper, threshold] = dfg.block_params(entry) else { panic!("{name}: exact source signature") };
        let layout = function.ret.direct_inline_sum().expect("same checked scalar Result");
        assert_eq!(func.signature.returns.len(), 1);
        assert_eq!(func.signature.returns[0].value_type, inline_sum::register(layout).ir());
        let all: Vec<_> = func.layout.blocks().filter(|&blk| dom.is_reachable(blk))
            .flat_map(|blk| func.layout.block_insts(blk)).collect();
        let unique_call = |id| {
            let calls: Vec<_> = all.iter().copied().filter(|i| call_id(*i) == Some(id)).collect();
            let [i] = calls.as_slice() else { panic!("{name}: issue exactly one checked call to {id}") };
            *i
        };
        let invocation = unique_call(helper);
        let poll = unique_call(cancel);
        let branches_to_poll: Vec<_> = cfg.pred_iter(block_of(poll))
            .filter(|p| dom.is_reachable(p.block)).collect();
        let [pred] = branches_to_poll.as_slice() else { panic!("{name}: unique true edge polls") };
        let [enter, exhausted] = branches(pred.inst)[..] else { panic!("{name}: range branch") };
        assert_eq!(enter, block_of(poll));
        let compare = def(dfg.inst_args(pred.inst)[0]);
        assert_eq!(block_of(compare), pred.block);
        assert_eq!(dfg.insts[compare].cond_code(), Some(IntCC::UnsignedLessThan));
        let [cursor, limit] = dfg.inst_args(compare) else { panic!("{name}: range operands") };
        let cursor = dfg.resolve_aliases(*cursor);
        assert_eq!(dfg.resolve_aliases(*limit), *upper);
        let ValueDef::Param(header, slot) = dfg.value_def(cursor)
            else { panic!("{name}: cursor must be a header value") };
        assert_eq!(header, pred.block);
        let mut cursor_init = None;
        let mut cursor_step = None;
        for incoming in cfg.pred_iter(header).filter(|p| dom.is_reachable(p.block)) {
            let [dest] = ends(incoming.inst) else { panic!("{name}: predecessor must jump") };
            assert_eq!(dest.block(&dfg.value_lists), header);
            let Some(BlockArg::Value(v)) = dest.args(&dfg.value_lists).nth(slot)
                else { panic!("{name}: paired cursor argument") };
            if dom.dominates(header, incoming.block, &func.layout) {
                assert!(cursor_step.replace(v).is_none());
            } else {
                assert!(cursor_init.replace(v).is_none());
            }
        }
        assert_eq!(cursor_init.map(|v| dfg.resolve_aliases(v)), Some(*low));
        let advance = def(cursor_step.unwrap());
        assert_eq!(dfg.insts[advance].opcode(), Opcode::Iadd);
        let [old, one] = dfg.inst_args(advance) else { panic!("{name}: one cursor step") };
        assert_eq!(dfg.resolve_aliases(*old), cursor);
        assert!(matches!(dfg.insts[def(*one)], InstructionData::UnaryImm { opcode: Opcode::Iconst, imm }
            if imm.bits() == 1 && dfg.value_type(*one) == types::I64));

        let [boolean, _] = dfg.inst_args(invocation) else { panic!("{name}: first helper operand is Bool") };
        let cmp = def(*boolean);
        assert_eq!(dfg.insts[cmp].cond_code(), Some(cmp_kind));
        let expected = if cursor_first { [cursor, *threshold] } else { [*threshold, cursor] };
        let [left, right] = dfg.inst_args(cmp) else { panic!("{name}: two comparison operands"); };
        for (arg, origin) in [*left, *right].into_iter().zip(expected) {
            assert!(only_anchored_origin(&func, &cfg, &dom, arg, origin),
                "{name}: comparison input {arg} does not have sole SSA origin {origin}");
        }

        let poll_branch = func.layout.last_inst(block_of(poll)).unwrap();
        let flag = def(dfg.inst_args(poll_branch)[0]);
        assert_eq!(dfg.insts[flag].cond_code(), Some(IntCC::NotEqual));
        let [active, _] = dfg.inst_args(flag) else { panic!("{name}: original runtime poll flag") };
        assert_eq!(dfg.resolve_aliases(*active), dfg.inst_results(poll)[0]);
        let [cancelled, entering] = branches(poll_branch)[..] else { panic!("{name}: poll edges") };
        assert!(dom.dominates(entering, block_of(invocation), &func.layout));
        let result_branch = func.layout.last_inst(block_of(invocation)).unwrap();
        let [err, ok] = branches(result_branch)[..] else { panic!("{name}: result edges") };
        assert!(dom.dominates(ok, block_of(advance), &func.layout));
        assert_eq!(dfg.insts[func.layout.last_inst(err).unwrap()].opcode(), Opcode::Return);

        let own_op = |i, op| call_id(i) == Some(own)
            && matches!(dfg.insts[def(dfg.inst_args(i)[0])],
                InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } if imm.bits() == op);
        let starts: Vec<_> = all.iter().copied().filter(|&i| own_op(i, 220)).collect();
        let [initial, batch, replacement] = starts.as_slice()
            else { panic!("{name}: root owner, iteration owner, then real replacement") };
        assert!(!dom.dominates(header, block_of(*initial), &func.layout));
        assert!(dom.dominates(entering, block_of(*batch), &func.layout));
        assert!(dom.dominates(*batch, *replacement, &func.layout));
        assert!(dom.dominates(*replacement, invocation, &func.layout));
        let batch = dfg.inst_results(*batch)[0];
        let current = dfg.inst_results(*replacement)[0];
        let releases = |block| func.layout.block_insts(block).filter(|&i| own_op(i, 222))
            .map(|i| dfg.resolve_aliases(dfg.inst_args(i)[1])).collect::<Vec<_>>();
        assert_eq!(releases(err), [batch, current]);
        assert_eq!(releases(cancelled).len(), 1);
        let natural: Vec<_> = all.iter().copied().filter(|&i|
            dfg.insts[i].opcode() == Opcode::Return && dom.dominates(exhausted, block_of(i), &func.layout)
        ).collect();
        let [exit] = natural.as_slice() else { panic!("{name}: one exhausted exit") };
        assert_eq!(releases(block_of(*exit)).len(), 1);
        let ok_releases: Vec<_> = func.layout.blocks().filter(|&blk| dom.dominates(ok, blk, &func.layout))
            .flat_map(releases).collect();
        assert_eq!(ok_releases, [batch]);
    }
}
