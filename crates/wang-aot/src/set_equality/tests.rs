use super::*;
use cranelift_codegen::ir::{ExternalName, Function, Inst, InstructionData, Opcode, ValueDef};

fn lower(source: &str, key: &str) -> Result<(Function, [u32; 3]), String> {
    let build = crate::tests::in_memory_build(source);
    let mut compiler = AotCompiler::new(
        &build, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false,
    )?;
    let f = compiler.program.functions[key].clone();
    let (id, sig) = compiler.funcs[key].clone();
    let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
    let mut cx = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut body, &mut cx);
    compiler.compile_function_body(&mut b, &mut FnState::new(), &f, None)?;
    b.seal_all_blocks();
    b.finalize(compiler.module.target_config());
    let id = |rt| match rt {
        RuntimeId::Bound(id) => id.as_u32(),
        RuntimeId::Slot(i) => compiler.runtime.imports[i].bound.expect("missing actual runtime call").as_u32(),
    };
    Ok((body, [id(compiler.runtime.set_len), id(compiler.runtime.list_get), id(compiler.runtime.set_has)]))
}

fn calls(body: &Function) -> Vec<(Inst, u32)> {
    body.layout.blocks().flat_map(|b| body.layout.block_insts(b)).filter_map(|i| {
        let InstructionData::Call { func_ref, .. } = &body.dfg.insts[i] else { return None };
        let ExternalName::User(name) = &body.dfg.ext_funcs[*func_ref].name else { return None };
        Some((i, body.params.user_named_funcs()[*name].index))
    }).collect()
}

#[test]
fn native_scalar_set_equality_lowers_checked_membership_without_allocating() {
    let source = include_str!("../../../../tests/fixtures/checked-scalar-set-equality.wang");
    for (name, key_tag) in [("m0::wide_equal", 0), ("m0::text_differs", 1)] {
        let (body, [len_id, read_id, has_id]) = lower(source, name).unwrap();
        let entry = body.layout.entry_block().unwrap();
        let &[lhs, rhs] = body.dfg.block_params(entry) else { panic!("{body}"); };
        let calls = calls(&body);
        let sizes: Vec<_> = calls.iter().filter(|(_, id)| *id == len_id).collect();
        let reads: Vec<_> = calls.iter().filter(|(_, id)| *id == read_id).collect();
        let searches: Vec<_> = calls.iter().filter(|(_, id)| *id == has_id).collect();
        let [(len1, _), (len2, _)] = sizes.as_slice() else { panic!("{body}"); };
        let [(read, _)] = reads.as_slice() else { panic!("{body}"); };
        let [(search, _)] = searches.as_slice() else { panic!("{body}"); };

        assert_eq!(body.dfg.inst_args(*len1), &[lhs], "{body}");
        assert_eq!(body.dfg.inst_args(*len2), &[rhs], "{body}");
        assert_eq!(body.dfg.inst_args(*read)[0], lhs, "{body}");
        let &[searched, slot, tag] = body.dfg.inst_args(*search) else { panic!("{body}"); };
        assert_eq!(searched, rhs, "{body}");
        assert_eq!(slot, body.dfg.inst_results(*read)[0], "{body}");
        let ValueDef::Result(constant, _) = body.dfg.value_def(tag) else { panic!("{body}"); };
        assert!(matches!(&body.dfg.insts[constant],
            InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } if imm.bits() == key_tag), "{body}");
        let member = body.layout.inst_block(*search).unwrap();
        assert_eq!(body.layout.inst_block(*read), Some(member));
        assert_ne!(member, entry, "{body}");
        assert_ne!(body.layout.inst_block(*len1), Some(member));
        assert!(calls.into_iter().all(|(_, id)| [len_id, read_id, has_id].contains(&id)), "{body}");
        assert_eq!(body.signature.returns[0].value_type, types::I8);
    }
    let unproved = r#"
        fn same(a: Set<float32>, b: Set<float32>) -> bool { return a == b; }
        fn main() {
            let left: Set<float32> = Set.New();
            let right: Set<float32> = Set.New();
            Assert(same(left, right));
        }
    "#;
    assert_eq!(lower(unproved, "m0::same").unwrap_err(), wang_core::ir::set_equality::SET_EQUALITY_ERROR);
}
