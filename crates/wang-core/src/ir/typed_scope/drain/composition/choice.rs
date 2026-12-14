//! Reuse the two-site admission proof for the retained Arc and both real
//! launches. The combined root additionally needs to know that all three
//! modes actually leave the independent gate unblocked before returning.
use super::super::handoff::{receive_task, send_task, task_assertion, transport};
use super::*;
use crate::ast::BinOp;
use crate::ir::{Inputs, Place, Update};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Choice {
    pub(super) parent: String,
    pub(super) child: Start,
    pub(super) send: Signal,
    pub(super) entry: admissions::Entry,
    effects: Vec<ExprId>,
}

fn literal(p: &CheckedProject, e: &Expr, expected: i64) -> bool {
    matches!(e.kind, ExprKind::Int(n) if n == expected)
        && matches!(p.resolutions.get(e.id as usize), Some(Res::None))
}

fn choose<'a>(
    p: &CheckedProject,
    op: &'a Instruction,
    param: &str,
    n: i64,
) -> Option<(&'a [Instruction], &'a [Instruction])> {
    let Statement::Branch {
        condition,
        if_true,
        if_false: Some(other),
    } = &op.op
    else {
        return None;
    };
    let Res::Compute { op } = p.resolutions.get(condition.id as usize)? else {
        return None;
    };
    let Inputs::Binary(BinOp::Eq, left, right) = op.bind(condition).ok()? else {
        return None;
    };
    (matches!(condition.kind, ExprKind::Binary { op: BinOp::Eq, .. })
        && p.types.get(condition.id as usize) == Some(&Type::Bool)
        && local_name(p, left, &Type::Int(IntTy::I64))? == param
        && literal(p, right, n))
    .then_some((if_true.instructions.as_ref(), other.instructions.as_ref()))
}

fn assignment<'a>(ops: &'a [Instruction], local: &str) -> Option<&'a Expr> {
    let [instruction] = ops else { return None };
    let Statement::Assign(store) = &instruction.op else {
        return None;
    };
    (matches!(store.destination(), Place::Local(name) if name == local)
        && store.update == Update::Set
        && store.ty == Type::Task)
        .then_some(&store.rhs)
}

fn equal<'a>(p: &CheckedProject, op: &'a Instruction) -> Option<(&'a Expr, &'a Expr)> {
    let e = evaluate(op)?;
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    let [actual, expected] = args.as_slice() else {
        return None;
    };
    (matches!(&callee.kind, ExprKind::Ident(n) if n == "AssertEq")
        && matches!(checked_call(p, e)?.target, CallTarget::Builtin("AssertEq")))
    .then_some((actual, expected))
}

fn plain(p: &CheckedProject, e: &Expr, name: &str, local: &str, ty: &Type) -> Option<ExprId> {
    let (receiver, []) = method(p, e, name)? else {
        return None;
    };
    (local_name(p, receiver, ty)? == local).then_some(e.id)
}

fn arc_type() -> Type {
    Type::Arc(Box::new(Type::Int(IntTy::I64)))
}

impl Choice {
    pub(super) fn sites(&self) -> impl Iterator<Item = ExprId> + '_ {
        self.effects
            .iter()
            .copied()
            .chain([
                self.child.id,
                self.send.id,
                self.send.channel,
                self.entry.receive,
            ])
            .chain(
                self.entry
                    .launches
                    .iter()
                    .flat_map(|site| [site.id, site.worker_ref()]),
            )
    }

    pub(super) fn prove(p: &CheckedProject, key: &str) -> Option<Self> {
        let f = p.functions.get(key)?;
        let [(mode, Type::Int(IntTy::I64))] = f.params.as_slice() else {
            return None;
        };
        let source = f.body.as_ref()?;
        if f.module != p.entry
            || f.key != key
            || f.key != format!("m{}::{}", p.entry, f.name)
            || f.is_pub
            || f.is_async
            || f.is_extern
            || f.ret != Type::Void
            || !f.annotations.is_empty()
            || !f.type_params.is_empty()
            || f.generic_instance.is_some()
            || !f.take_params.is_empty()
            || !f.mutable_params.is_empty()
            || !source.stmts.iter().enumerate().all(|(i, s)| match s {
                Stmt::Let { mutable, .. } => *mutable == (i == 9),
                Stmt::Expr(_) | Stmt::If { .. } => i != 9,
                _ => false,
            })
        {
            return None;
        }
        let cached = executable_body(p, f).ok()??;
        let result = Self::driver(p, key, mode, &cached.instructions)?;
        let fresh = Body::lower(p, source).ok()?;
        (Self::driver(p, key, mode, &fresh.instructions)? == result).then_some(result)
    }

    fn driver(p: &CheckedProject, key: &str, mode: &str, ops: &[Instruction]) -> Option<Self> {
        let [a, b, c, d, arc, count, launch, ready_check, mint, base, dispatch, received, running, arms, done, restored] =
            ops
        else {
            return None;
        };
        let (ready, r) = create_channel(p, a, &signal_type(), 1)?;
        let (gate, g) = create_channel(p, b, &signal_type(), 1)?;
        let (children, k) = create_channel(p, c, &transport(), 1)?;
        let (out, o) = create_channel(p, d, &signal_type(), 1)?;
        let (owner, new) = binding(arc)?;
        let [payload] = builtin(p, new, "Arc.New")? else {
            return None;
        };
        let owner_ty = p.types.get(new.id as usize)?;
        let (baseline, initial) = binding(count)?;
        plain(p, initial, "StrongCount", owner, owner_ty)?;
        let (external, target) = binding(launch)?;
        let [reference, signal, wait] = builtin(p, target, "Task.Launch")? else {
            return None;
        };
        let gated = callback(p, reference)?;
        let ready_wait = receive(p, assertion(p, ready_check, "AssertEq")?, ready)?;
        let (token, created) = binding(mint)?;
        let (scope, before) = binding(base)?;
        let (with, linked) = choose(p, dispatch, mode, 2)?;
        let with = assignment(with, scope)?;
        let linked = assignment(linked, scope)?;
        let [cancel, worker, task, held, output, channel] = builtin(p, with, "Task.LaunchWith")?
        else {
            return None;
        };
        let [other, args @ ..] = builtin(p, linked, "Task.LaunchScoped")? else {
            return None;
        };
        let parent = callback(p, worker)?;
        let entry = admissions::Entry::prove(p, parent, [0, 3, 2], Some(1))?;
        let [first, second] = entry.launches.as_slice() else {
            return None;
        };
        let (child, handle) = receive_task(p, received, children)?;
        if !distinct([
            mode, ready, gate, children, out, owner, baseline, external, token, scope, child,
        ]) || !literal(p, payload, 77)
            || local_name(p, signal, &signal_type())? != ready
            || local_name(p, wait, &signal_type())? != gate
            || !builtin(p, created, "Cancel.Token")?.is_empty()
            || local_name(p, before, &Type::Task)? != external
            || local_name(p, cancel, &Type::Cancellation)? != token
            || local_name(p, task, &Type::Task)? != external
            || local_name(p, held, owner_ty)? != owner
            || local_name(p, output, &signal_type())? != out
            || local_name(p, channel, &transport())? != children
            || callback(p, other)?.key != parent.key
            || first.id != with.id
            || second.id != linked.id
            || first.worker_ref() != worker.id
            || second.worker_ref() != other.id
            || first.token() != Some(cancel.id)
            || second.token().is_some()
            || first.arguments != [task.id, held.id, output.id, channel.id]
            || !args
                .iter()
                .map(|e| e.id)
                .eq(second.arguments.iter().copied())
            || !args
                .iter()
                .zip([external, owner, out, children])
                .all(|(e, n)| matches!(&e.kind,ExprKind::Ident(s) if s == n))
            || entry.driver.as_deref() != Some(key)
            || entry.receive != handle.id
            || entry.create != k
        {
            return None;
        }
        checked_body(p, gated, false, &[signal_type(), signal_type()], |ops| {
            let [publish, wait] = ops else { return None };
            Some((
                send_one(p, evaluate(publish)?, "Send", &gated.params[0].0)?,
                receive(p, evaluate(wait)?, &gated.params[1].0)?,
            ))
        })?;
        let (start, send) = checked_body(
            p,
            parent,
            false,
            &[Type::Task, arc_type(), signal_type(), transport()],
            |ops| {
                let [bind, publish] = ops else { return None };
                let (name, callee) = binding(bind)?;
                let start = Start::prove(p, callee, &parent.params[..3])?;
                let (send, arg) = send_task(p, publish, &parent.params[3].0)?;
                (local_name(p, arg, &Type::Task)? == name
                    && !parent.params.iter().any(|(param, _)| param == name)
                    && exclusive_entries(p, &[(&start.key, start.id)]))
                .then_some((start, send))
            },
        )?;
        let mut effects = vec![
            r,
            g,
            k,
            o,
            new.id,
            initial.id,
            target.id,
            reference.id,
            ready_wait.id,
            created.id,
            before.id,
            task_assertion(p, running, scope, "IsDone", false)?.id,
        ];
        let (success, cancelled) = choose(p, arms, mode, 0)?;
        let [release, join, complete, value, printed] = success else {
            return None;
        };
        let (read, expected) = equal(p, value)?;
        if !literal(p, expected, 77) || !literal_print(p, printed) {
            return None;
        }
        effects.extend([
            send_one(p, evaluate(release)?, "Send", gate)?.id,
            task_assertion(p, join, scope, "Join", true)?.id,
            task_assertion(p, complete, child, "IsCompleted", true)?.id,
            receive(p, read, out)?.id,
            evaluate(printed)?.id,
        ]);
        let [cancel, checks @ .., length, report, release] = cancelled else {
            return None;
        };
        let ([direct], [linked]) = choose(p, cancel, mode, 2)? else {
            return None;
        };
        effects.push(plain(
            p,
            evaluate(direct)?,
            "Cancel",
            token,
            &Type::Cancellation,
        )?);
        effects.push(task_assertion(p, linked, scope, "Cancel", true)?.id);
        let expected = [
            (scope, "Join", false),
            (child, "Join", false),
            (scope, "IsCancelled", true),
            (child, "IsCancelled", true),
            (child, "IsFailed", false),
            (external, "IsDone", false),
            (external, "IsCancelled", false),
        ];
        if checks.len() != expected.len() {
            return None;
        }
        for (check, (local, name, positive)) in checks.iter().zip(expected) {
            effects.push(task_assertion(p, check, local, name, positive)?.id);
        }
        let (len, zero) = equal(p, length)?;
        let ([token_trace], [parent_trace]) = choose(p, report, mode, 2)? else {
            return None;
        };
        let (now, original) = equal(p, restored)?;
        if !literal(p, zero, 0)
            || !literal_print(p, token_trace)
            || !literal_print(p, parent_trace)
            || local_name(p, original, p.types.get(initial.id as usize)?)? != baseline
        {
            return None;
        }
        effects.extend([
            plain(p, len, "Len", out, &signal_type())?,
            evaluate(token_trace)?.id,
            evaluate(parent_trace)?.id,
            send_one(p, evaluate(release)?, "Send", gate)?.id,
            task_assertion(p, done, external, "Join", true)?.id,
            plain(p, now, "StrongCount", owner, owner_ty)?,
        ]);
        Some(Self {
            parent: parent.key.clone(),
            child: start,
            send,
            entry,
            effects,
        })
    }

    pub(super) fn owner_delivery(&self, p: &CheckedProject) -> Option<(Delivery, [ExprId; 4])> {
        let f = p.functions.get(&self.child.key)?;
        let plan = p.continuation(&f.key)?;
        if !UnitAwait::scoped_owner(f)
            || plan.slots
                != [
                    ResumeSlot::Task,
                    ResumeSlot::RetainedArc,
                    ResumeSlot::Channel,
                ]
        {
            return None;
        }
        checked_body(
            p,
            f,
            true,
            &[Type::Task, arc_type(), signal_type()],
            |ops| {
                let [wait, projected, branch] = ops else {
                    return None;
                };
                let Statement::Branch {
                    condition,
                    if_true,
                    if_false: None,
                } = &branch.op
                else {
                    return None;
                };
                let delivery = ready_projection(p, f, wait, projected, condition)?;
                let [publish] = if_true.instructions.as_ref() else {
                    return None;
                };
                let send = evaluate(publish)?;
                let (receiver, [value]) = method(p, send, "TrySend")? else {
                    return None;
                };
                let (owner, []) = method(p, value, "Get")? else {
                    return None;
                };
                (local_name(p, receiver, &signal_type())? == f.params[2].0.as_str()
                    && local_name(p, owner, &arc_type())? == f.params[1].0.as_str())
                .then_some((delivery, [send.id, receiver.id, value.id, owner.id]))
            },
        )
    }
}
