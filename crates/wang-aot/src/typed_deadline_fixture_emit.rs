//! Opt-in lowering from closed authored typed-deadline source certificates.
//! No generic task/await lowering, caller-supplied COFF, or ordinary cache participates.
use super::*;
use wang_core::ast::ExprId;
#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
use wang_core::driver::FreestandingWin64DeadlineFixture;
#[cfg(all(feature = "win64-stock-deadline-native", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
use wang_core::driver::Win64StockDeadlineSource;
use wang_core::ir::TypedTaskKind;

#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) const PC0: &str = "wang_private_deadline_fixture_pc0";
#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) const PC1: &str = "wang_private_deadline_fixture_pc1";
#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) const ENTER: &str = "wang_private_deadline_fixture_enter";
#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) const SUBMIT: &str = "wang_private_deadline_fixture_submit";
#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) const OBSERVE: &str = "wang_private_deadline_fixture_observe";
#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) const FAIL: &str = "wang_private_deadline_fixture_fail";
pub(crate) const PRINT: &str = "wang_println_int";
#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) const START: &str = "wang_private_deadline_fixture_mainCRTStartup";
const SHAPE: &str =
    "E_TYPED_TASK_CONTEXT: private deadline fixture requires authored direct launch, await and int32 print";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ObjectRole {
    Production,
    #[cfg(all(test, feature = "private-win64-deadline-fixture"))]
    Fixture,
    #[cfg(all(test, feature = "private-win64-deadline-fixture"))]
    ExpiryFixture,
}

pub(crate) struct Symbols {
    pub(crate) pc0: &'static str,
    pub(crate) pc1: &'static str,
    pub(crate) enter: &'static str,
    pub(crate) submit: &'static str,
    pub(crate) observe: &'static str,
    pub(crate) fail: &'static str,
    pub(crate) start: &'static str,
}

impl ObjectRole {
    pub(crate) fn symbols(self) -> Symbols {
        match self {
            #[cfg(all(test, feature = "private-win64-deadline-fixture"))]
            Self::Fixture => Symbols { pc0: PC0, pc1: PC1, enter: ENTER, submit: SUBMIT,
                observe: OBSERVE, fail: FAIL, start: START },
            #[cfg(all(test, feature = "private-win64-deadline-fixture"))]
            Self::ExpiryFixture => Symbols {
                pc0: "wang_typed_deadline_expiry_fixture_pc0",
                pc1: "wang_typed_deadline_expiry_fixture_pc1",
                enter: "wang_typed_deadline_expiry_fixture_enter",
                submit: "wang_typed_deadline_expiry_fixture_submit",
                observe: "wang_typed_deadline_expiry_fixture_observe",
                fail: "wang_typed_deadline_expiry_fixture_fail",
                start: "wang_typed_deadline_expiry_fixture_mainCRTStartup",
            },
            Self::Production => Symbols {
                pc0: "wang_typed_deadline_win64_pc0",
                pc1: "wang_typed_deadline_win64_pc1",
                enter: "wang_typed_deadline_win64_enter",
                submit: "wang_typed_deadline_win64_submit",
                observe: "wang_typed_deadline_win64_observe",
                fail: "wang_typed_deadline_win64_fail",
                start: "wang_typed_deadline_win64_mainCRTStartup",
            },
        }
    }

    pub(crate) fn strictly_bound_runtime(self) -> bool {
        match self {
            #[cfg(all(test, feature = "private-win64-deadline-fixture"))]
            Self::Fixture => false,
            _ => true,
        }
    }
    pub(crate) fn foreign_namespaces(self) -> &'static [&'static str] {
        match self {
            #[cfg(all(test, feature = "private-win64-deadline-fixture"))]
            Self::Fixture => &[],
            #[cfg(all(test, feature = "private-win64-deadline-fixture"))]
            Self::ExpiryFixture => &["wang_private_deadline_fixture_", "wang_typed_deadline_win64_"],
            Self::Production => &["wang_private_deadline_fixture_", "wang_typed_deadline_expiry_fixture_"],
        }
    }

}

// An actual checked emission; there is no arbitrary COFF constructor.
pub(crate) struct AuthoredCoff {
    bytes: Vec<u8>,
    role: ObjectRole,
}

impl AuthoredCoff {
    pub(crate) fn bytes(&self) -> &[u8] { &self.bytes }
    pub(crate) fn role(&self) -> ObjectRole { self.role }
}

struct Plan { capture: i32 }
struct SiteRef<'a> {
    owner_entry: &'a str,
    worker: &'a str,
    launch: ExprId,
    target: ExprId,
    capture: ExprId,
    root_await: ExprId,
    producer: ExprId,
    worker_await: ExprId,
    assertion: ExprId,
    returned: ExprId,
}

// Only called from the two sealed source constructors, never from a public Build.
macro_rules! exact_sites {
    ($sites:expr) => {{
        let sites = $sites;
        SiteRef {
            owner_entry: sites.owner_entry, worker: sites.worker, launch: sites.launch,
            target: sites.target, capture: sites.capture, root_await: sites.root_await,
            producer: sites.producer, worker_await: sites.worker_await,
            assertion: sites.assertion, returned: sites.returned,
        }
    }};
}


fn immutable_local(p: &CheckedProject, expr: &Expr, local: &str) -> bool {
    matches!(&expr.kind, ExprKind::Ident(name) if name == local)
        && matches!(p.resolutions.get(expr.id as usize), Some(Res::None))
        && p.types.get(expr.id as usize) == Some(&TypedTaskKind::Int32.value_type())
}

fn exact_i32_literal(p: &CheckedProject, expr: &Expr) -> Option<i32> {
    if p.types.get(expr.id as usize) != Some(&TypedTaskKind::Int32.value_type()) {
        return None;
    }
    let n = match (&expr.kind, p.resolutions.get(expr.id as usize)?) {
        (ExprKind::Int(n), Res::None) => *n,
        (ExprKind::Unary { op: UnOp::Neg, expr: magnitude }, Res::Compute { op })
            if op.code == wang_core::ir::Code::Unary(UnOp::Neg) && op.integer.is_none()
                && matches!(p.resolutions.get(magnitude.id as usize), Some(Res::None))
                && p.types.get(magnitude.id as usize) == Some(&Type::Int(wang_core::types::IntTy::I64)) =>
        {
            let ExprKind::Int(n) = &magnitude.kind else { return None };
            if *n < 0 { return None; }
            n.checked_neg()?
        }
        _ => return None,
    };
    i32::try_from(n).ok()
}

impl Plan {
    fn checked(build: &Build, sites: SiteRef<'_>, allow_resolved_policy: bool) -> Option<Self> {
        use wang_core::ast::Stmt;
        let p = &build.program;
        if !p.globals.is_empty() || (!allow_resolved_policy && build.allowed_modules.is_some())
            || !build.pruned_modules.is_empty()
            || p.main_key().as_deref() != Some(sites.owner_entry)
        {
            return None;
        }
        let main = p.functions.get(sites.owner_entry)?;
        let worker = p.functions.get(sites.worker)?;
        if main.key != sites.owner_entry || main.module != p.entry || main.is_async
            || main.is_extern || main.dll.is_some() || main.ret != Type::Void || !main.params.is_empty()
            || !main.annotations.is_empty() || !main.type_params.is_empty() || main.generic_instance.is_some()
            || worker.key != sites.worker || worker.module != main.module || !worker.is_async
            || worker.is_extern || worker.dll.is_some() || p.continuation(sites.worker).is_some()
        {
            return None;
        }
        let [(parameter, parameter_type)] = worker.params.as_slice() else { return None };
        if parameter_type != &TypedTaskKind::Int32.value_type() || &worker.ret != parameter_type {
            return None;
        }
        let [launch_stmt, await_stmt, print_stmt] =
            executable_body(p, main).ok()??.instructions.as_ref() else { return None };
        let Statement::Bind { name: task, init: launch } = &launch_stmt.op else { return None };
        let Statement::Bind { name: result, init: await_expr } = &await_stmt.op else { return None };
        let Statement::Evaluate(print) = &print_stmt.op else { return None };
        let [Stmt::Let { name: task_source, mutable: false, init: launch_source, .. },
             Stmt::Let { name: result_source, mutable: false, init: await_source, .. },
             Stmt::Expr(print_source)] = main.body.as_ref()?.stmts.as_slice() else { return None };
        if task_source != task || result_source != result || task == result
            || launch_source.id != launch.id || await_source.id != await_expr.id || print_source.id != print.id
        {
            return None;
        }
        let launch_plan = p.typed_task_launch(launch)?;
        let wait = p.typed_task_await(await_expr)?;
        let ExprKind::Call { args, .. } = &launch.kind else { return None };
        let [target, capture] = args.as_slice() else { return None };
        let ExprKind::Await(task_operand) = &await_expr.kind else { return None };
        if launch_plan.site != sites.launch || launch_plan.worker != sites.worker
            || launch_plan.result != TypedTaskKind::Int32 || launch_plan.capture != sites.capture
            || target.id != sites.target || capture.id != sites.capture
            || wait.site != sites.root_await || wait.launch != launch_plan.site
            || wait.task_use != task_operand.id || wait.result != launch_plan.result
            || !matches!(&task_operand.kind, ExprKind::Ident(name) if name == task)
        {
            return None;
        }
        let print = Call::lower(print, p.resolutions.get(print.id as usize)?)?;
        let (CallTarget::Builtin("Io.Println"), [printed]) = (print.target, print.arguments())
            else { return None };
        if !immutable_local(p, printed, result) { return None; }
        // The private certificate seals the shape, checked Call/Compute and
        // local binding IDs inside this very Build; rebind the two emitted
        // turns to its worker roots and the exact typed parameter returned.
        let [arm, parked, asserted, ret] = executable_body(p, worker).ok()??.instructions.as_ref()
            else { return None };
        if !matches!(&arm.op, Statement::Bind { init, .. } if init.id == sites.producer)
            || !matches!(&parked.op, Statement::Bind { init, .. } if init.id == sites.worker_await)
            || !matches!(&asserted.op, Statement::Evaluate(expr) if expr.id == sites.assertion)
            || !matches!(&ret.op, Statement::Return(Some(expr)) if expr.id == sites.returned
                && immutable_local(p, expr, parameter))
        {
            return None;
        }
        Some(Self { capture: exact_i32_literal(p, capture)? })
    }
}

#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) fn emit(source: &FreestandingWin64DeadlineFixture) -> Result<AuthoredCoff, String> {
    emit_for_role(source, ObjectRole::Fixture)
}
#[cfg(all(test, feature = "private-win64-deadline-fixture"))]
pub(crate) fn emit_for_role(
    source: &FreestandingWin64DeadlineFixture, role: ObjectRole,
) -> Result<AuthoredCoff, String> {
    let (build, sites) = source.checked();
    let plan = Plan::checked(build, exact_sites!(sites), false).ok_or(SHAPE)?;
    if role == ObjectRole::ExpiryFixture && plan.capture != 60_000 {
        return Err("E_TYPED_TASK_CONTEXT: private deadline expiry fixture requires capture 60000".into());
    }
    emit_plan(plan, role)
}
#[cfg(all(feature = "win64-stock-deadline-native", target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn emit_stock(source: &Win64StockDeadlineSource) -> Result<AuthoredCoff, String> {
    let (build, sites, capture) = source.checked();
    let plan = Plan::checked(build, exact_sites!(sites), true).ok_or(SHAPE)?;
    if plan.capture != capture {
        return Err("E_TYPED_TASK_CONTEXT: native deadline capture differs from its checked source".into());
    }
    emit_plan(plan, ObjectRole::Production)
}

fn emit_plan(plan: Plan, role: ObjectRole) -> Result<AuthoredCoff, String> {
    let names = role.symbols();

    let target = Triple::host();
    if !is_win64_msvc(&target) || std::env::var_os("WANG_AOT_CC").is_some() {
        return Err("private deadline fixture requires Win64 MSVC self-link".into());
    }
    let mut flags = settings::builder();
    flags.set("is_pic", "false").map_err(|e| e.to_string())?;
    flags.set("use_colocated_libcalls", "false").map_err(|e| e.to_string())?;
    let isa = cranelift_codegen::isa::lookup(target).map_err(|e| format!("{e:?}"))?
        .finish(settings::Flags::new(flags)).map_err(|e| e.to_string())?;
    let mut module = ObjectModule::new(
        ObjectBuilder::new(isa, "wang_private_deadline_authored", default_libcall_names())
            .map_err(|e| e.to_string())?,
    );
    let p = types::I64;
    let n = types::I32;
    let enter = declare(&mut module, names.enter, Linkage::Import, &[], &[p])?;
    let submit = declare(&mut module, names.submit, Linkage::Import, &[n], &[p])?;
    let observe = declare(&mut module, names.observe, Linkage::Import, &[p], &[p])?;
    let fail = declare(&mut module, names.fail, Linkage::Import, &[], &[])?;
    let print = declare(&mut module, PRINT, Linkage::Import, &[p], &[])?;
    let pc0 = declare(&mut module, names.pc0, Linkage::Export, &[n], &[p])?;
    let pc1 = declare(&mut module, names.pc1, Linkage::Export, &[n], &[n])?;
    let main = declare(&mut module, "main", Linkage::Export, &[n, p], &[n])?;

    // Emit the private checked turns before main, so its relocation span
    // can be verified separately within the ordinary COFF .text section.
    define(&mut module, pc0, |_, b, entry| {
        let capture = b.block_params(entry)[0];
        let bits = b.ins().uextend(p, capture);
        let request = b.ins().iadd_imm(bits, 1);
        b.ins().return_(&[request]);
    })?;
    define(&mut module, pc1, |_, b, entry| {
        let capture = b.block_params(entry)[0];
        b.ins().return_(&[capture]);
    })?;
    define(&mut module, main, |m, b, _| {
        let start_ok = b.create_block();
        let submitted = b.create_block();
        let natural = b.create_block();
        let failed = b.create_block();
        let enter = m.declare_func_in_func(enter.0, b.func);
        let submit = m.declare_func_in_func(submit.0, b.func);
        let observe = m.declare_func_in_func(observe.0, b.func);
        let fail = m.declare_func_in_func(fail.0, b.func);
        let print = m.declare_func_in_func(print.0, b.func);
        // The fixture linker proves all five imported definitions belong to
        // this exact PE. Keep them undefined in this object, but require
        // native relative call relocations rather than far address loads.
        for reference in [enter, submit, observe, fail, print] {
            b.func.dfg.ext_funcs[reference].colocated = true;
        }

        let call = b.ins().call(enter, &[]);
        let entered = b.inst_results(call)[0];
        let ok = b.ins().icmp_imm_s(IntCC::Equal, entered, 1);
        b.ins().brif(ok, start_ok, &[], failed, &[]);
        b.switch_to_block(start_ok);
        let arg = b.ins().iconst(n, i64::from(plan.capture));
        let request = b.ins().call(submit, &[arg]);
        let ticket = b.inst_results(request)[0];
        let ok = b.ins().icmp_imm_s(IntCC::Equal, ticket, 1);
        b.ins().brif(ok, submitted, &[], failed, &[]);
        b.switch_to_block(submitted);
        let observation = b.ins().call(observe, &[ticket]);
        let packet = b.inst_results(observation)[0];
        let shift = b.ins().iconst(p, 32);
        let tag = b.ins().ushr(packet, shift);
        let ok = b.ins().icmp_imm_s(IntCC::Equal, tag, 1);
        b.ins().brif(ok, natural, &[], failed, &[]);
        b.switch_to_block(natural);
        let bits = b.ins().ireduce(n, packet);
        let result = b.ins().sextend(p, bits);
        b.ins().call(print, &[result]);
        let success = b.ins().iconst(n, 0);
        b.ins().return_(&[success]);
        b.switch_to_block(failed);
        b.ins().call(fail, &[]);
        b.ins().trap(cranelift_codegen::ir::TrapCode::user(1).expect("valid trap code"));
    })?;
    module.finish().emit().map(|bytes| AuthoredCoff { bytes, role }).map_err(|e| e.to_string())
}

fn declare(
    module: &mut ObjectModule, name: &str, linkage: Linkage,
    inputs: &[cranelift_codegen::ir::Type], results: &[cranelift_codegen::ir::Type],
) -> Result<(FuncId, Signature), String> {
    let mut sig = module.make_signature();
    sig.params.extend(inputs.iter().copied().map(AbiParam::new));
    sig.returns.extend(results.iter().copied().map(AbiParam::new));
    let id = module.declare_function(name, linkage, &sig).map_err(|e| e.to_string())?;
    Ok((id, sig))
}

fn define(
    module: &mut ObjectModule, (id, sig): (FuncId, Signature),
    body: impl FnOnce(&mut ObjectModule, &mut FunctionBuilder<'_>, cranelift_codegen::ir::Block),
) -> Result<(), String> {
    let mut ctx = Context::new();
    ctx.func = cranelift_codegen::ir::Function::with_name_signature(
        UserFuncName::user(0, id.as_u32()), sig,
    );
    let mut func_ctx = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut ctx.func, &mut func_ctx);
    let entry = b.create_block();
    b.append_block_params_for_function_params(entry);
    b.switch_to_block(entry);
    body(module, &mut b, entry);
    b.seal_all_blocks();
    b.finalize(module.target_config());
    module.define_function(id, &mut ctx).map_err(|e| e.to_string())
}
