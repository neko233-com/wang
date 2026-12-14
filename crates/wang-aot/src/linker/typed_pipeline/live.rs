//! S2 forwarding uses the previously sealed unmodified C witness. These
//! tests only inspect lowering or self-link; a separate bounded Job runs PEs.
use super::*;
use cranelift_codegen::ir::{Function, InstructionData, Opcode, ValueDef};
use wang_core::ir::{ResumePc, MAX_CHILD_SPILLS, RESUME_SLOTS, RESUME_SPILLS};

const MIXED: &str = include_str!("../../../../wang-core/tests/support/typed_async_live.wang.txt");
const SPARSE: &str =
    include_str!("../../../../wang-core/tests/support/typed_async_sparse.wang.txt");
const KEY: &str = "m0::measure";

#[test]
#[ignore = "requires the isolated typed compiler"]
fn s2_pipeline_rechecks_live_identity_and_masks() {
    assert!(TYPED_ASYNC_ENABLED);
    let inferred = SPARSE.replace("let step11: int32 = step10 + 1;", "let step11 = 3;");
    assert_ne!(inferred, SPARSE);
    for (source, ordinals) in [
        (MIXED, &[1usize, 2, 3, 4, 6, 7, 8, 9, 10, 11][..]),
        (SPARSE, &[11][..]),
        (inferred.as_str(), &[11][..]),
        (SOURCE, &[][..]),
    ] {
        let build = crate::tests::in_memory_build(source);
        let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let worker = &compiler.program.functions[KEY];
        let plan = compiler.program.continuation(KEY).unwrap();
        let child = plan.child_start.as_ref().unwrap();
        compiler.validate_child_plan(worker, plan).unwrap();
        assert_eq!(
            child.live().iter().map(|d| d.ordinal).collect::<Vec<_>>(),
            ordinals
        );
        assert_eq!(child.live_mask(), (1i64 << ordinals.len()) - 1);
        let reject = |wrong| assert!(compiler.validate_child_plan(worker, &wrong).is_err());
        let mut wrong = plan.clone();
        wrong.sites.first_mut().unwrap().incoming_mask |= 1 << MAX_CHILD_SPILLS;
        reject(wrong);
        let mut wrong = plan.clone();
        wrong.sites.first_mut().unwrap().outgoing_mask ^= 1;
        reject(wrong);
        if !plan.spills.is_empty() {
            let mut wrong = plan.clone();
            wrong.spills.first_mut().unwrap().mutable = true;
            reject(wrong);
            let mut wrong = plan.clone();
            wrong.spills.first_mut().unwrap().ty = Type::Bool;
            reject(wrong);
            let mut wrong = plan.clone();
            wrong.spills.first_mut().unwrap().binding.push('_');
            reject(wrong);
            let mut wrong = plan.clone();
            wrong.spills.push(plan.spills.first().unwrap().clone());
            reject(wrong);
            let mut wrong = plan.clone();
            wrong.sites.first_mut().unwrap().writeback_mask = 1;
            reject(wrong);
        }
        if plan.spills.len() == MAX_CHILD_SPILLS {
            let mut wrong = plan.clone();
            wrong.spills.swap(0, 2); // same type, different definition
            reject(wrong);
        }
    }
}

#[derive(Clone, Copy)]
enum Part {
    Start,
    Resume,
    Release,
}

// Inspect the generated SSA, not a hand-filled frame. The release branch
// below invokes the same emitter as the production control-2 arm.
fn lowered(part: Part) -> Function {
    let build = crate::tests::in_memory_build(MIXED);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let f = compiler.program.functions[KEY].clone();
    let plan = compiler.program.continuation(KEY).unwrap().clone();
    compiler.validate_child_plan(&f, &plan).unwrap();
    let (id, mut sig) = compiler.funcs[KEY].clone();
    let ptr = compiler.module.target_config().pointer_type();
    if matches!(part, Part::Release) {
        sig = Signature::new(compiler.call_conv);
        sig.params
            .extend([AbiParam::new(types::I64), AbiParam::new(ptr)]);
    } else {
        sig.params
            .extend([AbiParam::new(types::I8), AbiParam::new(ptr)]);
    }
    let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
    let mut fc = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut body, &mut fc);
    if matches!(part, Part::Release) {
        let entry = b.create_block();
        b.append_block_params_for_function_params(entry);
        b.switch_to_block(entry);
        let &[pc, raw] = b.block_params(entry) else {
            unreachable!()
        };
        AotCompiler::clear_child_locals(&mut b, raw, pc, plan.child_start.as_ref().unwrap());
        b.ins().return_(&[]);
    } else {
        let pc = matches!(part, Part::Resume).then_some(ResumePc::FIRST);
        compiler
            .compile_function_body(&mut b, &mut FnState::new(), &f, Some((pc, &plan)))
            .unwrap();
    }
    b.seal_all_blocks();
    b.finalize(compiler.module.target_config());
    body
}

fn constant(f: &Function, value: Value) -> Option<i64> {
    let ValueDef::Result(inst, _) = f.dfg.value_def(f.dfg.resolve_aliases(value)) else {
        return None;
    };
    match f.dfg.insts[inst] {
        InstructionData::UnaryImm {
            opcode: Opcode::Iconst,
            imm,
        } => Some(imm.bits()),
        _ => None,
    }
}

// Demand that the actual low raw words, not their truncated values, flow
// into the canonical checks. No stale frame or synthetic terminal is run.
fn guarded_scalar(f: &Function, at: i32, boolean: bool) -> bool {
    let entry = f.layout.entry_block().unwrap();
    let raw = *f.dfg.block_params(entry).last().unwrap();
    let instructions = || {
        f.layout
            .blocks()
            .flat_map(|block| f.layout.block_insts(block))
    };
    let load = instructions()
        .find(|&i| {
            let inst = &f.dfg.insts[i];
            inst.opcode() == Opcode::Load
                && inst.load_store_offset() == Some(at)
                && f.dfg.inst_args(i) == [raw]
        })
        .unwrap();
    let word = f.dfg.inst_results(load)[0];
    instructions().any(|i| {
        let Some(cond) = f.dfg.insts[i].cond_code() else {
            return false;
        };
        let args = f.dfg.inst_args(i);
        if boolean {
            return cond == IntCC::UnsignedLessThanOrEqual
                && args[0] == word
                && constant(f, args[1]) == Some(1);
        }
        if cond != IntCC::Equal || args[1] != word {
            return false;
        }
        let ValueDef::Result(extend, _) = f.dfg.value_def(args[0]) else {
            return false;
        };
        if f.dfg.insts[extend].opcode() != Opcode::Sextend {
            return false;
        }
        let narrow = f.dfg.inst_args(extend)[0];
        let ValueDef::Result(truncate, _) = f.dfg.value_def(narrow) else {
            return false;
        };
        f.dfg.value_type(narrow) == types::I32
            && f.dfg.insts[truncate].opcode() == Opcode::Ireduce
            && f.dfg.inst_args(truncate) == [word]
    })
}

fn frame_ops(f: &Function, op: Opcode) -> Vec<(Block, i32, Option<i64>)> {
    let entry = f.layout.entry_block().unwrap();
    let raw = *f.dfg.block_params(entry).last().unwrap();
    let mut words = Vec::new();
    for block in f.layout.blocks() {
        for inst in f.layout.block_insts(block) {
            let data = &f.dfg.insts[inst];
            if data.opcode() != op {
                continue;
            }
            let args = f.dfg.inst_args(inst);
            if args.last() == Some(&raw) {
                let value = if op == Opcode::Store {
                    constant(f, args[0])
                } else {
                    None
                };
                words.push((block, data.load_store_offset().unwrap(), value));
            }
        }
    }
    words
}

#[test]
#[ignore = "requires the isolated typed compiler"]
fn s2_pipeline_publishes_and_retires_exact_low_words() {
    assert!(TYPED_ASYNC_ENABLED);
    let mask = ((RESUME_SLOTS + RESUME_SPILLS) * 8) as i32;
    let argument = mask - 16;
    let action = mask + 8;
    let live = (1i64 << MAX_CHILD_SPILLS) - 1;
    let low: Vec<_> = (0..MAX_CHILD_SPILLS)
        .map(|i| ((RESUME_SLOTS + i) * 8) as i32)
        .collect();
    let start = lowered(Part::Start);
    let stores = frame_ops(&start, Opcode::Store);
    let &(publish, _, _) = stores
        .iter()
        .find(|(_, at, value)| *at == action && *value == Some(1))
        .unwrap();
    let committed: Vec<_> = stores
        .iter()
        .filter(|(block, ..)| *block == publish)
        .map(|(_, at, value)| (*at, *value))
        .collect();
    let mut offsets = low.clone();
    offsets.extend([argument, mask, action]);
    assert_eq!(
        committed.iter().map(|(at, _)| *at).collect::<Vec<_>>(),
        offsets
    );
    assert_eq!(
        &committed[committed.len() - 2..],
        &[(mask, Some(live)), (action, Some(1))]
    );
    assert!(stores
        .iter()
        .all(|(block, at, v)| *block == publish || (*at == action && *v == Some(-1))));

    let resumed = lowered(Part::Resume);
    let loads = frame_ops(&resumed, Opcode::Load);
    for (slot, at) in low.iter().enumerate() {
        assert_eq!(loads.iter().filter(|(_, word, _)| word == at).count(), 1);
        assert!(
            guarded_scalar(&resumed, *at, matches!(slot, 1 | 9)),
            "missing full-word guard at slot {slot}"
        );
    }
    // Stop can reject a bad terminal or bad scalar word. It cannot publish
    // another action, write back a local, or re-evaluate the original launch.
    let stores = frame_ops(&resumed, Opcode::Store);
    assert!(!stores.is_empty());
    assert!(stores
        .iter()
        .all(|(_, at, v)| *at == action && *v == Some(-1)));

    let release = lowered(Part::Release);
    let entry = release.layout.entry_block().unwrap();
    let pc = release.dfg.block_params(entry)[0];
    let branch = release.layout.last_inst(entry).unwrap();
    assert_eq!(release.dfg.insts[branch].opcode(), Opcode::Brif);
    let ValueDef::Result(test, _) = release.dfg.value_def(release.dfg.inst_args(branch)[0]) else {
        unreachable!()
    };
    assert_eq!(
        release.dfg.insts[test].cond_code(),
        Some(IntCC::UnsignedLessThanOrEqual)
    );
    let args = release.dfg.inst_args(test);
    assert_eq!(args[0], pc);
    assert_eq!(constant(&release, args[1]), Some(1));
    let owner = release.dfg.insts[branch]
        .branch_destination(&release.dfg.jump_tables, &release.dfg.exception_tables)[0]
        .block(&release.dfg.value_lists);
    let retired = frame_ops(&release, Opcode::Store);
    let expected: Vec<_> = low
        .into_iter()
        .chain([mask])
        .map(|at| (owner, at, Some(0)))
        .collect();
    assert_eq!(retired, expected);
}

#[test]
#[ignore = "requires the isolated typed compiler and a fresh private S2 directory"]
fn s2_pipeline_default_pe() {
    let dir = private_run("s2-pipeline", "WANG_S2_NATIVE_DIR").join("ordinary");
    std::fs::create_dir(&dir).unwrap();
    let failed = MIXED.replace("measure(4, out)", "measure(1, out)").replace(
        "Assert(job.Join());",
        "Assert(!job.Join()); Assert(job.IsFailed()); Assert(!job.IsCancelled());",
    );
    assert!(failed.contains("measure(1, out)") && failed.contains("Assert(job.IsFailed())"));
    for (name, source) in [
        ("mixed", MIXED),
        ("sparse", SPARSE),
        ("zero", SOURCE),
        ("failed", failed.as_str()),
    ] {
        default_pe(&dir, name, source);
    }
}

#[test]
#[ignore = "requires the unmodified S1 private cancellation witness and a fresh S2 directory"]
fn s2_pipeline_cancel_pe() {
    let root = private_run("s2-pipeline", "WANG_S2_NATIVE_DIR");
    cancel_pe(&root, MIXED);
}
