//! Win64 CLIF evidence from checked source; does not launch a program.
use super::*;
use cranelift_codegen::ir::{Function, InstructionData, Opcode};

fn lower(source: &str, name: &str) -> Result<Function, String> {
    let build = crate::tests::in_memory_build(source);
    let mut compiler = AotCompiler::new(
        &build, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false,
    )?;
    let key = format!("m0::{name}");
    let f = compiler.program.functions[&key].clone();
    let (id, sig) = compiler.funcs[&key].clone();
    let mut function = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut function, &mut context);
    compiler.compile_function_body(&mut builder, &mut FnState::new(), &f, None)?;
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());
    Ok(function)
}

#[test]
fn integer_bool_lowering_uses_checked_nonzero_not_raw_slot_narrowing() {
    let source = r#"
        fn from_signed(n: int32) -> bool { return n as bool; }
        fn from_unsigned(n: uint64) -> bool { return n as bool; }
        fn main() {
            let max: uint64 = 18446744073709551615;
            Assert(from_signed(-2147483648));
            Assert(from_unsigned(max));
            Assert(!from_unsigned(0));
        }
    "#;
    for name in ["from_signed", "from_unsigned"] {
        let function = lower(source, name).unwrap();
        assert_eq!(function.signature.returns[0].value_type, types::I8);
        let comparisons = function.layout.blocks()
            .flat_map(|b| function.layout.block_insts(b))
            .filter(|&i| matches!(&function.dfg.insts[i], InstructionData::IntCompareImm { opcode, cond, imm, .. }
                if *opcode == Opcode::IcmpImm && *cond == IntCC::NotEqual && imm.bits() == 0))
            .collect::<Vec<_>>();
        assert_eq!(comparisons.len(), 1, "{function}");
        let input = function.dfg.inst_args(comparisons[0])[0];
        assert_eq!(function.dfg.value_type(input), types::I64, "{function}");
    }
}

#[test]
fn integer_bool_lowering_refuses_untagged_native_erasure() {
    let source = r#"
        fn erased(n: int32) -> any { return n as bool; }
        fn main() { Assert(erased(256) as bool); }
    "#;
    let issue = lower(source, "erased").unwrap_err();
    assert!(issue.starts_with("E_NATIVE_ANY_BOOL:"), "{issue}");
}
