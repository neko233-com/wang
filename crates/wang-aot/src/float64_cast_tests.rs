//! Explicit Float64 cast and unsupported dynamic ABI evidence; no native launch.
use super::*;
use cranelift_codegen::ir::{Function, Opcode, ValueDef};

fn lower(source: &str, name: &str) -> Result<Function, String> {
    let build = crate::tests::in_memory_build(source);
    let mut compiler = AotCompiler::new(
        &build, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false,
    )?;
    let key = format!("m0::{name}");
    let f = compiler.program.functions.get(&key).cloned()
        .ok_or_else(|| format!("missing checked fixture function {key}"))?;
    let (id, sig) = compiler.funcs.get(&key).cloned()
        .ok_or_else(|| format!("fixture function {key} is not reachable from main"))?;
    let mut function = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut function, &mut context);
    compiler.compile_function_body(&mut builder, &mut FnState::new(), &f, None)?;
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());
    Ok(function)
}

#[test]
fn float64_cast_keeps_concrete_win64_conversion_and_refuses_untagged_any() {
    let source = r#"
        fn signed(n: int64) -> float64 { return n as float64; }
        fn unsigned(n: uint64) -> float64 { return n as float64; }
        fn main() {
            let top: uint64 = 18446744073709551615;
            Assert(signed(-1) == -1.0);
            Assert(unsigned(top) > 0.0);
        }
    "#;
    for (name, expected) in [("signed", Opcode::FcvtFromSint), ("unsigned", Opcode::FcvtFromUint)] {
        let body = lower(source, name).unwrap();
        assert_eq!(body.signature.returns[0].value_type, types::F64);
        let casts = body.layout.blocks()
            .flat_map(|block| body.layout.block_insts(block))
            .filter(|&inst| body.dfg.insts[inst].opcode() == Opcode::Return)
            .filter_map(|inst| {
                let &[value] = body.dfg.inst_args(inst) else { return None; };
                let value = body.dfg.resolve_aliases(value);
                let ValueDef::Result(cast, _) = body.dfg.value_def(value) else { return None; };
                (body.dfg.insts[cast].opcode() == expected).then_some((cast, value))
            }).collect::<Vec<_>>();
        let [(cast, value)] = casts.as_slice() else { panic!("{body}"); };
        let &[input] = body.dfg.inst_args(*cast) else { panic!("{body}"); };
        assert_eq!(body.dfg.value_type(input), types::I64);
        assert_eq!(body.dfg.value_type(*value), types::F64);
    }

    let concrete_input = "rejected(1);";
    let dynamic_input = "let value: any = 1; rejected(value);";
    for (source, main_body) in [
        ("fn rejected(n: int64) -> any { let boxed: any = n as float64; return boxed; }", concrete_input),
        ("fn rejected(n: int64) -> any { return n as float64; }", concrete_input),
        ("fn rejected(n: int64) -> any { let alias = n as float64; return alias; }", concrete_input),
        ("fn rejected(n: any) -> float64 { return n as float64; }", dynamic_input),
        ("fn rejected(n: any) -> any { let boxed: any = n as float64; return boxed; }", dynamic_input),
    ] {
        let source = format!("{source} fn main() {{ {main_body} }}");
        assert_eq!(lower(&source, "rejected").unwrap_err(), ANY_FLOAT64_ERROR, "{source}");
    }
}
