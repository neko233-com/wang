//! S3 private PE generation. Each executable is run separately under an
//! outer process Job; these ignored tests never execute an image themselves.
use super::*;
use object::{Object, ObjectSymbol};

const SERIAL: &str =
    include_str!("../../../../wang-core/tests/support/typed_async_serial.wang.txt");
const SINGLE: &str = include_str!("../../../../wang-core/tests/support/typed_async_live.wang.txt");
const KEY: &str = "m0::measure";
const PROTOCOL: [&str; 3] = [
    "wang_task_start_serial_i32_v1",
    "wang_serial_enter_v1",
    "wang_serial_consume_v1",
];

fn verify_imports(code: &[u8], serial: bool) {
    let file = object::File::parse(code).unwrap();
    let imported = |name: &str| {
        file.symbols()
            .any(|s| s.is_undefined() && s.name().ok() == Some(name))
    };
    for name in PROTOCOL {
        assert_eq!(imported(name), serial, "unexpected import {name}");
    }
    assert_eq!(imported("wang_task_spawn_resumable"), !serial);
    assert!(imported("wang_task_drain"), "missing owned process drain");
}

#[test]
#[ignore = "requires the isolated typed compiler"]
fn s3_serial_requires_two_exact_cuts_and_separate_thunk() {
    assert!(TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(SERIAL);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let f = &compiler.program.functions[KEY];
    let plan = compiler.program.continuation(KEY).unwrap();
    compiler.serial_layout(f, plan).unwrap();
    assert!(compiler.validate_child_plan(f, plan).is_err());
    let [one, two] = plan.sites.as_slice() else {
        unreachable!()
    };
    let edge = plan.child_edge(one.pc, two.pc).unwrap();
    assert_eq!(
        (edge.carry_mask, edge.kill_mask, edge.birth_mask),
        (1, 6, 6)
    );
    assert_eq!((one.incoming_mask, two.incoming_mask), (7, 7));
    let mut wrong = plan.clone();
    wrong.sites.first_mut().unwrap().new_spill_mask = 0;
    assert!(compiler.serial_layout(f, &wrong).is_err());
    let mut wrong = plan.clone();
    wrong.sites.last_mut().unwrap().await_id = one.await_id;
    assert!(compiler.serial_layout(f, &wrong).is_err());
    let mut wrong = plan.clone();
    wrong.sites.last_mut().unwrap().writeback_mask = 1;
    assert!(compiler.serial_layout(f, &wrong).is_err());
    let mut wrong = plan.clone();
    wrong.sites.swap(0, 1);
    assert!(compiler.serial_layout(f, &wrong).is_err());
    let id = compiler.serial_thunk(KEY).unwrap();
    assert_eq!(id, compiler.serial_thunk(KEY).unwrap());
    let sig = &compiler
        .module
        .declarations()
        .get_function_decl(id)
        .signature;
    assert_eq!(sig.params.len(), 5);
    assert!(sig.params.iter().all(|p| p.value_type == types::I64));
    assert_eq!(sig.returns.len(), 1);
    assert_eq!(sig.returns[0].value_type, types::I64);
    assert!(compiler.resume_thunk(KEY).is_err());
    assert!(!compiler.resume_thunk_ids.contains_key(KEY));
    verify_imports(&compiler.compile().unwrap().0, true);

    let build = crate::tests::in_memory_build(SINGLE);
    let mut older = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    assert!(older.serial_thunk(KEY).is_err());
    verify_imports(&older.compile().unwrap().0, false);
}

fn folder() -> PathBuf {
    private_run("s3-pipeline", "WANG_S3_NATIVE_DIR")
}

fn failure(seed: i32, cancelled: bool) -> String {
    assert_eq!(SERIAL.matches("measure(4, out)").count(), 1);
    assert_eq!(SERIAL.matches("Assert(job.Join());").count(), 1);
    let status = if cancelled {
        "Assert(!job.Join()); Assert(job.IsCancelled()); Assert(!job.IsFailed());"
    } else {
        "Assert(!job.Join()); Assert(job.IsFailed()); Assert(!job.IsCancelled());"
    };
    SERIAL
        .replace("measure(4, out)", &format!("measure({seed}, out)"))
        .replace("Assert(job.Join());", status)
}

fn private_pe(root: &Path, dir: &Path, name: &str, source: &str, mode: Option<i64>) {
    let runtime = std::fs::read(root.join(if mode.is_some() {
        "s3_witness.obj"
    } else {
        "s3_runtime.obj"
    }))
    .unwrap();
    let stack = std::fs::read(root.join("s3_chkstk.obj")).unwrap();
    let build = crate::tests::in_memory_build(source);
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    if let Some(which) = mode {
        witness_exports(&mut compiler, which);
    }
    let code = compiler.compile().unwrap().0;
    verify_imports(&code, true);
    std::fs::write(dir.join(format!("{name}.wang")), source).unwrap();
    let obj = dir.join(format!("{name}.obj"));
    std::fs::write(&obj, &code).unwrap();
    if name == "ready" {
        // The embedded S2 object does not implement V1. No DLL fallback and
        // no entrypoint may be manufactured when pairing these two objects.
        let old = dir.join("incompatible.exe");
        let err = super::super::self_link(&obj, &old, &Triple::host(), WindowsSubsystem::Console)
            .expect_err("S2 unexpectedly accepted a serial object");
        assert_eq!(err.kind(), AotErrorKind::LinkerInternal);
        let reason = err.to_string();
        assert!(
            reason.contains("unresolved internal runtime symbol")
                && PROTOCOL.iter().any(|s| reason.contains(*s)),
            "{reason}"
        );
        assert!(!old.exists());
    }
    let mut objects = vec![&code[..], &runtime[..], &stack[..]];
    for prefix in [
        super::super::RUNTIME_TYPES_PREFIX,
        super::super::RUNTIME_SYNC_PREFIX,
        super::super::RUNTIME_LOG_PREFIX,
    ] {
        objects.push(super::super::embedded_asset(prefix).expect("missing same-source dependency"));
    }
    let exe = dir.join(format!("{name}.exe"));
    super::super::coff::link_pe32plus(&objects, &exe, WindowsSubsystem::Console).unwrap();
    assert!(std::fs::read(&exe).unwrap().starts_with(b"MZ"));
}

#[test]
#[ignore = "requires the private V1 C object, original S2 assets and a fresh S3 directory"]
fn s3_serial_default_and_version_boundary_pe() {
    let root = folder();
    let dir = root.join("ordinary");
    std::fs::create_dir(&dir).unwrap();
    private_pe(&root, &dir, "ready", SERIAL, None);
    private_pe(&root, &dir, "first_failed", &failure(1, false), None);
    private_pe(&root, &dir, "second_failed", &failure(13, false), None);
    let middle = failure(4, false)
        .replace(
            "let d: int32 = x - 7;",
            "let d: int32 = (x - 7) / (seed - 4);",
        )
        .replace("AssertEq(out.Len(), 2);", "AssertEq(out.Len(), 1);")
        .replacen("Io.Println(out.Receive());", "", 1);
    assert_eq!(middle.matches("out.Receive()").count(), 1);
    assert!(middle.contains("(seed - 4)") && middle.contains("AssertEq(out.Len(), 1)"));
    private_pe(&root, &dir, "middle_failed", &middle, None);
    // Positive old-object control. This is deliberately the unmodified
    // one-child sample, not the new callback with the selector stripped.
    default_pe(&dir, "single", SINGLE);
}

// Only witness objects expose a mode and the expected generated entry.
// Their callback is otherwise exactly the same private V1 callback.
fn witness_exports(compiler: &mut AotCompiler<'_>, mode: i64) {
    let thunk = compiler.serial_thunk(KEY).unwrap();
    for name in ["wang_s3_expected_thunk", "wang_s3_mode"] {
        let mut sig = Signature::new(compiler.call_conv);
        sig.returns.push(AbiParam::new(types::I64));
        let id = compiler
            .module
            .declare_function(name, Linkage::Export, &sig)
            .unwrap();
        let mut ctx = Context::new();
        ctx.func = cranelift_codegen::ir::Function::with_name_signature(
            UserFuncName::user(0, id.as_u32()),
            sig,
        );
        let mut fc = FunctionBuilderContext::new();
        let mut b = FunctionBuilder::new(&mut ctx.func, &mut fc);
        let entry = b.create_block();
        b.switch_to_block(entry);
        let word = if name == "wang_s3_expected_thunk" {
            let callback = compiler.module.declare_func_in_func(thunk, b.func);
            b.ins().func_addr(types::I64, callback)
        } else {
            b.ins().iconst(types::I64, mode)
        };
        b.ins().return_(&[word]);
        b.seal_all_blocks();
        b.finalize(compiler.module.target_config());
        compiler.module.define_function(id, &mut ctx).unwrap();
    }
}

#[test]
#[ignore = "requires the independent S3 test-only cancellation witness"]
fn s3_serial_cancel_and_retired_token_pe() {
    let root = folder();
    let dir = root.join("witness");
    std::fs::create_dir(&dir).unwrap();
    for (name, seed, mode) in [
        ("first_cancelled", 4, 1),
        ("second_cancelled", 4, 2),
        ("failed_then_cancelled", 1, 3),
    ] {
        private_pe(&root, &dir, name, &failure(seed, mode != 3), Some(mode));
    }
}
