//! One signed explicit schedule; a direct root start and a discarded
//! child in a plain Task callback share generated code, never authority.
use super::typed_drain::Pending;
use super::*;
use wang_core::ir::{AsyncOutput, AsyncScheduled};

pub(super) const ROUTE: i64 = 0xe24f0034;
const ADMISSION: i64 = ROUTE | (1_i64 << 40) | (2_i64 << 41) | (1_i64 << 46);

// The root installs a permit at its checked expression. Only compilation
// of the certified parent body creates the other permit. Consume either
// before evaluating any capture or reaching a cached resume thunk.
pub(super) fn consume_start(
    p: &CheckedProject,
    state: &mut FnState,
    key: &str,
    typed: bool,
    scoped: bool,
    targets: i64,
) -> Result<bool, String> {
    let Some(s) = p.async_scheduled_for(key) else {
        return Ok(false);
    };
    let expected = if scoped {
        s.child_start()
    } else {
        s.root_start()
    };
    if !typed
        || key != s.child_key()
        || targets != ADMISSION
        || !s.matches(p)
        || !matches!(state.drain.take(),Some(Pending::Scheduled(id)) if id==expected)
    {
        return Err("missing scheduled start authority".into());
    }
    Ok(true)
}

impl AotCompiler<'_> {
    pub(super) fn bind_scheduled_entry(
        &mut self,
        b: &mut FunctionBuilder,
        key: &str,
        ctx: Value,
    ) -> Result<(), String> {
        let s = self
            .program
            .async_scheduled_for(key)
            .filter(|s| s.parent_key() == key && s.matches(self.program))
            .ok_or("missing scheduled parent")?;
        let thunk = self.resume_thunk(s.child_key())?;
        let thunk = self.module.declare_func_in_func(thunk, b.func);
        let entry = b
            .ins()
            .func_addr(self.module.target_config().pointer_type(), thunk);
        // Same private generated-code identity slot as seeded selection;
        // this parent has no seed or transport channel.
        b.ins().store(MemFlagsData::trusted(), entry, ctx, 11 * 8);
        Ok(())
    }

    pub(super) fn emit_scheduled_call(
        &mut self,
        b: &mut FunctionBuilder,
        state: &mut FnState,
        source: &Expr,
        plan: Call<'_>,
        s: &AsyncScheduled,
    ) -> Result<Value, String> {
        if !s.matches(self.program) || state.unit_delivery.is_some() {
            return Err("invalid scheduled site".into());
        }
        let id = source.id;
        let args = plan.arguments();
        if id == s.launch() && state.drain.is_none() {
            let permit = typed_scope::Launch::checked(self.program, source, plan)?;
            return self.emit_task_spawn(
                b,
                state,
                s.parent_key(),
                &args[1..],
                None,
                TaskLaunch::Handoff(permit),
            );
        }
        let CallTarget::Function {
            module,
            name,
            is_extern: false,
        } = plan.target
        else {
            return Err("expected direct scheduled start".into());
        };
        let key = s.child_key();
        if key != format!("m{module}::{name}")
            || args.len() != 4
            || !self
                .program
                .async_start(id)
                .is_some_and(|op| op.target == key && op.result == AsyncOutput::Unit)
        {
            return Err("wrong scheduled worker or operands".into());
        }
        let child = id == s.child_start();
        if id == s.root_start() && state.drain.is_none() {
            state.drain = Some(Pending::Scheduled(id));
        } else if !child
            || !matches!(state.drain,Some(Pending::Scheduled(expected)) if expected==id)
        {
            return Err("invalid scheduled owner".into());
        }
        self.emit_resume_target(b, state, key, args, true, child)
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn scheduled_owner_has_one_child_and_no_parity_fallback() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_scheduled_workers.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let parent = &p.functions[&format!("m{}::parent", p.entry)];
    let s = p.async_scheduled_for(&parent.key).unwrap();
    assert!(s.matches(p));
    let main = &p.functions[&format!("m{}::main", p.entry)];
    let body = executable_body(p, main).unwrap().unwrap();
    let launch = body
        .instructions
        .iter()
        .find_map(|op| match &op.op {
            Statement::Bind { init, .. } if init.id == s.launch() => Some(init),
            _ => None,
        })
        .unwrap();
    let call = compiler.call_plan(launch).unwrap();
    let permit = typed_scope::Launch::checked(p, launch, call).unwrap();
    assert!(permit.is_scheduled() && !permit.tokenized());
    assert!(typed_scope::Launch::checked(p, &call.arguments()[0], call).is_err());
    assert!(compiler
        .task_entry_thunk(s.parent_key(), Some(&permit))
        .is_ok());
    assert!(compiler
        .task_entry_thunk(s.child_key(), Some(&permit))
        .is_err());
    for key in [s.parent_key(), s.child_key()] {
        assert!(compiler.task_thunk(key).is_err());
        assert_eq!(
            compiler
                .module
                .declarations()
                .get_function_decl(compiler.funcs[key].0)
                .linkage,
            Linkage::Local
        );
    }
    assert!(Pending::entry(p, parent, Some(Some(1))).is_err());
    let key = s.child_key();
    let worker = &p.functions[key];
    let plan = p.continuation(key).unwrap();
    assert_eq!(plan.packed_targets(), ROUTE);
    assert_eq!(plan.packed_edges(), 0x602);
    assert_eq!(
        compiler.checked_unit_targets(worker, plan).unwrap(),
        ADMISSION
    );
    assert!(typed_scope::child_marker(true, plan, ADMISSION).is_err());
    for bits in [0, 1, 5, 10, 12, 0x13] {
        let mut bad = plan.clone();
        bad.sites[1].alternate_task.as_mut().unwrap().iterations = bits;
        assert!(compiler.checked_unit_targets(worker, &bad).is_err());
    }
    for scoped in [false, true] {
        let mut state = FnState::new();
        let pending = || {
            if scoped {
                Pending::entry(p, parent, None).unwrap()
            } else {
                Some(Pending::Scheduled(s.root_start()))
            }
        };
        state.drain = pending();
        assert!(consume_start(p, &mut state, key, true, !scoped, ADMISSION).is_err());
        state.drain = pending();
        assert!(consume_start(p, &mut state, key, true, scoped, ADMISSION | (1 << 45)).is_err());
        state.drain = pending();
        assert!(consume_start(p, &mut state, key, true, scoped, ADMISSION).unwrap());
        assert!(consume_start(p, &mut state, key, true, scoped, ADMISSION).is_err());
    }
    assert!(compiler.resume_thunk(key).is_ok());
}
