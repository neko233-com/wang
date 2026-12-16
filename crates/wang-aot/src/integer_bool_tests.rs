//! Win64 CLIF evidence from checked source; does not launch a program.
use super::*;
use cranelift_codegen::ir::{Function, InstructionData, Opcode, ValueDef};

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
        // Follow the returned value, not any incidental cancellation-gate
        // compare. This Cranelift uses icmp with a separate zero iconst.
        let returned = function.layout.blocks()
            .flat_map(|block| function.layout.block_insts(block))
            .filter(|&inst| function.dfg.insts[inst].opcode() == Opcode::Return)
            .filter_map(|inst| {
                let &[value] = function.dfg.inst_args(inst) else { return None; };
                let value = function.dfg.resolve_aliases(value);
                let ValueDef::Result(compare, _) = function.dfg.value_def(value) else { return None; };
                let InstructionData::IntCompare { opcode: Opcode::Icmp, cond: IntCC::NotEqual, args } =
                    &function.dfg.insts[compare] else { return None; };
                Some((value, args[0], args[1]))
            }).collect::<Vec<_>>();
        let [(result, input, zero)] = returned.as_slice() else { panic!("{function}"); };
        assert_eq!(function.dfg.value_type(*result), types::I8, "{function}");
        assert_eq!(function.dfg.value_type(*input), types::I64, "{function}");
        let ValueDef::Result(zero, _) = function.dfg.value_def(function.dfg.resolve_aliases(*zero))
            else { panic!("{function}"); };
        assert!(matches!(&function.dfg.insts[zero],
            InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } if imm.bits() == 0), "{function}");
    }
}

#[test]
fn integer_bool_lowering_refuses_untagged_native_erasure() {
    for body in [
        "return n as bool;",
        "let value = n as bool; return value;",
        "let value: any = n as bool; return value;",
    ] {
        let source = format!(
            "fn erased(n: int32) -> any {{ {body} }} fn main() {{ Assert(erased(256) as bool); }}",
        );
        let issue = lower(&source, "erased").unwrap_err();
        assert_eq!(issue, ANY_BOOL_ERROR, "{body}");
    }
}
