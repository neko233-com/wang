//! A private, synchronous scope parent is callable only from its certified
//! LaunchScoped or LaunchWith site. The child belongs to that worker, not to
//! the channel carrying its observation handle to main.
use super::*;
use wang_core::ir::{AsyncOutput, ContinuationPlan, ResumeSlot, TYPED_ASYNC_ENABLED};

// Win64 consumes both markers before publishing the respective tickets.
// Real cancellation tokens are aligned pointer values, never -1.
pub(super) const PARENT: i64 = -1;
pub(super) const CHILD: i64 = 1 << 44;
const TOKEN_MODE: i64 = 1 << 12;
// Same tagged descriptor, not a second launcher. This exact map means
// [first Task, nested target, announcement], with no token or owner.
const DRAIN_ROLES: i64 = (1 << 13) | 1 | (3 << 3) | (2 << 6);
const PAIR_ROLES: i64 = (1 << 13) | 1 | (4 << 3) | (2 << 6);
// [ready, selves, children, answer]; no delegation permit for the child.
const ANCESTOR_ROLES: i64 = (1 << 13) | 1 | (3 << 3) | (4 << 6);
const SELECT_ROLES: i64 = (1 << 13) | 1 | (3 << 3);
// No channel, token or retained owner; four borrowed Task arguments.
const SCHEDULED_ROLES: i64 = 1 << 13;
// [delay, shared Arc, effects, report]; the root service is not a capture.
const LOCAL_DEADLINE_ROLES: i64 = (1 << 13) | 1 | (4 << 3) | (3 << 6) | (2 << 9);
pub(super) const SIBLING_ENTRY: i32 = 9 * 8;

pub(super) fn private_graph_member(project: &CheckedProject, key: &str) -> bool {
    typed_local_deadline::is_scoped(project, key)
        || project.async_scheduled_for(key).is_some()
        || project.async_drain_for(key).is_some()
        || project.async_failure_for(key).is_some()
        || project.async_ancestor_for(key).is_some()
        || project.async_select_scope_for(key).is_some()
}

// Private FsScopeContext offsets in runtime.c. Ordinary contexts retain
// their old arity word and do not have or read a descriptor suffix.
const ROLES: i32 = 5 * 8;
const PAIR_TARGET_ROLES: i64 = (1 << 13) | (1 << 3) | (2 << 6);

pub(super) fn bind_pair_target(b: &mut FunctionBuilder, ctx: Value) {
    let roles = b.ins().iconst(types::I64, PAIR_TARGET_ROLES);
    b.ins().store(MemFlagsData::trusted(), roles, ctx, ROLES);
}
const TOKEN: i32 = 6 * 8;
pub(super) const RELEASE_ONLY: i32 = 8 * 8;

pub(super) struct Launch {
    site: u32,
    reference: u32,
    token: Option<u32>,
    roles: i64,
}

fn pack_roles(slots: [usize; 3], owner: Option<usize>, token: bool) -> Result<i64, String> {
    let width = 3 + usize::from(owner.is_some());
    let mut roles = 0;
    let mut seen = 0;
    for (i, index) in slots.into_iter().chain(owner).enumerate() {
        if index >= width || (seen & (1 << index)) != 0 {
            return Err("invalid scoped parent capture mapping".into());
        }
        seen |= 1 << index;
        roles |= ((index + 1) as i64) << (i * 3);
    }
    if token {
        if owner.is_none() {
            return Err("token parent lacks the checked owner".into());
        }
        roles |= TOKEN_MODE;
    }
    Ok(roles)
}

impl Launch {
    pub(super) fn checked(
        project: &CheckedProject,
        source: &Expr,
        plan: Call<'_>,
    ) -> Result<Self, String> {
        if let Some(d) = project.async_local_deadline_site(source.id) {
            let s = d.scope().ok_or("local activation has no scope")?;
            let (CallTarget::Builtin("Task.LaunchScoped"), [reference, _, _, _, _]) =
                (plan.target, plan.arguments())
            else {
                return Err("invalid deadline owner launch".into());
            };
            let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize)
            else {
                return Err("missing deadline owner reference".into());
            };
            if !TYPED_ASYNC_ENABLED
                || s.launch() != source.id
                || s.worker_ref() != reference.id
                || format!("m{module}::{name}") != s.parent_key()
                || !d.matches(project)
            {
                return Err("invalid deadline owner proof".into());
            }
            return Ok(Self {
                site: source.id,
                reference: reference.id,
                token: None,
                roles: LOCAL_DEADLINE_ROLES,
            });
        }
        if let Some(s) = project.async_scheduled_site(source.id) {
            let (CallTarget::Builtin("Task.Launch"), [reference, _, _, _, _]) =
                (plan.target, plan.arguments())
            else {
                return Err("invalid scheduled owner launch".into());
            };
            let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize)
            else {
                return Err("missing scheduled owner reference".into());
            };
            if s.launch() != source.id
                || s.worker_ref() != reference.id
                || format!("m{module}::{name}") != s.parent_key()
                || !s.matches(project)
            {
                return Err("invalid scheduled owner proof".into());
            }
            return Ok(Self {
                site: source.id,
                reference: reference.id,
                token: None,
                roles: SCHEDULED_ROLES,
            });
        }
        if let Some(scope) = project.async_select_scope_site(source.id) {
            let (CallTarget::Builtin("Task.LaunchScoped"), [reference, _, _, _, _]) =
                (plan.target, plan.arguments())
            else {
                return Err("invalid seeded parent launch".into());
            };
            let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize)
            else {
                return Err("missing seeded parent reference".into());
            };
            if scope.launch() != source.id
                || scope.worker_ref() != reference.id
                || format!("m{module}::{name}") != scope.scope_key()
                || !scope.matches(project)
            {
                return Err("invalid seeded parent proof".into());
            }
            return Ok(Self {
                site: source.id,
                reference: reference.id,
                token: None,
                roles: SELECT_ROLES,
            });
        }
        if let Some(edge) = project.async_ancestor_site(source.id) {
            let (CallTarget::Builtin("Task.LaunchScoped"), [reference, _, _, _, _]) =
                (plan.target, plan.arguments())
            else {
                return Err("invalid ancestor launch".into());
            };
            let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize)
            else {
                return Err("missing ancestor callback".into());
            };
            if source.id != edge.launch()
                || reference.id != edge.worker_ref()
                || format!("m{module}::{name}") != edge.scope_key()
                || !edge.matches(project)
            {
                return Err("invalid ancestor callback".into());
            }
            return Ok(Self {
                site: source.id,
                reference: reference.id,
                token: None,
                roles: ANCESTOR_ROLES,
            });
        }
        if let Some(pair) = project.async_failure_site(source.id) {
            let (CallTarget::Builtin("Task.LaunchScoped"), [reference, captures @ ..]) =
                (plan.target, plan.arguments())
            else {
                return Err("invalid failure tree entry".into());
            };
            let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize)
            else {
                return Err("missing checked failure tree reference".into());
            };
            let key = format!("m{module}::{name}");
            let permit =
                if source.id == pair.launch() && key == pair.scope_key() && captures.len() == 4 {
                    Self {
                        site: pair.launch(),
                        reference: pair.worker_ref(),
                        token: None,
                        roles: PAIR_ROLES,
                    }
                } else if source.id == pair.sibling_launch()
                    && key == pair.sibling_key()
                    && captures.len() == 1
                {
                    Self::sibling(pair)
                } else {
                    return Err("wrong failure tree worker or captures".into());
                };
            if permit.reference != reference.id || !pair.matches(project) {
                return Err("stale failure tree entry".into());
            }
            return Ok(permit);
        }
        if let Some(drain) = project.async_drain_site(source.id) {
            let (CallTarget::Builtin("Task.LaunchScoped"), [reference, _, _, _]) =
                (plan.target, plan.arguments())
            else {
                return Err("invalid nested drain launch".into());
            };
            let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize)
            else {
                return Err("missing nested drain callback".into());
            };
            if source.id != drain.launch()
                || reference.id != drain.worker_ref()
                || format!("m{module}::{name}") != drain.scope_key()
                || !drain.matches(project)
            {
                return Err("invalid nested drain callback".into());
            }
            return Ok(Self {
                site: source.id,
                reference: reference.id,
                token: None,
                roles: DRAIN_ROLES,
            });
        }
        let scope = project
            .async_scope_for_launch(source.id)
            .ok_or("missing scoped launch proof")?;
        let site = scope.launch(source.id).ok_or("missing scoped call site")?;
        let (token, reference, captures) = match (plan.target, plan.arguments()) {
            (CallTarget::Builtin("Task.LaunchScoped"), [reference, args @ ..]) => {
                (None, reference, args)
            }
            (CallTarget::Builtin("Task.LaunchWith"), [token, reference, args @ ..]) => {
                (Some(token.id), reference, args)
            }
            _ => return Err("invalid scoped parent entry".into()),
        };
        let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize)
        else {
            return Err("missing scoped parent reference".into());
        };
        if !TYPED_ASYNC_ENABLED
            || captures.len() != 3 + usize::from(scope.owner_slot().is_some())
            || site.token() != token
            || site.worker_ref() != reference.id
            || !scope.matches_launch(source.id, reference.id)
            || scope.parent_key() != format!("m{module}::{name}")
            || !scope.matches(project)
        {
            return Err("invalid scoped parent launch".into());
        }
        Ok(Self {
            site: source.id,
            reference: reference.id,
            token,
            roles: pack_roles(scope.parent_slots(), scope.owner_slot(), token.is_some())?,
        })
    }

    pub(super) fn sibling(pair: &wang_core::ir::AsyncFailure) -> Self {
        // Zero is internal to this compiler permit. The ordinary sibling
        // receives a normal one-argument context, not a descriptor.
        Self {
            site: pair.sibling_launch(),
            reference: pair.sibling_ref(),
            token: None,
            roles: 0,
        }
    }

    pub(super) fn is_sibling(&self) -> bool {
        self.roles == 0
    }

    pub(super) fn is_local_deadline(&self) -> bool {
        self.roles == LOCAL_DEADLINE_ROLES
    }

    pub(super) fn is_scheduled(&self) -> bool {
        self.roles == SCHEDULED_ROLES
    }

    pub(super) fn is_selection(&self) -> bool {
        self.roles == SELECT_ROLES
    }

    pub(super) fn is_pair(&self) -> bool {
        self.roles == PAIR_ROLES
    }

    pub(super) fn tokenized(&self) -> bool {
        self.token.is_some()
    }

    pub(super) fn write_descriptor(
        &self,
        builder: &mut FunctionBuilder,
        ctx: Value,
        token: Option<Value>,
    ) {
        let roles = builder.ins().iconst(types::I64, self.roles);
        builder
            .ins()
            .store(MemFlagsData::trusted(), roles, ctx, ROLES);
        if let Some(token) = token {
            builder
                .ins()
                .store(MemFlagsData::trusted(), token, ctx, TOKEN);
        }
    }
}

pub(super) fn check_entry(
    project: &CheckedProject,
    key: &str,
    permit: Option<&Launch>,
) -> Result<(), String> {
    if let Some(d) = project
        .async_local_deadline_for(key)
        .filter(|d| d.scope().is_some())
    {
        let s = d.scope().ok_or("missing deadline scope")?;
        return permit
            .is_some_and(|p| {
                key == s.parent_key()
                    && p.is_local_deadline()
                    && !p.tokenized()
                    && p.site == s.launch()
                    && p.reference == s.worker_ref()
                    && d.matches(project)
            })
            .then_some(())
            .ok_or_else(|| "unauthorized deadline owner entry".into());
    }
    if let Some(s) = project.async_scheduled_for(key) {
        return permit
            .is_some_and(|p| {
                key == s.parent_key()
                    && p.is_scheduled()
                    && !p.tokenized()
                    && p.site == s.launch()
                    && p.reference == s.worker_ref()
                    && s.matches(project)
            })
            .then_some(())
            .ok_or_else(|| "unauthorized scheduled Task entry".into());
    }
    if let Some(scope) = project.async_select_scope_for(key) {
        return permit
            .is_some_and(|p| {
                key == scope.scope_key()
                    && p.is_selection()
                    && !p.tokenized()
                    && p.site == scope.launch()
                    && p.reference == scope.worker_ref()
                    && scope.matches(project)
            })
            .then_some(())
            .ok_or_else(|| "unauthorized seeded callback entry".into());
    }
    if let Some(edge) = project.async_ancestor_for(key) {
        let valid = permit.is_some_and(|p| {
            key == edge.scope_key()
                && p.roles == ANCESTOR_ROLES
                && !p.tokenized()
                && p.site == edge.launch()
                && p.reference == edge.worker_ref()
                && edge.matches(project)
        });
        return valid
            .then_some(())
            .ok_or_else(|| "missing checked ancestor callback entry".into());
    }
    if let Some(pair) = project.async_failure_for(key) {
        let valid = permit.is_some_and(|p| {
            !p.tokenized()
                && pair.matches(project)
                && ((p.is_pair()
                    && key == pair.scope_key()
                    && p.site == pair.launch()
                    && p.reference == pair.worker_ref())
                    || (p.is_sibling()
                        && key == pair.sibling_key()
                        && p.site == pair.sibling_launch()
                        && p.reference == pair.sibling_ref()))
        });
        return valid
            .then_some(())
            .ok_or_else(|| "missing authenticated failure tree entry".into());
    }
    if let Some(drain) = project.async_drain_for(key) {
        if permit.is_some_and(|permit| {
            key == drain.scope_key()
                && permit.roles == DRAIN_ROLES
                && permit.site == drain.launch()
                && permit.reference == drain.worker_ref()
                && !permit.tokenized()
                && drain.matches(project)
        }) {
            return Ok(());
        }
        return Err("drain callback requires its certified scoped launch".into());
    }
    match (project.async_scope_parent(key), permit) {
        (None, None) => Ok(()),
        (Some(scope), Some(permit))
            if scope.matches_launch(permit.site, permit.reference)
                && scope.parent_key() == key
                && scope
                    .launch(permit.site)
                    .is_some_and(|site| site.token() == permit.token)
                && pack_roles(scope.parent_slots(), scope.owner_slot(), permit.tokenized())?
                    == permit.roles =>
        {
            Ok(())
        }
        _ => Err("scope parent requires its certified launch site".into()),
    }
}

pub(super) fn child_marker(
    typed: bool,
    plan: &ContinuationPlan,
    targets: i64,
) -> Result<i64, String> {
    use ResumeSlot::{Channel, RetainedArc, Task};
    if typed
        && plan.unit_await.is_some()
        && plan.sites.len() == 4
        && plan.slots == [Task, Task, Task, Channel]
        && plan.spills.len() == 1
        && plan.spills[0].ty == Type::Bool
        && plan.packed_edges() == 0x80806
        && targets == ((1 << 40) | (2 << 41) | 0x70024)
    {
        return Ok(targets | CHILD);
    }
    let expected = match plan.slots.as_slice() {
        [ResumeSlot::Scalar, RetainedArc, Channel]
            if plan.deadline_start.is_some()
                && plan.packed_targets() == wang_core::ir::RESUME_PRODUCED_DEADLINE =>
        {
            wang_core::ir::RESUME_PRODUCED_DEADLINE
        }
        [Task, Channel] => 0x10000,
        [Task, RetainedArc, Channel] => 0x10000 | (1 << 41),
        [Task, Task, Channel] => 0x30000 | (1 << 41),
        [Task, Task] => 0x30000,
        [Task] => 0x10000 | (3 << 41),
        _ => return Err("invalid scoped child captures".into()),
    };
    if !typed
        || plan.unit_await.is_none()
        || plan.sites.len() != 1
        || !plan.spills.is_empty()
        || targets != ((1 << 40) | expected)
        || plan.packed_edges() != 0
    {
        return Err("invalid scoped Unit registration".into());
    }
    Ok(targets | CHILD)
}

impl AotCompiler<'_> {
    pub(super) fn bind_scope_child_entry(
        &mut self,
        b: &mut FunctionBuilder,
        key: &str,
        ctx: Value,
    ) -> Result<(), String> {
        let thunk = self.resume_thunk(key)?;
        let thunk = self.module.declare_func_in_func(thunk, b.func);
        let entry = b
            .ins()
            .func_addr(self.module.target_config().pointer_type(), thunk);
        // Same private generated-code identity slot as seeded selection;
        // neither the scheduled nor local deadline parent uses a seed.
        b.ins().store(MemFlagsData::trusted(), entry, ctx, 11 * 8);
        Ok(())
    }

    pub(super) fn require_handoff_value(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &FnState,
        value: Value,
        reason: &str,
    ) -> Result<(), String> {
        self.require_handoff_or_release(builder, state, value, reason, None)
    }

    pub(super) fn require_handoff_or_release(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &FnState,
        value: Value,
        reason: &str,
        owner: Option<Value>,
    ) -> Result<(), String> {
        let missing = builder.ins().icmp_imm_s(IntCC::Equal, value, 0);
        let reject = builder.create_block();
        let done = builder.create_block();
        builder.ins().brif(missing, reject, &[], done, &[]);
        builder.switch_to_block(reject);
        if let Some(retained) = owner {
            self.own(builder, 222, retained, None);
        }
        self.fail_after_handoff(builder, state, reason)?;
        self.emit_test_failure_check(builder, state)?;
        builder
            .ins()
            .trap(cranelift_codegen::ir::TrapCode::user(1).expect("valid trap code"));
        builder.switch_to_block(done);
        Ok(())
    }

    pub(super) fn emit_scope_body(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        worker: &FnDef,
        body: &Body,
    ) -> Result<(), String> {
        let (receiver, start, inline, child_key) = if let Some(scope) =
            self.program.async_scope_parent(&worker.key)
        {
            let (send, receiver, start, operand) = scope
                .handoff(body)
                .ok_or("missing certified scoped handoff")?;
            let inline = operand.id == start.id;
            if !scope.matches(self.program)
                || !scope.matches_delivery(send.id, receiver.id, start.id, operand.id)
                || inline != scope.owner_slot().is_none()
                || !self
                    .program
                    .async_scope_for_start(start.id)
                    .is_some_and(|proof| {
                        proof.parent_key() == worker.key && proof.child_key() == scope.child_key()
                    })
            {
                return Err("invalid checked scope handoff".into());
            }
            (receiver, start, inline, scope.child_key())
        } else {
            let (receiver, start, child) =
                typed_local_deadline::handoff(self.program, state, worker, body)?;
            (receiver, start, false, child)
        };
        let call = self.call_plan(start)?;
        let CallTarget::Function {
            module,
            name,
            is_extern: false,
        } = call.target
        else {
            return Err("scoped child must be a direct function".into());
        };
        let key = format!("m{module}::{name}");
        if child_key != key
            || !self
                .program
                .async_start(start.id)
                .is_some_and(|op| op.target == key && op.result == AsyncOutput::Unit)
        {
            return Err("invalid checked scope or child operand".into());
        }

        // Inline Send evaluates its receiver first. A bound child starts
        // before the next statement and the local observation is moved once.
        self.emit_cancel_check(builder, state)?;
        let first = if inline {
            Some(self.expr(builder, state, receiver)?)
        } else {
            None
        };
        let child = self.emit_resume_target(builder, state, &key, call.arguments(), true, true)?;
        let channel = match first {
            Some(value) => value,
            None => {
                self.emit_cancel_check(builder, state)?;
                self.expr(builder, state, receiver)?
            }
        };
        self.call_runtime(builder, self.runtime.channel_send, &[channel, child])
            .ok_or("missing checked Send result")?;
        // The parent trampoline revokes unpublished children, including a
        // failed Send. A received Failed handle is nevertheless a valid send.
        Ok(())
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
fn unit_scope_requires_checked_ids_even_with_a_cached_thunk() {
    assert!(TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_scope_race.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let project = compiler.program;
    let main = &project.functions[&format!("m{}::main", project.entry)];
    let outer = executable_body(project, main).unwrap().unwrap();
    let Statement::Range { body, .. } = &outer.instructions[0].op else {
        panic!("expected scoped race loop");
    };
    let invocation = body
        .instructions
        .iter()
        .find_map(|ins| match &ins.op {
            Statement::Bind { init, .. } if project.async_scope_for_launch(init.id).is_some() => {
                Some(init)
            }
            _ => None,
        })
        .unwrap();
    let plan = compiler.call_plan(invocation).unwrap();
    let scope = project.async_scope_for_launch(invocation.id).unwrap();
    let key = scope.parent_key();
    let entry = compiler.funcs[key].0;
    assert_eq!(
        compiler
            .module
            .declarations()
            .get_function_decl(entry)
            .linkage,
        Linkage::Local
    );
    let reference = &plan.arguments()[0];
    assert!(compiler.fn_key_of(reference).is_none());
    assert!(Launch::checked(project, reference, plan).is_err());
    let mut permit = Launch::checked(project, invocation, plan).unwrap();
    assert_eq!(permit.roles, 0xd1);
    assert!(pack_roles([1, 0, 1], None, false).is_err());
    assert!(pack_roles([0, 2, 3], None, false).is_err());
    assert!(pack_roles([0, 1, 2], None, true).is_err());
    assert!(compiler.task_entry_thunk(key, Some(&permit)).is_ok());
    assert!(compiler.task_thunk(key).is_err());
    permit.reference = permit.site;
    assert!(compiler.task_entry_thunk(key, Some(&permit)).is_err());
    let child = &project.functions[scope.child_key()];
    let plan = project.continuation(&child.key).unwrap();
    let targets = compiler.checked_unit_targets(child, plan).unwrap();
    assert_eq!(child_marker(true, plan, targets).unwrap(), CHILD | targets);
    assert!(child_marker(false, plan, targets).is_err());
    assert!(child_marker(true, plan, targets | (1 << 41)).is_err());
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn unit_scope_bound_parent_checks_both_arms_and_real_token_operand() {
    use wang_core::ast::Stmt;
    assert!(TYPED_ASYNC_ENABLED);
    let build = crate::tests::in_memory_build(include_str!(
        "../../wang-core/tests/support/typed_unit_exercise_scope.wang.txt"
    ));
    let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
    let p = compiler.program;
    let driver = &p.functions[&format!("m{}::exercise_scope", p.entry)];
    assert!(p.is_async_driver(&driver.key));
    let parent = &p.functions[&format!("m{}::parent", p.entry)];
    let scope = p.async_scope_parent(&parent.key).unwrap();
    let body = executable_body(p, parent).unwrap().unwrap();
    let (send, recv, start, operand) = scope.handoff(body).unwrap();
    assert!(scope.matches_delivery(send.id, recv.id, start.id, operand.id));
    assert!(!scope.matches_delivery(send.id, recv.id, start.id, start.id));
    let mut observed = Vec::new();
    for stmt in &driver.body.as_ref().unwrap().stmts {
        let Stmt::If {
            then_block,
            else_block: Some(other),
            ..
        } = stmt
        else {
            continue;
        };
        for arm in [then_block, other] {
            let [Stmt::Assign { value, .. }] = arm.stmts.as_slice() else {
                continue;
            };
            let call = compiler.call_plan(value).unwrap();
            let mut permit = Launch::checked(p, value, call).unwrap();
            observed.push(permit.roles);
            assert!(compiler
                .task_entry_thunk(&parent.key, Some(&permit))
                .is_ok());
            permit.token = if permit.tokenized() {
                None
            } else {
                Some(permit.reference)
            };
            assert!(compiler
                .task_entry_thunk(&parent.key, Some(&permit))
                .is_err());
        }
    }
    assert_eq!(observed, [0x4e1 | TOKEN_MODE, 0x4e1]);
    let child = &p.functions[scope.child_key()];
    let plan = p.continuation(&child.key).unwrap();
    let targets = compiler.checked_unit_targets(child, plan).unwrap();
    assert_eq!(child_marker(true, plan, targets).unwrap(), CHILD | targets);
    assert!(child_marker(true, plan, targets ^ (1 << 41)).is_err());
}
