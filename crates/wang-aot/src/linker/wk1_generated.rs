//! Private Win64 test image. No public compiler entry, test-mode launcher,
//! cache, installer or toolchain invocation. A dedicated object is required:
//! the ordinary (argc, argv) main has no way to convey this stack borrow.
use crate::{
    tests::in_memory_build, types, AbiParam, AotCompiler, Context, FuncId, FunctionBuilder,
    FunctionBuilderContext, InstBuilder, IntCC, Linkage, Module, Signature, UserFuncName,
};
use cranelift_object::object::{self, Object, ObjectSymbol};
use std::collections::BTreeSet;
use wang_core::ast::{Expr, ExprId, ExprKind, Stmt, StrSeg};
use wang_core::checker::{CheckedProject, FnDef, Res};
use wang_core::driver::Build;
use wang_core::ir::{
    executable_body, Call, CallTarget, Inputs, ResumeEdge, ResumePc, ResumeRegion, ResumeSlot,
    Statement,
};
use wang_core::types::{IntTy, Type};

const SOURCE: &str = include_str!("../../tests/fixtures/windows_wk1_generated.wang.txt");

const PARKED: &str = include_str!("../../tests/fixtures/windows_wk1_owned.wang.txt");

#[derive(Debug, PartialEq, Eq)]
struct Owned {
    independent: ExprId,
    delay: i64,
    cancel: ExprId,
    // Preserve the proof of the other duration, cancellation receiver and
    // the worker's real failure edge. These indices never become handles.
    operands: [ExprId; 4],
}

#[derive(Debug, PartialEq, Eq)]
struct Entry {
    owned: Option<Owned>,
    root: String,
    worker: String,
    timer: ExprId,
    launch: ExprId,
    delay: i64,
    operands: [ExprId; 9],
}

fn plain(f: &FnDef) -> bool {
    !f.is_pub && !f.is_extern && f.dll.is_none() && !crate::is_method_key(&f.key)
        && f.annotations.is_empty() && f.ret == Type::Void && f.type_params.is_empty()
        && f.take_params.is_empty() && f.mutable_params.is_empty() && f.generic_instance.is_none()
        && !f.is_specialization_template()
}

fn call<'a>(p: &'a CheckedProject, expr: &'a Expr) -> Option<Call<'a>> {
    Call::lower(expr, p.resolutions.get(expr.id as usize)?)
}

fn local(p: &CheckedProject, e: &Expr, name: &str, ty: &Type) -> bool {
    matches!(&e.kind, ExprKind::Ident(id) if id == name)
        && p.types.get(e.id as usize) == Some(ty)
        && matches!(p.resolutions.get(e.id as usize), Some(Res::None))
}

fn immutable(stmt: &Stmt, binding: &str, value: &Expr) -> bool {
    matches!(stmt, Stmt::Let { name, init, mutable: false, .. }
        if name == binding && init.id == value.id)
}

// Prove the entire program slice before declaring any private symbol. No
// FnRef by spelling, user-manufactured Task, extra producer, hidden global,
// mutable alias, synchronous Join, caller-provided descriptor or value oracle.
fn project(p: &CheckedProject) -> Option<Entry> {
    if !p.globals.is_empty() || !p.uses_deadline_tasks() || !p.uses_resumable_tasks() {
        return None;
    }
    let root = p.main_key()?;
    let main = p.functions.get(&root)?;
    if !plain(main) || main.module != p.entry || main.is_async || !main.params.is_empty()
        || root != format!("m{}::main", p.entry) || p.continuation(&root).is_some()
    { return None; }
    let body = executable_body(p, main).ok()??;
    let (a, b, extra) = match (body.instructions.as_ref(), main.body.as_ref()?.stmts.as_slice()) {
        ([a, b], [s, t]) => ((a, s), (b, t), None),
        ([a, other, b, request], [s, u, t, v]) => {
            ((a, s), (b, t), Some((other, u, request, v)))
        }
        _ => return None,
    };
    let ((a, timer_stmt), (b, join_stmt)) = (a, b);
    let Statement::Bind { name: timer_name, init: timer } = &a.op else { return None };
    let Statement::Bind { name: waiter_name, init: launch } = &b.op else { return None };
    if !immutable(timer_stmt, timer_name, timer) || !immutable(join_stmt, waiter_name, launch)
        || timer_name == waiter_name || p.types.get(timer.id as usize)? != &Type::Task
        || p.types.get(launch.id as usize)? != &Type::Task
    { return None; }
    let after = call(p, timer)?;
    let (CallTarget::Builtin("Task.AfterMs"), [duration]) = (after.target, after.arguments())
        else { return None };
    let ExprKind::Int(delay) = &duration.kind else { return None };
    if !(0..=60000).contains(delay) || (extra.is_none() && *delay > 1000)
        || p.types.get(duration.id as usize)? != &Type::Int(IntTy::I32)
    { return None; }
    let spawn = call(p, launch)?;
    let (CallTarget::Builtin("Task.LaunchResumable"), [function, capture]) =
        (spawn.target, spawn.arguments()) else { return None };
    let Res::FnRef { module, name } = p.resolutions.get(function.id as usize)? else { return None };
    let key = format!("m{module}::{name}");
    let worker = p.functions.get(&key)?;
    let [(target, Type::Task)] = worker.params.as_slice() else { return None };
    let Type::Fn(params, ret) = p.types.get(function.id as usize)? else { return None };
    if *module != p.entry || !plain(worker) || !worker.is_async || worker.key != key
        || worker.module != *module || &worker.name != name
        || !matches!(&function.kind, ExprKind::Ident(id) if id == name)
        || !matches!(params.as_slice(), [Type::Task]) || **ret != Type::Void
        || !local(p, capture, timer_name, &Type::Task) || !p.may_unwind_fallible_task(&key)
    { return None; }

    let plan = p.continuation(&key)?;
    let [site] = plan.sites.as_slice() else { return None };
    if !matches!(plan.slots.as_slice(), [ResumeSlot::Task]) || !plan.spills.is_empty()
        || plan.deadline_start.is_some() || plan.child_start.is_some() || plan.unit_await.is_some()
        || plan.counted_loop.is_some() || site.pc != ResumePc::FIRST
        || site.region != ResumeRegion::ROOT || site.edge != ResumeEdge::Stop
        || site.task_slot != 0 || site.alternate_task.is_some() || site.incoming_mask != 0
        || site.outgoing_mask != 0 || site.new_spill_mask != 0 || site.writeback_mask != 0
        || plan.packed_targets() != 1 << 16 || plan.packed_edges() != 0
    { return None; }

    let worker_body = executable_body(p, worker).ok()??;
    let slice = site.instructions(worker_body)?;
    if !std::ptr::eq(slice, worker_body.instructions.as_ref()) { return None; }
    let [wait, tail] = slice else { return None };
    let Statement::Bind { name: flag, init: ready } = &wait.op else { return None };
    let [binding, _] = worker.body.as_ref()?.stmts.as_slice() else { return None };
    if !immutable(binding, flag, ready) || flag == target || ready.id != site.await_id
        || p.types.get(ready.id as usize)? != &Type::Bool
    { return None; }
    let ExprKind::Await(inner) = &ready.kind else { return None };
    let Res::Compute { op } = p.resolutions.get(ready.id as usize)? else { return None };
    let Inputs::AwaitTaskJoin(join) = op.bind(ready).ok()? else { return None };
    let method = call(p, inner)?;
    if !matches!((method.target, method.arguments()),
        (CallTarget::BuiltinMethod { name: "Join", receiver }, []) if receiver.id == join.task.id)
        || !local(p, join.task, target, &Type::Task)
    { return None; }
    let Statement::Branch { condition, if_true, if_false } = &tail.op else { return None };
    if !local(p, condition, flag, &Type::Bool) { return None; }
    let [output] = if_true.instructions.as_ref() else { return None };
    let Statement::Evaluate(print) = &output.op else { return None };
    let write = call(p, print)?;
    let (CallTarget::Builtin("Io.Println"), [word]) = (write.target, write.arguments())
        else { return None };
    if !matches!(&word.kind, ExprKind::Int(_))
        || !matches!(p.types.get(word.id as usize)?, Type::Int(_) | Type::LitInt(_))
    { return None; }
    let owned = match (extra, if_false.as_ref()) {
        (None, None) => None,
        (Some((other, u, request, v)), Some(taken)) => {
            let Statement::Bind { name: other_name, init: independent } = &other.op else { return None };
            let Statement::Bind { name: result_name, init: cancel } = &request.op else { return None };
            let names = BTreeSet::from([timer_name, waiter_name, other_name, result_name]);
            if names.len() != 4 || !immutable(u, other_name, independent)
                || !immutable(v, result_name, cancel)
                || p.types.get(independent.id as usize)? != &Type::Task
                || p.types.get(cancel.id as usize)? != &Type::Bool
            { return None; }
            let second = call(p, independent)?;
            let (CallTarget::Builtin("Task.AfterMs"), [arg]) = (second.target, second.arguments())
                else { return None };
            let ExprKind::Int(ms) = &arg.kind else { return None };
            if p.types.get(arg.id as usize)? != &Type::Int(IntTy::I32)
                || !(1..=1000).contains(ms) || ms >= delay
            { return None; }
            let request = call(p, cancel)?;
            let (CallTarget::BuiltinMethod { name: "Cancel", receiver }, []) =
                (request.target, request.arguments()) else { return None };
            if !local(p, receiver, timer_name, &Type::Task) { return None; }
            let [failure] = taken.instructions.as_ref() else { return None };
            let Statement::Evaluate(panic) = &failure.op else { return None };
            let fault = call(p, panic)?;
            let (CallTarget::Builtin("Panic"), [text]) = (fault.target, fault.arguments())
                else { return None };
            if !matches!(&text.kind, ExprKind::Str(parts)
                if parts.iter().all(|part| matches!(part, StrSeg::Text(_))))
            { return None; }
            Some(Owned {
                independent: independent.id,
                delay: *ms,
                cancel: cancel.id,
                operands: [arg.id, receiver.id, panic.id, text.id],
            })
        }
        _ => return None,
    };
    let operands = [duration.id, function.id, capture.id, ready.id, inner.id,
        join.task.id, condition.id, print.id, word.id];
    let mut seen = BTreeSet::new();
    for id in [timer.id, launch.id].into_iter().chain(operands) {
        if !seen.insert(id) { return None; }
    }
    if let Some(scope) = &owned {
        for id in [scope.independent, scope.cancel].into_iter().chain(scope.operands) {
            if !seen.insert(id) { return None; }
        }
    }
    Some(Entry { root, worker: key, timer: timer.id, launch: launch.id, delay: *delay, operands, owned })
}

enum Body<'a> {
    Forbidden,
    Constant(i64),
    Address(FuncId),
    Issue(&'a Entry, FuncId),
}

fn define(
    compiler: &mut AotCompiler<'_>, id: FuncId, sig: Signature, body: Body<'_>,
) -> Result<(), String> {
    let mut ctx = Context::new();
    ctx.func = cranelift_codegen::ir::Function::with_name_signature(
        UserFuncName::user(0, id.as_u32()), sig,
    );
    let mut state = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut ctx.func, &mut state);
    let entry = b.create_block();
    b.append_block_params_for_function_params(entry);
    b.switch_to_block(entry);
    match body {
        Body::Forbidden => {
            b.ins().trap(cranelift_codegen::ir::TrapCode::user(1).unwrap());
        }
        Body::Constant(v) => {
            let constant = b.ins().iconst(types::I64, v);
            b.ins().return_(&[constant]);
        }
        Body::Address(thunk) => {
            let f = compiler.module.declare_func_in_func(thunk, b.func);
            let address = b.ins().func_addr(types::I64, f);
            b.ins().return_(&[address]);
        }
        Body::Issue(proof, thunk) => {
            let after = compiler.hosted_import("wang_wk1_after_v2", &[types::I64; 3], &[types::I64])?;
            let launch = compiler.hosted_import("wang_wk1_launch_v2", &[types::I64; 4], &[types::I64])?;
            let issuer = b.block_params(entry)[0];
            let create = b.ins().iconst(types::I64, i64::from(proof.timer));
            let delay = b.ins().iconst(types::I64, proof.delay);
            let timer = compiler.call_runtime(&mut b, after, &[issuer, create, delay])
                .ok_or("WK1 missing timer receipt")?;
            let absent = b.ins().icmp_imm_s(IntCC::Equal, timer, 0);
            let issue = b.create_block();
            let denied = b.create_block();
            b.ins().brif(absent, denied, &[], issue, &[]);
            b.switch_to_block(denied);
            b.ins().return_(&[timer]); // no second statement on a protocol refusal
            b.switch_to_block(issue);
            let peer = if let Some(scope) = &proof.owned {
                let site = b.ins().iconst(types::I64, i64::from(scope.independent));
                let delay = b.ins().iconst(types::I64, scope.delay);
                let independent = compiler.call_runtime(&mut b, after, &[issuer, site, delay])
                    .ok_or("WK1 missing independent timer receipt")?;
                let missing = b.ins().icmp_imm_s(IntCC::Equal, independent, 0);
                let next = b.create_block();
                let stop = b.create_block();
                b.ins().brif(missing, stop, &[], next, &[]);
                b.switch_to_block(stop);
                b.ins().return_(&[independent]);
                b.switch_to_block(next);
                Some(independent)
            } else {
                None
            };
            let post = b.ins().iconst(types::I64, i64::from(proof.launch));
            let f = compiler.module.declare_func_in_func(thunk, b.func);
            let address = b.ins().func_addr(types::I64, f);
            let waiter = compiler.call_runtime(&mut b, launch, &[issuer, post, timer, address])
                .ok_or("WK1 missing Join receipt")?;
            if let Some(scope) = &proof.owned {
                let missing = b.ins().icmp_imm_s(IntCC::Equal, waiter, 0);
                let next = b.create_block();
                let stop = b.create_block();
                b.ins().brif(missing, stop, &[], next, &[]);
                b.switch_to_block(stop);
                b.ins().return_(&[waiter]);
                b.switch_to_block(next);
                // The bool local is unused. Its side effect is not. The actual
                // requested Task is the same checked value from the first call.
                let cancel = compiler.hosted_import("wang_wk1_cancel_v2", &[types::I64; 3], &[types::I64])?;
                let site = b.ins().iconst(types::I64, i64::from(scope.cancel));
                // Test-image observation only. Exercise the same real FS gateway against
                // the other genuine task, never construct a synthetic graph or token.
                let proof_edge = compiler.hosted_import(
                    "wang_wk1_verify_owner_v2", &[types::I64; 4], &[],
                )?;
                let peer = peer.ok_or("WK1 missing peer admission")?;
                compiler.call_runtime(&mut b, proof_edge, &[issuer, site, timer, peer]);
                let _requested = compiler.call_runtime(&mut b, cancel, &[issuer, site, timer])
                    .ok_or("WK1 missing cancellation receipt")?;
            }
            // Only the private startup sees this extra receipt. Neither it nor the
            // issuer is a Wang result, input, global, spill or worker argument.
            b.ins().return_(&[waiter]);
        }
    }
    b.seal_all_blocks();
    b.finalize(compiler.module.target_config());
    compiler.module.define_function(id, &mut ctx).map_err(|e| format!("WK1: {e:?}"))
}

fn generate(build: &Build, proof: &Entry) -> Result<Vec<u8>, String> {
    if project(&build.program).as_ref() != Some(proof) {
        return Err("missing or changed checked WK1 entry".into());
    }
    let mut compiler = AotCompiler::new(build, false, None, Vec::new(), false)?;
    compiler.check_register_storage()?;
    if !compiler.self_link_win64 || compiler.hosted_win64_leaf || compiler.test_mode
        || compiler.packets.is_some() || !compiler.pruned_names.is_empty()
        || compiler.funcs.len() != 2 || !compiler.funcs.contains_key(&proof.root)
        || !compiler.funcs.contains_key(&proof.worker)
    { return Err("WK1 needs only the two proven local functions".into()); }

    // Direct Win64 imports, no runtime selector. Reuse the existing checked
    // resume body AND 3-argument thunk (including its release-only arm).
    compiler.runtime.cancel_check = compiler.hosted_import(
        "wang_wk1_cancel_check_v2", &[], &[types::I64],
    )?;
    compiler.runtime.task_failure_pending = compiler.hosted_import(
        "wang_wk1_failure_check_v2", &[], &[types::I64],
    )?;
    if proof.owned.is_some() {
        compiler.runtime.task_panic_str = compiler.hosted_import(
            "wang_wk1_panic_v2", &[types::I64], &[],
        )?;
    }
    let thunk = compiler.resume_thunk(&proof.worker)?;
    // new() predeclared the ordinary synchronous signatures. Neither grants
    // access to this image; only the specialized entry below takes the borrow.
    for key in [&proof.root, &proof.worker] {
        let (id, sig) = compiler.funcs[key].clone();
        define(&mut compiler, id, sig, Body::Forbidden)?;
    }
    let ids = (u64::from(proof.launch) << 32 | u64::from(proof.timer)) as i64;
    let (side, duration) = proof.owned.as_ref().map_or((0, 0), |scope| {
        ((u64::from(scope.cancel) << 32 | u64::from(scope.independent)) as i64, scope.delay)
    });
    for (name, body) in [
        ("wang_wk1_side_sites_v2", Body::Constant(side)),
        ("wang_wk1_side_delay_v2", Body::Constant(duration)),
        ("wang_wk1_expected_join_v2", Body::Address(thunk)),
        ("wang_wk1_sites_v2", Body::Constant(ids)),
        ("wang_wk1_duration_v2", Body::Constant(proof.delay)),
        ("wang_wk1_main_v2", Body::Issue(proof, thunk)),
    ] {
        let mut sig = Signature::new(compiler.call_conv);
        if matches!(&body, Body::Issue(..)) { sig.params.push(AbiParam::new(types::I64)); }
        sig.returns.push(AbiParam::new(types::I64));
        let id = compiler.module.declare_function(name, Linkage::Export, &sig)
            .map_err(|e| e.to_string())?;
        define(&mut compiler, id, sig, body)?;
    }
    if !compiler.thunks.is_empty() || compiler.resume_thunk_ids.len() != 1 ||
        compiler.runtime.imports.iter().any(|i| i.bound.is_some() && i.name != "wang_println_int"
            && !(proof.owned.is_some() && (i.name == "wang_str_new" || i.name == "wang_rt_free_str")))
    { return Err("WK1 image would import extra runtime operations".into()); }
    let bytes = compiler.module.finish().emit().map_err(|e| e.to_string())?;
    let code = object::File::parse(bytes.as_slice()).map_err(|e| e.to_string())?;
    let mut required = BTreeSet::from([
        "wang_wk1_after_v2", "wang_wk1_launch_v2", "wang_wk1_cancel_check_v2", "wang_println_int",
    ]);
    if proof.owned.is_some() {
        required.extend(["wang_wk1_cancel_v2", "wang_wk1_panic_v2", "wang_wk1_verify_owner_v2",
            "wang_wk1_failure_check_v2", "wang_str_new"]);
    }
    for symbol in code.symbols().filter(|s| s.is_undefined()) {
        let name = symbol.name().map_err(|e| e.to_string())?;
        if !required.remove(name) && name != "wang_wk1_failure_check_v2"
            && !(proof.owned.is_some() && name == "wang_rt_free_str")
        {
            return Err(format!("WK1 unexpected import: {name}"));
        }
    }
    if !required.is_empty() { return Err(format!("WK1 missing imports: {required:?}")); }
    Ok(bytes)
}

#[test]
fn wk1_root_v2_requires_checked_site_identity() {
    let build = in_memory_build(SOURCE);
    let mut proof = project(&build.program).unwrap();
    std::mem::swap(&mut proof.timer, &mut proof.launch);
    assert!(generate(&build, &proof).is_err());
    let other = in_memory_build(&SOURCE.replace("let waiter =", "let another = Task.AfterMs(0); let waiter ="));
    assert!(project(&other.program).is_none());
    let plain = in_memory_build(&SOURCE.replace("observe", "consume").replace("42", "37"));
    assert!(project(&plain.program).is_some());
}

#[test]
fn wk1_owned_root_requires_the_correct_capabilities() {
    let build = in_memory_build(PARKED);
    let mut proof = project(&build.program).unwrap();
    let other = proof.owned.as_mut().unwrap();
    std::mem::swap(&mut other.cancel, &mut other.independent);
    assert!(generate(&build, &proof).is_err());
    for changed in [
        PARKED.replace("timer.Cancel()", "independent.Cancel()"),
        PARKED.replace("timer.Cancel()", "waiter.Cancel()"),
        PARKED.replace("observe, timer", "observe, independent"),
        PARKED.replace("30000", "1000"),
    ] {
        assert!(project(&in_memory_build(&changed).program).is_none());
    }
}

fn scratch() -> std::path::PathBuf {
    let dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../build/private-wk1-generated-v2").canonicalize().unwrap();
    assert!(dir.is_dir());
    dir
}

// Materialize only for a separately authorized local gate. Neither this
// function nor the linker below runs C, starts a child or installs assets.
#[test]
#[ignore = "fresh isolated directory and authorized private Win64 gate only"]
fn emit_wk1_generated_v2() {
    emit(SOURCE);
}

#[test]
#[ignore = "one fresh isolated directory and authorized private Win64 lifecycle gate only"]
fn emit_wk1_owned_v2() {
    emit(PARKED);
}

fn emit(source: &str) {
    use std::io::Write;
    let build = in_memory_build(source);
    let proof = project(&build.program).expect("unproved WK1 image");
    let code = generate(&build, &proof).unwrap();
    let dir = scratch();
    let source = projection::source();
    for (name, bytes) in [("entry.obj", code.as_slice()), ("wk1.c", source.as_bytes())] {
        let mut output = std::fs::OpenOptions::new()
            .create_new(true).write(true).open(dir.join(name)).unwrap();
        output.write_all(bytes).unwrap();
    }
    eprintln!("{proof:?}");
}

#[test]
#[ignore = "only after an independently audited fresh private /c and chkstk assembly"]
fn self_link_wk1_generated_v2() {
    use sha2::{Digest, Sha256};
    let dir = scratch();
    let pe = dir.join("generated.exe");
    assert!(!pe.exists());
    assert_eq!(std::fs::read(dir.join("wk1.c")).unwrap(), projection::source().as_bytes());
    // The outside owner supplies hashes after checking the fresh same-source
    // compiler and assembler receipts. A name or file timestamp is insufficient.
    let read = |name: &str, variable: &str| {
        let bytes = std::fs::read(dir.join(name)).unwrap();
        let digest = format!("{:x}", Sha256::digest(&bytes));
        assert!(digest.eq_ignore_ascii_case(&std::env::var(variable).unwrap()), "{name}");
        bytes
    };
    let code = read("entry.obj", "WK1_ENTRY_SHA256");
    let runtime = read("wk1.obj", "WK1_RUNTIME_SHA256");
    let stack = read("chkstk.obj", "WK1_STACK_SHA256");
    let object = object::File::parse(runtime.as_slice()).unwrap();
    let defines: BTreeSet<_> = object.symbols().filter(|s| s.is_definition())
        .filter_map(|s| s.name().ok()).collect();
    for name in ["mainCRTStartup", "wang_wk1_after_v2", "wang_wk1_launch_v2",
                 "wang_wk1_cancel_check_v2", "wang_wk1_failure_check_v2",
                 "wang_wk1_cancel_v2", "wang_wk1_panic_v2", "wang_wk1_verify_owner_v2",
                 "wang_str_new", "wang_task_record_panic", "wang_println_int"] {
        assert!(defines.contains(name), "{name}");
    }
    for name in ["wang_task_after_ms", "wang_task_spawn_resumable", "wang_task_join",
                 "wang_task_drain", "wang_cancel_check", "wang_task_failure_pending"] {
        assert!(!defines.contains(name), "{name}");
    }
    super::coff::link_pe32plus(
        &[&code, &runtime, &stack], &pe, super::WindowsSubsystem::Console,
    ).unwrap();
}

mod projection {
    //! Test-only standalone FS source for the one generated root. Never
    //! concatenate the old runtime (including its own scheduler/main), run a C
    //! tool, or fall back to the installed runtime. Only complete declarations /
    //! definitions are selected. Fail closed if an upstream slice moves.
    use sha2::{Digest, Sha256};

    fn part(src: &str, sha256: &str, ranges: &[(usize, usize)], out: &mut String) {
        let lf = src.replace("\r\n", "\n");
        assert_eq!(format!("{:x}", Sha256::digest(lf.as_bytes())), sha256);
        let lines: Vec<_> = lf.lines().collect();
        for &(lo, hi) in ranges {
            assert!(lo > 0 && lo <= hi && hi <= lines.len());
            for l in &lines[lo - 1..hi] {
                out.push_str(l);
                out.push('\n');
            }
        }
    }

    pub(super) fn source() -> String {
        let mut out = String::from(
            "#if !defined(WANG_FREESTANDING) || WANG_FREESTANDING != 1 || \
             !defined(WANG_PRIVATE_WK1_GENERATED_ROOT_V2) || WANG_PRIVATE_WK1_GENERATED_ROOT_V2 != 1 || \
             defined(WANG_PRIVATE_LOCAL_IO_PROBE) || defined(WANG_WK1_FS_COMPILE_ONLY) || defined(__cplusplus)\n\
             #error isolated WK1 generated test image only\n#endif\n",
        );
        macro_rules! whole {
            ($file:literal) => {
                out.push_str(&include_str!(concat!("../", $file)).replace("\r\n", "\n"));
                out.push('\n');
            };
        }
        // Existing ordinary decoder, FS width/arena/locks, integer output and the
        // real fallible panic recorder + current-task read. One Task/frame registry
        // and service storage. No old graph, terminal helper, drain or loader.
        part(include_str!("../runtime.c"),
            "3fe0f37f996f641ed91f8743c23c4394d6af2a55de2a4a8dcc70cac1e9f9fe5c",
            &[(23, 122), (129, 430), (472, 476), (608, 608), (1417, 1445),
              (1506, 1532), (1582, 1603), (1661, 1667), (1896, 2008),
              (2054, 2059), (2663, 2676)], &mut out);
        whole!("deadline_queue.inc");
        part(include_str!("../deadline_runtime_fs.inc"),
            "a4bc68655fd65cca79d949619d84a7dc819ee96b6fb5a60eb660d0e50921a5d8", &[(4, 23)], &mut out);
        whole!("task_wk1_types.inc");
        part(include_str!("../task_wk1_api.inc"),
            "ed94adefeb5721cbf67300737b86cfb6d49f848b267ae07b9f42f57708cc1f5b",
            &[(14, 17), (28, 28), (36, 38), (49, 50), (59, 63),
              (68, 70), (77, 78), (86, 106)], &mut out);
        whole!("task_wk1_decisions.inc");
        // FS policy without the former executable shell (no unanchored wk_run).
        part(include_str!("../task_exec_fs.inc"),
            "8bd6c489fbbc850d486f1eca616fbc35c6562378ded058f1e55190b9025ce94b",
            &[(22, 296), (311, 319), (395, 409), (436, 536)], &mut out);
        whole!("task_wk1_graph.inc");
        whole!("task_wk1_terminal.inc");
        whole!("task_wk1_ready.inc");
        part(include_str!("../task_wk1_channel_ops.inc"),
            "b8af4f7ae9e1ed2db4a6beb94d1672b46dfca6826e51bac89b4c699e8dde0999", &[(25, 43)], &mut out);
        whole!("task_wk1_turn_v1.inc");
        // Keep only the trusted enter/leave/R path; the older shell required
        // missing custody ports. Include exactly one checked invocation body
        // with v2 as the only FS receiver and resubmitter.
        part(include_str!("../task_wk1_turn_fs_v1.inc"),
            "47effd2c3242e8c82db8d717bc7e348e35f0c96bf6ac00fb99930a7b8a59fd93", &[(12, 15), (39, 135)], &mut out);
        part(include_str!("../task_wk1_invoke_v1.inc"),
            "d1222db38dccb3e2325b47024fbbd940d16aa8640266df9f8f8812dc59c18653",
            &[(9, 27), (29, 356), (365, 376)], &mut out);
        whole!("task_wk1_custody_fs_v2.inc");
        whole!("task_wk1_fs_entry_v2.inc");
        whole!("task_wk1_deadline.inc");
        whole!("task_wk1_fs_root_v2.inc");
        out.push_str(&include_str!("../../tests/fixtures/windows_wk1_root_v2.inc").replace("\r\n", "\n"));
        out
    }
}
