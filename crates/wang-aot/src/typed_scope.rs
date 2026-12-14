//! A private, synchronous scope parent is callable only from its certified
//! LaunchScoped expression. The one child is owned by that worker, not by
//! the channel carrying its observation handle to main.
use super::*;
use wang_core::ir::{AsyncOutput, ContinuationPlan, ResumeSlot, TYPED_ASYNC_ENABLED};

// Win64 consumes both markers before publishing the respective tickets.
// Real cancellation tokens are aligned pointer values, never -1.
pub(super) const PARENT: i64 = -1;
const CHILD: i64 = 1 << 44;

pub(super) struct Launch {
    site: u32,
    reference: u32,
    roles: i64,
}

fn pack_roles(mut slots: [usize; 3]) -> Result<i64, String> {
    let [target, handoff, effects] = slots;
    slots.sort_unstable();
    if slots != [0, 1, 2] {
        return Err("invalid scoped parent capture mapping".into());
    }
    // Context[0] initially holds the arity. Encode one-based positions.
    Ok(((target + 1) | ((handoff + 1) << 2) | ((effects + 1) << 4)) as i64)
}

impl Launch {
    pub(super) fn checked(
        project: &CheckedProject,
        source: &Expr,
        plan: Call<'_>,
    ) -> Result<Self, String> {
        let scope = project
            .async_scope_for_launch(source.id)
            .ok_or("missing scoped launch proof")?;
        let [reference, _, _, _] = plan.arguments() else {
            return Err("invalid scoped parent arguments".into());
        };
        let Some(Res::FnRef { module, name }) = project.resolutions.get(reference.id as usize)
        else {
            return Err("missing scoped parent reference".into());
        };
        if !TYPED_ASYNC_ENABLED
            || !matches!(plan.target, CallTarget::Builtin("Task.LaunchScoped"))
            || !scope.matches_launch(source.id, reference.id)
            || scope.parent_key() != format!("m{module}::{name}")
            || !scope.matches(project)
        {
            return Err("invalid scoped parent launch".into());
        }
        Ok(Self {
            site: source.id,
            reference: reference.id,
            roles: pack_roles(scope.parent_slots())?,
        })
    }

    pub(super) fn roles(&self) -> i64 {
        self.roles
    }
}

pub(super) fn check_entry(
    project: &CheckedProject,
    key: &str,
    permit: Option<&Launch>,
) -> Result<(), String> {
    match (project.async_scope_parent(key), permit) {
        (None, None) => Ok(()),
        (Some(scope), Some(permit))
            if scope.matches_launch(permit.site, permit.reference)
                && scope.parent_key() == key
                && pack_roles(scope.parent_slots())? == permit.roles =>
        {
            Ok(())
        }
        _ => Err("scope parent requires its checked LaunchScoped entry".into()),
    }
}

pub(super) fn child_marker(
    typed: bool,
    plan: &ContinuationPlan,
    targets: i64,
) -> Result<i64, String> {
    if !typed
        || plan.unit_await.is_none()
        || plan.sites.len() != 1
        || !plan.spills.is_empty()
        || plan.slots != [ResumeSlot::Task, ResumeSlot::Channel]
        || targets != (1 << 40) | 0x10000
        || plan.packed_edges() != 0
    {
        return Err("invalid scoped Unit registration".into());
    }
    Ok(targets | CHILD)
}

impl AotCompiler<'_> {
    pub(super) fn require_handoff_value(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &FnState,
        value: Value,
        reason: &str,
    ) -> Result<(), String> {
        let missing = builder.ins().icmp_imm_s(IntCC::Equal, value, 0);
        let reject = builder.create_block();
        let done = builder.create_block();
        builder.ins().brif(missing, reject, &[], done, &[]);
        builder.switch_to_block(reject);
        self.emit_fail(builder, reason)?;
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
        let scope = self
            .program
            .async_scope_parent(&worker.key)
            .ok_or("missing scoped parent")?;
        let [instruction] = body.instructions.as_ref() else {
            return Err("only the single checked handoff is permitted".into());
        };
        let Statement::Evaluate(send) = &instruction.op else {
            return Err("missing checked Send".into());
        };
        let method = self.call_plan(send)?;
        let CallTarget::BuiltinMethod {
            name: "Send",
            receiver,
        } = method.target
        else {
            return Err("scoped handoff must use Send".into());
        };
        let [start] = method.arguments() else {
            return Err("expected one direct child".into());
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
        if !scope.matches(self.program)
            || !scope.matches_send(send.id, receiver.id, start.id)
            || scope.child_key() != key
            || !self
                .program
                .async_scope_for_start(start.id)
                .is_some_and(|proof| proof.parent_key() == worker.key && proof.child_key() == key)
            || !self
                .program
                .async_start(start.id)
                .is_some_and(|op| op.target == key && op.result == AsyncOutput::Unit)
        {
            return Err("invalid checked scope or child operand".into());
        }

        // Evaluate the receiver, then the child once. Do not re-evaluate
        // the original Send expression or let the child escape to main.
        self.emit_cancel_check(builder, state)?;
        let channel = self.expr(builder, state, receiver)?;
        let child = self.emit_resume_target(builder, state, &key, call.arguments(), true, true)?;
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
    assert_eq!(permit.roles(), 0x39);
    assert!(pack_roles([1, 0, 1]).is_err());
    assert!(pack_roles([0, 2, 3]).is_err());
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
