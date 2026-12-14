//! S1: emit real Wang PE images for a separately bounded Windows Job.
//! Nothing here starts a process. No source spelling is an emission permit.
use crate::*;
use wang_core::ir::{ResumeSlot, RESUME_PRODUCED_I32, TYPED_ASYNC_ENABLED};

mod live;
mod serial;

const SOURCE: &str = include_str!("../../../wang-core/tests/support/typed_async_pipeline.wang.txt");

fn root() -> PathBuf {
    private_run("s1-pipeline", "WANG_S1_NATIVE_DIR")
}

fn private_run(folder: &str, variable: &str) -> PathBuf {
    assert!(TYPED_ASYNC_ENABLED, "requires the isolated typed compiler");
    let permitted = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../build")
        .join(folder)
        .canonicalize()
        .unwrap();
    let root = PathBuf::from(std::env::var_os(variable).unwrap())
        .canonicalize()
        .unwrap();
    assert_eq!(root.parent(), Some(permitted.as_path()));
    root
}

// Only the assertions in main change when the consumer observes a cancelled
// child. No source-level handle to the child or second launch API is exposed.
fn with_status(checks: &str) -> String {
    assert_eq!(SOURCE.matches("Assert(job.Join());").count(), 1);
    SOURCE.replace("Assert(job.Join());", checks)
}

#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn s1_pipeline_rebinds_start_and_site() {
    assert!(TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(SOURCE);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let key = "m0::measure";
    let worker = &compiler.program.functions[key];
    let plan = compiler.program.continuation(key).unwrap();
    let body = executable_body(compiler.program, worker).unwrap().unwrap();
    let child = plan.child_start.as_ref().unwrap();
    assert_eq!(child.prefix(body).unwrap().len(), 2);
    assert_eq!(child.ordinal(), 2);
    assert!(matches!(&child.argument(body).unwrap().kind, ExprKind::Ident(n) if n == "divisor"));
    assert!(plan.spills.is_empty());
    assert_eq!(plan.packed_targets(), RESUME_PRODUCED_I32);
    compiler.validate_child_plan(worker, plan).unwrap();
    let reject = |wrong| assert!(compiler.validate_child_plan(worker, &wrong).is_err());

    let mut wrong = plan.clone();
    wrong.child_start = None;
    reject(wrong);
    let mut wrong = plan.clone();
    wrong.child_start.as_mut().unwrap().producer = child.await_operand();
    reject(wrong);
    let mut wrong = plan.clone();
    wrong.sites.first_mut().unwrap().await_id = child.subject_id();
    reject(wrong);
    let mut wrong = plan.clone();
    wrong.sites.first_mut().unwrap().new_spill_mask = 1;
    reject(wrong);
    let mut wrong = plan.clone();
    wrong.sites.first_mut().unwrap().writeback_mask = 1;
    reject(wrong);
    let mut wrong = plan.clone();
    wrong.slots.push(ResumeSlot::Scalar);
    reject(wrong);
    let mut wrong = plan.clone();
    wrong.sites.clear();
    reject(wrong);
    // Matching target spelling cannot substitute for another checked trace.
    let literal = SOURCE
        .replace("ratio(divisor)", "ratio(6)")
        .replace("let twice: int32 = seed * 2;", "let twice: int32 = seed;")
        .replace("reading + 1", "shifted(reading)");
    let literal = format!("{literal}\nfn shifted(n: int32) -> int32 {{ return n + 1; }}\n");
    let other = crate::tests::in_memory_build(&literal);
    let literal_compiler = AotCompiler::new(&other, false, None, Vec::new(), false).unwrap();
    let literal_plan = literal_compiler.program.continuation(key).unwrap();
    let mut wrong = plan.clone();
    wrong.child_start = literal_plan.child_start.clone();
    reject(wrong);
    assert!(!literal_compiler.compile().unwrap().0.is_empty());
    let registered = compiler.resume_thunk(key).unwrap();
    assert_eq!(registered, compiler.resume_thunk(key).unwrap());
    assert!(!compiler.compile().unwrap().0.is_empty());
}

#[test]
#[ignore = "requires isolated typed compiler, embedded same-source assets and fresh S1 directory"]
fn s1_pipeline_default_pe() {
    let dir = root().join("ordinary");
    std::fs::create_dir(&dir).unwrap();
    let failure =
        with_status("Assert(!job.Join()); Assert(job.IsFailed()); Assert(!job.IsCancelled());");
    let child = failure.replace("measure(4, out)", "measure(1, out)");
    let (before_channel, _) = failure.split_once("AssertEq(out.Len(), 1);").unwrap();
    let prefix = format!("{before_channel}AssertEq(out.Len(), 0); }}")
        .replace("measure(4, out)", "measure(0, out)")
        .replace("seed * 2", "seed / seed");
    assert_ne!(child, failure);
    assert!(prefix.contains("seed / seed"));
    for (name, source) in [
        ("ready", SOURCE),
        ("failed", child.as_str()),
        ("prefix_failed", prefix.as_str()),
    ] {
        default_pe(&dir, name, source);
    }
}

fn default_pe(dir: &Path, name: &str, source: &str) {
    let build = crate::tests::in_memory_build(source);
    let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let obj = dir.join(format!("{name}.obj"));
    let exe = dir.join(format!("{name}.exe"));
    std::fs::write(dir.join(format!("{name}.wang")), source).unwrap();
    std::fs::write(&obj, compiler.compile().unwrap().0).unwrap();
    super::self_link(&obj, &exe, &Triple::host(), WindowsSubsystem::Console)
        .unwrap()
        .unwrap();
    assert!(std::fs::read(&exe).unwrap().starts_with(b"MZ"));
}

// Expose only the address of the exact cached checked entry in this test
// object. The production scheduler supplies that same callback for PC0,
// the private producer (-1), and PC1. The probe compares, never substitutes,
// the identity of the generated callee before forwarding each observation.
fn export_expected_thunk(compiler: &mut AotCompiler<'_>) {
    let id = compiler.resume_thunk("m0::measure").unwrap();
    let ptr = compiler.module.target_config().pointer_type();
    let mut sig = Signature::new(compiler.call_conv);
    sig.returns.push(AbiParam::new(ptr));
    let witness = compiler
        .module
        .declare_function("wang_s1_expected_thunk", Linkage::Export, &sig)
        .unwrap();
    let mut ctx = Context::new();
    ctx.func = cranelift_codegen::ir::Function::with_name_signature(
        UserFuncName::user(0, witness.as_u32()),
        sig,
    );
    let mut fc = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut ctx.func, &mut fc);
    let entry = b.create_block();
    b.switch_to_block(entry);
    let callee = compiler.module.declare_func_in_func(id, b.func);
    let address = b.ins().func_addr(ptr, callee);
    b.ins().return_(&[address]);
    b.seal_all_blocks();
    b.finalize(compiler.module.target_config());
    compiler.module.define_function(witness, &mut ctx).unwrap();
}

#[test]
#[ignore = "requires isolated typed compiler and test-only Windows C cancellation witness"]
fn s1_pipeline_cancel_pe() {
    cancel_pe(&root(), SOURCE);
}

fn cancel_pe(root: &Path, fixture: &str) {
    let runtime = std::fs::read(root.join("s1_cancel.obj")).unwrap();
    let stack = std::fs::read(root.join("s1_chkstk.obj")).unwrap();
    let dir = root.join("cancel");
    std::fs::create_dir(&dir).unwrap();
    assert_eq!(fixture.matches("Assert(job.Join());").count(), 1);
    let source = fixture.replace(
        "Assert(job.Join());",
        "Assert(!job.Join()); Assert(job.IsCancelled()); Assert(!job.IsFailed());",
    );
    let build = crate::tests::in_memory_build(&source);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    export_expected_thunk(&mut compiler);
    let code = compiler.compile().unwrap().0;
    std::fs::write(dir.join("cancel.wang"), source).unwrap();
    std::fs::write(dir.join("cancel.obj"), &code).unwrap();
    let mut objects = vec![&code[..], &runtime[..], &stack[..]];
    for prefix in [
        super::RUNTIME_TYPES_PREFIX,
        super::RUNTIME_SYNC_PREFIX,
        super::RUNTIME_LOG_PREFIX,
    ] {
        objects
            .push(super::embedded_asset(prefix).expect("missing same-source runtime dependency"));
    }
    let exe = dir.join("cancel.exe");
    super::coff::link_pe32plus(&objects, &exe, WindowsSubsystem::Console).unwrap();
    assert!(std::fs::read(&exe).unwrap().starts_with(b"MZ"));
}
