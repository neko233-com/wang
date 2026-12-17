//! Native structural checks of the exact ordinary Windows contract fixture.
use super::*;
use cranelift_codegen::control::ControlPlane;
use cranelift_codegen::ir::{Function, InstructionData, Opcode, ValueDef};
use cranelift_codegen::{isa, Context};

const SAMPLE: &str = include_str!("../../../../tests/fixtures/simd-windows-contract.wang");

fn lower(compiler: &mut AotCompiler<'_>, name: &str) -> Function {
    let key = format!("m{}::{name}", compiler.program.entry);
    let f = compiler.program.functions[&key].clone();
    let (id, signature) = compiler.funcs[&key].clone();
    let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), signature);
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut body, &mut context);
    compiler.compile_function_body(&mut builder, &mut FnState::new(), &f, None).unwrap();
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());
    body
}

fn instructions(body: &Function) -> impl Iterator<Item = cranelift_codegen::ir::Inst> + '_ {
    body.layout.blocks().flat_map(move |block| body.layout.block_insts(block))
}

#[test]
fn stock_windows_simd_contract_kernels_are_unboxed_and_the_full_store_is_guarded() {
    let build = crate::tests::in_memory_build(SAMPLE);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    assert!(compiler.self_link_win64, "ordinary default Win64, with no WANG_AOT_CC");
    let baseline = isa::lookup(compiler.module.isa().triple().clone()).unwrap()
        .finish(settings::Flags::new(settings::builder())).unwrap();
    let cases = [
        ("integer_kernel", types::I32X4, 2, types::I32X4, &[(Opcode::Imul, 1), (Opcode::Iadd, 1)][..]),
        ("float_kernel", types::F32X4, 3, types::F32X4,
            &[(Opcode::Fmul, 1), (Opcode::Fadd, 1), (Opcode::Bitselect, 2)][..]),
        ("integer_sum", types::I32X4, 1, types::I64,
            &[(Opcode::SwidenLow, 1), (Opcode::SwidenHigh, 1), (Opcode::Iadd, 2), (Opcode::Extractlane, 1)][..]),
    ];
    for (name, parameter, arity, result, expected) in cases {
        let body = lower(&mut compiler, name);
        assert_eq!(body.signature.params.len(), arity);
        assert!(body.signature.params.iter().all(|p| p.value_type == parameter));
        assert_eq!(body.signature.returns.len(), 1);
        assert_eq!(body.signature.returns[0].value_type, result);
        let ops: Vec<_> = instructions(&body).map(|inst| body.dfg.insts[inst].opcode()).collect();
        assert!(!ops.iter().any(|op| matches!(*op, Opcode::Call | Opcode::CallIndirect | Opcode::Load | Opcode::Store)),
            "{name}: no heap, helper or caller buffer access in a register kernel");
        assert!(!ops.contains(&Opcode::Insertlane));
        if result.is_vector() { assert!(!ops.contains(&Opcode::Extractlane)); }
        for &(op, count) in expected {
            assert_eq!(ops.iter().filter(|&&actual| actual == op).count(), count, "{name}: {op:?}");
        }
        let mut context = Context::for_function(body);
        context.set_disasm(true);
        let code = context.compile(baseline.as_ref(), &mut ControlPlane::default()).unwrap();
        assert!(code.buffer.relocs().is_empty(), "{name}: runtime dependency");
        let listing = code.vcode.as_deref().expect("actual AMD64 emitter listing");
        assert!(!listing.lines().any(|line| line.split_ascii_whitespace().next()
            .is_some_and(|mnemonic| mnemonic.starts_with("call"))), "{listing}");
        assert!(listing.contains("xmm"), "{name}: expected SIMD registers: {listing}");
        if name == "integer_kernel" {
            assert!((listing.contains("pmuludq") || listing.contains("pmulld"))
                && listing.contains("paddd"), "{listing}");
        }
        if name == "integer_sum" { assert!(listing.contains("paddq"), "{listing}"); }
        if name == "float_kernel" {
            assert!(listing.contains("mulps") && listing.contains("addps") && !listing.contains("fmadd"),
                "{listing}");
        }
    }

    // Inspect inert emitted metadata, not an invalid address or test call.
    // Both bound checks must precede the sole payload store and share the
    // failure block, with no truncation of the original checked offset.
    let body = lower(&mut compiler, "write_full");
    let entry = body.layout.entry_block().unwrap();
    let params = body.dfg.block_params(entry);
    let (origin, offset, payload) = (params[0], params[1], params[2]);
    let branches = |block| {
        let inst = body.layout.last_inst(block).expect("bounds branch");
        let InstructionData::Brif { blocks, .. } = body.dfg.insts[inst] else {
            panic!("expected bounds branch");
        };
        blocks.map(|destination| destination.block(&body.dfg.value_lists))
    };
    let [inspect, invalid] = branches(entry);
    let [access, wrong_length] = branches(inspect);
    assert_eq!(invalid, wrong_length);
    assert!(body.layout.block_insts(entry).all(|inst|
        !matches!(body.dfg.insts[inst].opcode(), Opcode::Load | Opcode::Store | Opcode::Ireduce)));
    assert!(body.layout.block_insts(entry).any(|inst| {
        if !matches!(body.dfg.insts[inst], InstructionData::IntCompare {
            cond: IntCC::UnsignedLessThanOrEqual, ..
        }) { return false; }
        let [left, right] = body.dfg.inst_args(inst) else { return false };
        let ValueDef::Result(limit, _) = body.dfg.value_def(*right) else { return false };
        *left == offset && matches!(body.dfg.insts[limit], InstructionData::UnaryImm { imm, .. }
            if imm.bits() == i64::from(i32::MAX))
    }));
    let stores: Vec<_> = instructions(&body).filter(|&inst| body.dfg.insts[inst].opcode() == Opcode::Store).collect();
    let [store] = stores.as_slice() else { panic!("one complete vector store"); };
    assert!(body.layout.block_insts(access).any(|inst| inst == *store));
    let InstructionData::Store { args: [word, address], flags, .. } = body.dfg.insts[*store]
        else { panic!("packed store expected"); };
    assert_eq!(word, payload);
    assert!(!body.dfg.mem_flags[flags].aligned());
    let ValueDef::Result(add, _) = body.dfg.value_def(address) else { panic!("checked address"); };
    assert_eq!(body.dfg.insts[add].opcode(), Opcode::Iadd);
    let [pointer, start] = body.dfg.inst_args(add) else { panic!("base + offset"); };
    assert_eq!(*start, offset);
    let ValueDef::Result(load, _) = body.dfg.value_def(*pointer) else { panic!("checked payload header"); };
    assert_eq!(body.dfg.inst_args(load), [origin]);
}
