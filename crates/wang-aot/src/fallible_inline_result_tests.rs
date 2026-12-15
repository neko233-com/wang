//! Compile the real checked helper without running any Wang code.
use super::*;
use crate::tests::in_memory_build;
use cranelift_codegen::dominator_tree::DominatorTree;
use cranelift_codegen::flowgraph::ControlFlowGraph;
use cranelift_codegen::ir::{Block, ExternalName, Function, Inst, InstructionData, Opcode, ValueDef};
use wang_core::types::{InlineVariant, IntTy, SumPayload};

const CHECKOUT: &str = include_str!("../../../tests/fixtures/scoped-inline-result-checkout.wang");

fn def(f: &Function, value: Value) -> Inst {
    let ValueDef::Result(inst, _) = f.dfg.value_def(f.dfg.resolve_aliases(value)) else {
        panic!("no instruction for {value}");
    };
    inst
}

fn number(f: &Function, value: Value) -> i64 {
    let InstructionData::UnaryImm {
        opcode: Opcode::Iconst,
        imm,
    } = f.dfg.insts[def(f, value)]
    else {
        panic!("not a constant {value}");
    };
    imm.bits()
}

fn unary(f: &Function, value: Value, op: Opcode) -> Value {
    let inst = def(f, value);
    assert_eq!(f.dfg.insts[inst].opcode(), op);
    let &[arg] = f.dfg.inst_args(inst) else {
        panic!("not unary: {inst}");
    };
    f.dfg.resolve_aliases(arg)
}

fn compare(f: &Function, value: Value, cc: IntCC, rhs: i64) -> Value {
    let InstructionData::IntCompare {
        opcode: Opcode::Icmp,
        cond,
        args,
    } = f.dfg.insts[def(f, value)]
    else {
        panic!("not a comparison {value}");
    };
    assert_eq!(cond, cc);
    assert_eq!(number(f, args[1]), rhs);
    f.dfg.resolve_aliases(args[0])
}

fn extracted(f: &Function, value: Value, vector: Value, lane: u8) {
    let InstructionData::BinaryImm8 {
        opcode: Opcode::Extractlane,
        arg,
        imm,
    } = f.dfg.insts[def(f, value)]
    else {
        panic!("not a lane extraction {value}");
    };
    assert_eq!(imm, lane);
    assert_eq!(f.dfg.resolve_aliases(arg), vector);
}

fn packed(f: &Function, value: Value, tag: i64) -> [Value; 2] {
    let mut value = value;
    let mut lanes = Vec::new();
    for lane in [2, 1, 0] {
        let InstructionData::TernaryImm8 {
            opcode: Opcode::Insertlane,
            args,
            imm,
        } = f.dfg.insts[def(f, value)]
        else {
            panic!("not a packed Result {value}");
        };
        assert_eq!(imm, lane);
        lanes.push(f.dfg.resolve_aliases(args[1]));
        value = args[0];
    }
    assert_eq!(number(f, lanes[0]), tag);
    assert_eq!(number(f, unary(f, value, Opcode::Splat)), 0);
    [lanes[2], lanes[1]]
}

fn shifted(f: &Function, value: Value, opcode: Opcode) -> Value {
    let inst = def(f, value);
    assert_eq!(f.dfg.insts[inst].opcode(), opcode);
    let &[input, shift] = f.dfg.inst_args(inst) else {
        panic!("not a shift: {inst}");
    };
    assert_eq!(number(f, shift), 32);
    f.dfg.resolve_aliases(input)
}

fn decoded(f: &Function, value: Value, original: Value) {
    let inst = def(f, value);
    assert_eq!(f.dfg.insts[inst].opcode(), Opcode::Bor);
    let &[hi, lo] = f.dfg.inst_args(inst) else {
        panic!("not a split Result payload: {inst}");
    };
    extracted(f, unary(f, lo, Opcode::Uextend), original, 0);
    extracted(f, unary(f, shifted(f, hi, Opcode::Ishl), Opcode::Uextend), original, 1);
}

#[test]
fn fallible_inline_result_emits_domain_edges_after_runtime_status_and_releases_same_arc() {
    let build = in_memory_build(CHECKOUT);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let quote = compiler.program.functions["m0::quote"].clone();
    assert!(compiler.program.may_unwind_fallible_task(&quote.key));
    assert!(!compiler.checked_leaf_workers.contains(quote.key.as_str()));
    let layout = quote.ret.direct_inline_sum().unwrap();
    assert_eq!(layout.payload_type(InlineVariant::Ok), Some(Type::Int(IntTy::I64)));
    assert_eq!(layout.payload_type(InlineVariant::Err), Some(Type::Int(IntTy::I32)));
    assert!(matches!(layout.payload(InlineVariant::Err), Some(SumPayload::Signed(_))));
    let catalog_id = compiler.funcs["m0::catalog"].0;
    let (id, sig) = compiler.funcs[&quote.key].clone();
    assert_eq!(sig.params[0].value_type, types::I64);
    assert_eq!(sig.returns.len(), 1);
    assert_eq!(sig.returns[0].value_type, types::I32X4);
    let mut f = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut f, &mut context);
    compiler
        .compile_function_body(&mut builder, &mut FnState::new(), &quote, None)
        .unwrap();
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());

    let cfg = ControlFlowGraph::with_function(&f);
    let dom = DominatorTree::with_function(&f, &cfg);
    let insts: Vec<_> = f
        .layout
        .blocks()
        .filter(|&b| dom.is_reachable(b))
        .flat_map(|b| f.layout.block_insts(b))
        .collect();
    let bound = |runtime| match runtime {
        RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap(),
        RuntimeId::Bound(id) => id,
    };
    let called = |inst: Inst| match f.dfg.insts[inst] {
        InstructionData::Call { func_ref, .. } => match &f.dfg.ext_funcs[func_ref].name {
            ExternalName::User(name) => Some(f.params.user_named_funcs()[*name].index),
            _ => None,
        },
        _ => None,
    };
    let exactly = |id: FuncId| {
        let found: Vec<_> = insts.iter().copied().filter(|&i| called(i) == Some(id.as_u32())).collect();
        assert_eq!(found.len(), 1, "{id:?}");
        found[0]
    };
    let own = bound(compiler.runtime.own_call).as_u32();
    let own_op = |i: Inst| (called(i) == Some(own)).then(|| number(&f, f.dfg.inst_args(i)[0]));
    let own_inst = |code| {
        let found: Vec<_> = insts.iter().copied().filter(|&i| own_op(i) == Some(code)).collect();
        assert_eq!(found.len(), 1, "ownership operation {code}");
        found[0]
    };
    let value = |i: Inst| f.dfg.inst_results(i)[0];
    let block = |i: Inst| f.layout.inst_block(i).unwrap();
    let branch = |b: Block| {
        let at = f.layout.last_inst(b).unwrap();
        assert_eq!(f.dfg.insts[at].opcode(), Opcode::Brif);
        let [yes, no] = f.dfg.insts[at].branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables)
            else { panic!("condition not a real two-way branch"); };
        (f.dfg.inst_args(at)[0], yes.block(&f.dfg.value_lists), no.block(&f.dfg.value_lists))
    };
    let return_value = |b: Block| {
        let at = f.layout.last_inst(b).unwrap();
        assert_eq!(f.dfg.insts[at].opcode(), Opcode::Return);
        f.dfg.inst_args(at)[0]
    };
    assert_eq!(insts.iter().filter(|&&i| f.dfg.insts[i].opcode() == Opcode::Return).count(), 3);
    let call = exactly(catalog_id);
    let failure = exactly(bound(compiler.runtime.task_failure_pending));
    let cancel = exactly(bound(compiler.runtime.cancel_check));
    let acquired = own_inst(220);
    let get = own_inst(227);
    let handle = value(acquired);
    // No alternative source or faux result: exact formal, one actual catalog call.
    let entry = f.layout.entry_block().unwrap();
    assert_eq!(f.dfg.inst_args(call), f.dfg.block_params(entry));
    assert!(dom.dominates(acquired, call, &f.layout) && dom.dominates(call, failure, &f.layout));
    let (condition, release_on_failure, check_cancel) = branch(block(call));
    assert_eq!(compare(&f, condition, IntCC::NotEqual, 0), value(failure));
    assert_eq!(check_cancel, block(cancel));
    let (condition, release_on_cancel, check_result) = branch(check_cancel);
    assert_eq!(compare(&f, condition, IntCC::NotEqual, 0), value(cancel));
    let (condition, err, ok) = branch(check_result);
    extracted(&f, compare(&f, condition, IntCC::Equal, 1), value(call), 2);
    assert_ne!(err, ok);
    assert_eq!(block(get), ok);
    assert_eq!(f.dfg.resolve_aliases(f.dfg.inst_args(get)[1]), handle);

    let drop_for = |b: Block| {
        let owned_calls: Vec<_> = f.layout.block_insts(b)
            .filter(|&i| called(i) == Some(own)).collect();
        let drops: Vec<_> = owned_calls.iter().copied().filter(|&i| own_op(i) == Some(222)).collect();
        assert_eq!(drops.len(), 1);
        let drop = drops[0];
        assert_eq!(f.dfg.resolve_aliases(f.dfg.inst_args(drop)[1]), handle);
        assert_eq!(owned_calls, if b == ok { vec![get, drop] } else { vec![drop] });
        drop
    };
    assert_eq!(insts.iter().filter(|&&i| own_op(i) == Some(222)).count(), 4);
    let mut stopped = Vec::new();
    for b in [release_on_failure, release_on_cancel] {
        drop_for(b);
        let at = f.layout.last_inst(b).unwrap();
        assert_eq!(f.dfg.insts[at].opcode(), Opcode::Jump);
        let [dest] = f.dfg.insts[at].branch_destination(&f.dfg.jump_tables, &f.dfg.exception_tables)
            else { panic!("runtime stop must jump to its existing default return"); };
        stopped.push(dest.block(&f.dfg.value_lists));
    }
    assert_ne!(release_on_failure, release_on_cancel);
    assert_eq!(stopped[0], stopped[1]);
    assert_ne!(stopped[0], err);
    assert_ne!(stopped[0], ok);
    assert_eq!(number(&f, unary(&f, return_value(stopped[0]), Opcode::Splat)), 0);

    // Domain Err directly returns its real signed 32-bit payload, not a
    // scheduler failure or a dummy. Both domain returns drop the actual Arc.
    let terminal = |b| {
        let raw = return_value(b);
        let drop = drop_for(b);
        assert!(dom.dominates(def(&f, raw), drop, &f.layout));
        assert!(dom.dominates(drop, f.layout.last_inst(b).unwrap(), &f.layout));
        let expected_calls = if b == ok { 2 } else { 1 };
        assert_eq!(f.layout.block_insts(b)
            .filter(|&i| matches!(f.dfg.insts[i], InstructionData::Call { .. })).count(), expected_calls);
        raw
    };
    let [err_lo, _] = packed(&f, terminal(err), 1);
    let masked = unary(&f, err_lo, Opcode::Ireduce);
    let masking = def(&f, masked);
    assert_eq!(f.dfg.insts[masking].opcode(), Opcode::Band);
    let &[signed, mask] = f.dfg.inst_args(masking) else { panic!("missing int32 representation mask"); };
    assert_eq!(number(&f, mask), i64::from(u32::MAX));
    let narrow = unary(&f, signed, Opcode::Sextend);
    assert_eq!(f.dfg.value_type(narrow), types::I32);
    decoded(&f, unary(&f, narrow, Opcode::Ireduce), value(call));

    let [ok_lo, _] = packed(&f, terminal(ok), 0);
    let hidden = unary(&f, ok_lo, Opcode::Ireduce);
    let mask_at = def(&f, hidden);
    assert_eq!(f.dfg.insts[mask_at].opcode(), Opcode::Band);
    let &[sum, mask] = f.dfg.inst_args(mask_at) else { panic!("missing int64 representation mask"); };
    assert_eq!(number(&f, mask), -1);
    let sum_at = def(&f, sum);
    assert_eq!(f.dfg.insts[sum_at].opcode(), Opcode::Iadd);
    let &[cents, fee] = f.dfg.inst_args(sum_at) else { panic!("missing checkout operands"); };
    assert_eq!(f.dfg.resolve_aliases(fee), value(get));
    decoded(&f, cents, value(call));
}
