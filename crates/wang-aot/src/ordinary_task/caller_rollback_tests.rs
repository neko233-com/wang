//! Structural evidence for the private Win64 ordinary invocation handoff.
use crate::*;
use cranelift_codegen::ir::{ExternalName, Function, Inst, InstructionData, Opcode, ValueDef};

fn calls(body: &Function, inst: Inst, target: FuncId) -> bool {
    let InstructionData::Call { func_ref, .. } = &body.dfg.insts[inst] else { return false; };
    let ExternalName::User(name) = &body.dfg.ext_funcs[*func_ref].name else { return false; };
    body.params.user_named_funcs()[*name].index == target.as_u32()
}

fn block_of(body: &Function, inst: Inst) -> Block { body.layout.inst_block(inst).unwrap() }

fn arg(body: &Function, inst: Inst, slot: usize) -> Value {
    body.dfg.resolve_aliases(body.dfg.inst_args(inst)[slot])
}

fn result(body: &Function, inst: Inst) -> Value {
    body.dfg.resolve_aliases(body.dfg.inst_results(inst)[0])
}

fn immediate(body: &Function, value: Value) -> Option<i64> {
    let ValueDef::Result(inst, _) = body.dfg.value_def(value) else { return None; };
    let InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } = &body.dfg.insts[inst]
        else { return None; };
    Some(imm.bits())
}

fn destinations(body: &Function, block: Block) -> Vec<Block> {
    let last = body.layout.last_inst(block).unwrap();
    body.dfg.insts[last].branch_destination(&body.dfg.jump_tables, &body.dfg.exception_tables)
        .iter().map(|target| target.block(&body.dfg.value_lists)).collect()
}

fn nonzero_edges(body: &Function, block: Block, input: Value) -> (Block, Block) {
    let last = body.layout.last_inst(block).unwrap();
    assert_eq!(body.dfg.insts[last].opcode(), Opcode::Brif, "{body}");
    let ValueDef::Result(cmp, _) = body.dfg.value_def(arg(body, last, 0)) else { panic!("{body}"); };
    assert!(matches!(&body.dfg.insts[cmp], InstructionData::IntCompare {
        opcode: Opcode::Icmp, cond: IntCC::NotEqual, ..
    }), "{body}");
    assert_eq!(arg(body, cmp, 0), input, "{body}");
    assert_eq!(immediate(body, arg(body, cmp, 1)), Some(0), "{body}");
    let edges = destinations(body, block);
    let [yes, no] = edges.as_slice() else { panic!("{body}"); };
    (*yes, *no)
}

fn lower(compiler: &mut AotCompiler<'_>, name: &str) -> Function {
    let key = format!("m0::{name}");
    let (id, sig) = compiler.funcs[&key].clone();
    let checked = compiler.program.functions[&key].clone();
    let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
    let mut context = FunctionBuilderContext::new();
    let mut builder = FunctionBuilder::new(&mut body, &mut context);
    compiler.compile_function_body(&mut builder, &mut FnState::new(), &checked, None).unwrap();
    builder.seal_all_blocks();
    builder.finalize(compiler.module.target_config());
    body
}

fn import(compiler: &AotCompiler<'_>, name: &str) -> FuncId {
    compiler.runtime.imports.iter().find(|entry| entry.name == name)
        .and_then(|entry| entry.bound).unwrap_or_else(|| panic!("missing runtime import {name}"))
}

#[test]
fn native_ordinary_task_rolls_back_only_before_worker_acceptance() {
    let build = crate::tests::in_memory_build(r#"
        fn later(fail: bool) -> int64 {
            Assert(!fail);
            return 17;
        }
        fn work(left: Arc<int64>, right: Arc<int64>, stamp: int64) {
            Io.Println(left.Get() + right.Get() + stamp);
        }
        @test fn exact_launch() {
            let keep: Arc<int64> = Arc.New(5000000001);
            let task = Task.Launch(work, keep, Arc.New(5000000002 as int64), later(false));
            Assert(task.Join());
            AssertEq(keep.StrongCount(), 1);
        }
        @test fn scoped_control() {
            let keep: Arc<int64> = Arc.New(5000000001);
            let task = Task.LaunchScoped(work, keep, keep, later(false));
            Assert(task.Join());
            AssertEq(keep.StrongCount(), 1);
        }
        fn main() {}
    "#);
    let cases = select_tests(&build.program, None).unwrap();
    assert_eq!(cases.len(), 2);
    let mut compiler = AotCompiler::new(
        &build, false, Some("x86_64-pc-windows-msvc"), cases, false,
    ).unwrap();
    let body = lower(&mut compiler, "exact_launch");
    let own = import(&compiler, "wang_ownership");
    let raw_free = import(&compiler, "wang_rt_free");
    let all: Vec<_> = body.layout.blocks().flat_map(|block| body.layout.block_insts(block)).collect();
    let find = |id| {
        let hits: Vec<_> = all.iter().copied().filter(|&i| calls(&body, i, id)).collect();
        let [only] = hits.as_slice() else { panic!("expected one call to {id:?}: {body}"); };
        *only
    };
    let allocate = find(import(&compiler, "wang_task_ctx_new"));
    let owned_spawn = import(&compiler, "wang_task_spawn_owned_ctx");
    let submit = find(owned_spawn);
    assert!(compiler.runtime.imports.iter().find(|entry| entry.name == "wang_task_spawn")
        .expect("bare context route remains available").bound.is_none(), "{body}");
    let raw = find(raw_free);
    let later = find(compiler.funcs["m0::later"].0);
    let ticket = result(&body, allocate);
    assert_eq!(arg(&body, submit, 1), ticket);
    assert_eq!(arg(&body, raw, 0), ticket);
    assert_eq!(arg(&body, allocate, 3), result(&body, later));
    let retained = arg(&body, allocate, 1);
    let fresh = arg(&body, allocate, 2);
    let owner_result_op = |value| {
        let ValueDef::Result(call, _) = body.dfg.value_def(value) else { panic!("{body}"); };
        assert!(calls(&body, call, own), "{body}");
        immediate(&body, arg(&body, call, 0))
    };
    assert_eq!(owner_result_op(retained), Some(221), "{body}");
    assert_eq!(owner_result_op(fresh), Some(220), "{body}");
    let releases = |block| body.layout.block_insts(block).filter(|&i|
        calls(&body, i, own) && immediate(&body, arg(&body, i, 0)) == Some(222)
    ).collect::<Vec<_>>();
    let thrown = import(&compiler, "wang_test_failure_pending");
    // Before the fresh producer is confirmed, only the retained prefix
    // is staged. Its own result is never destroyed on that earlier edge.
    let ValueDef::Result(fresh_call, _) = body.dfg.value_def(fresh) else { panic!("{body}"); };
    let producer_edges = destinations(&body, block_of(&body, fresh_call));
    let [producer_failed, _] = producer_edges.as_slice() else { panic!("{body}"); };
    let prefix = releases(*producer_failed);
    let staged: Vec<_> = prefix.iter().map(|&i| arg(&body, i, 1))
        .filter(|value| [fresh, retained].contains(value)).collect();
    assert_eq!(staged, [retained], "{body}");
    let later_block = block_of(&body, later);
    assert!(body.layout.block_insts(later_block).skip_while(|&i| i != later)
        .any(|i| calls(&body, i, thrown)));
    let later_edges = destinations(&body, later_block);
    let [later_failed, prepared] = later_edges.as_slice() else { panic!("{body}"); };
    assert_eq!(block_of(&body, allocate), *prepared, "{body}");
    let partial = releases(*later_failed);
    assert!(partial.len() >= 2, "{body}");
    assert_eq!([arg(&body, partial[0], 1), arg(&body, partial[1], 1)], [fresh, retained]);

    let (have_ctx, no_ctx) = nonzero_edges(&body, block_of(&body, allocate), ticket);
    assert_eq!(have_ctx, block_of(&body, submit), "{body}");
    let (accepted, refused) = nonzero_edges(&body, have_ctx, result(&body, submit));
    for block in [no_ctx, refused] {
        let owned_releases = releases(block);
        let [last, first] = owned_releases.as_slice() else { panic!("{body}"); };
        assert_eq!([arg(&body, *last, 1), arg(&body, *first, 1)], [fresh, retained]);
        assert_eq!(destinations(&body, block), [accepted], "{body}");
    }
    assert_eq!(block_of(&body, raw), refused);
    let refused_instructions: Vec<_> = body.layout.block_insts(refused).collect();
    let free_at = refused_instructions.iter().position(|&i| i == raw).unwrap();
    assert!(releases(refused).iter().all(|inst|
        refused_instructions.iter().position(|i| i == inst).unwrap() < free_at));
    let mut pending = vec![accepted];
    let mut seen = HashSet::new();
    while let Some(block) = pending.pop() {
        if !seen.insert(block) { continue; }
        assert!(!releases(block).iter().any(|&i|
            [fresh, retained].contains(&arg(&body, i, 1))), "{body}");
        assert!(!body.layout.block_insts(block).any(|i| calls(&body, i, raw_free)), "{body}");
        pending.extend(destinations(&body, block));
    }

    // The accepted predecessor donates the actual returned Task. Both
    // no-transfer predecessors use the established zero-handle sentinel.
    for (block, expected) in [(have_ctx, Some(result(&body, submit))), (no_ctx, None), (refused, None)] {
        let tail = body.layout.last_inst(block).unwrap();
        let edges = body.dfg.insts[tail].branch_destination(&body.dfg.jump_tables, &body.dfg.exception_tables);
        let target = edges.iter().find(|edge| edge.block(&body.dfg.value_lists) == accepted).unwrap();
        let Some(BlockArg::Value(written)) = target.args(&body.dfg.value_lists).next()
            else { panic!("{body}"); };
        let written = body.dfg.resolve_aliases(written);
        if let Some(expected) = expected {
            assert_eq!(written, expected, "{body}");
        } else {
            assert_eq!(immediate(&body, written), Some(0), "{body}");
        }
    }

    // Only the new ordinary admission has bound a worker creator so far.
    // It still owes the conventional root drain, even if main discards the Task.
    let mut root_tail = Function::with_name_signature(UserFuncName::user(0, 0),
        compiler.module.make_signature());
    let mut root_context = FunctionBuilderContext::new();
    let mut tail = FunctionBuilder::new(&mut root_tail, &mut root_context);
    let entry = tail.create_block();
    tail.switch_to_block(entry);
    compiler.drain_workers(&mut tail);
    tail.ins().return_(&[]);
    tail.seal_all_blocks();
    tail.finalize(compiler.module.target_config());
    let drain = import(&compiler, "wang_task_drain");
    assert_eq!(root_tail.layout.block_insts(entry).filter(|&i| calls(&root_tail, i, drain)).count(),
        1, "{root_tail}");

    let control = lower(&mut compiler, "scoped_control");
    let scoped_spawn = import(&compiler, "wang_task_spawn_scoped");
    let code: Vec<_> = control.layout.blocks().flat_map(|b| control.layout.block_insts(b)).collect();
    assert_eq!(code.iter().filter(|&&i| calls(&control, i, scoped_spawn)).count(), 1);
    assert!(!code.iter().any(|&i| calls(&control, i, raw_free) || calls(&control, i, owned_spawn)),
        "{control}");
}
