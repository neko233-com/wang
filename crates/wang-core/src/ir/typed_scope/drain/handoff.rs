//! Root-only observer channels. Their checked sends convey a handle, not
//! permission to run or cancel the producer's job.
use super::*;
use crate::ast::UnOp;
use crate::ir::Inputs;

// File barriers are read-only milestones in the checked root. Sharing
// the predicate does not grant either worker graph the other's starts.
pub(super) fn release_barrier<'a>(p: &CheckedProject, op: &'a Instruction) -> Option<&'a str> {
    let Statement::While {
        condition, body, ..
    } = &op.op
    else {
        return None;
    };
    let Res::Compute { op } = p.resolutions.get(condition.id as usize)? else {
        return None;
    };
    let Inputs::Unary(UnOp::Not, exists) = op.bind(condition).ok()? else {
        return None;
    };
    let [path] = builtin(p, exists, "Fs.Exists")? else {
        return None;
    };
    let [pause] = &body.instructions[..] else {
        return None;
    };
    let pause = evaluate(pause)?;
    let [delay] = builtin(p, pause, "Time.SleepMs")? else {
        return None;
    };
    if !matches!(condition.kind, ExprKind::Unary { op: UnOp::Not, .. })
        || p.types.get(condition.id as usize) != Some(&Type::Bool)
        || p.types.get(exists.id as usize) != Some(&Type::Bool)
        || p.types.get(path.id as usize) != Some(&Type::Str)
        || p.types.get(pause.id as usize) != Some(&Type::Void)
        || !matches!(delay.kind, ExprKind::Int(2))
        || !matches!(p.resolutions.get(delay.id as usize), Some(Res::None))
        || p.types.get(delay.id as usize) != Some(&Type::Int(IntTy::I32))
    {
        return None;
    }
    let ExprKind::Str(parts) = &path.kind else {
        return None;
    };
    let [StrSeg::Text(s)] = &parts[..] else {
        return None;
    };
    (!s.is_empty()).then_some(s)
}

pub(super) enum Driver {
    Failure,
    Ancestor,
}

pub(super) fn driver_entry(p: &CheckedProject, role: Driver) -> Option<(String, ExprId)> {
    let entry = p.functions.get(&p.main_key()?)?;
    checked_body(p, entry, false, &[], |ops| {
        if let [only] = ops {
            return direct(p, only, None);
        }
        let prefix = composition::Prefix::read(p, ops)?;
        Some(match role {
            Driver::Failure => prefix.failure,
            Driver::Ancestor => prefix.ancestor,
        })
    })
}

pub(super) fn direct(
    p: &CheckedProject,
    op: &Instruction,
    mode: Option<i64>,
) -> Option<(String, ExprId)> {
    let e = evaluate(op)?;
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    let Res::Fn {
        module,
        name,
        is_extern: false,
        dll: None,
        take_params,
        mutable_params,
    } = p.resolutions.get(e.id as usize)?
    else {
        return None;
    };
    if *module != p.entry
        || name == "main"
        || !match (args.as_slice(), mode) {
            ([], None) => true,
            ([value], Some(n)) => {
                matches!(value.kind, ExprKind::Int(v) if v == n)
                    && matches!(p.resolutions.get(value.id as usize), Some(Res::None))
            }
            _ => false,
        }
        || !mutable_params.is_empty()
        || !take_params.is_empty()
        || p.types.get(e.id as usize) != Some(&Type::Void)
        || !matches!(&callee.kind,ExprKind::Ident(n) if n==name)
    {
        return None;
    }
    Some((format!("m{module}::{name}"), e.id))
}

pub(super) fn stable_task<'a>(
    p: &CheckedProject,
    done: &'a Instruction,
    join: &Instruction,
) -> Option<(&'a str, [ExprId; 2])> {
    let (started, empty) = binding(done)?;
    let [empty_ref] = builtin(p, empty, "Task.Launch")? else {
        return None;
    };
    let (joined, []) = method(p, assertion(p, join, "Assert")?, "Join")? else {
        return None;
    };
    if local_name(p, joined, &Type::Task)? != started
        || p.types.get(empty.id as usize) != Some(&Type::Task)
    {
        return None;
    }
    checked_body(p, callback(p, empty_ref)?, false, &[], |body| {
        body.is_empty().then_some(())
    })?;
    Some((started, [empty.id, joined.id]))
}

pub(super) fn transport() -> Type {
    Type::Channel(Box::new(Type::Task))
}

pub(super) fn send_task<'a>(
    p: &'a CheckedProject,
    op: &'a Instruction,
    channel: &str,
) -> Option<(Signal, &'a Expr)> {
    let send = evaluate(op)?;
    let (receiver, [arg]) = method(p, send, "Send")? else {
        return None;
    };
    (local_name(p, receiver, &transport())? == channel
        && p.types.get(arg.id as usize) == Some(&Type::Task)
        && p.types.get(send.id as usize) == Some(&Type::Void))
    .then_some((
        Signal {
            id: send.id,
            channel: receiver.id,
        },
        arg,
    ))
}

pub(super) fn receive_task<'a>(
    p: &CheckedProject,
    op: &'a Instruction,
    channel: &str,
) -> Option<(&'a str, Signal)> {
    let (name, e) = binding(op)?;
    let (receiver, []) = method(p, e, "Receive")? else {
        return None;
    };
    (local_name(p, receiver, &transport())? == channel
        && p.types.get(e.id as usize) == Some(&Type::Task))
    .then_some((
        name,
        Signal {
            id: e.id,
            channel: receiver.id,
        },
    ))
}

pub(super) fn task_assertion(
    p: &CheckedProject,
    op: &Instruction,
    owner: &str,
    expected: &str,
    positive: bool,
) -> Option<Signal> {
    let test = assertion(p, op, "Assert")?;
    let e = if positive {
        test
    } else {
        let Res::Compute { op } = p.resolutions.get(test.id as usize)? else {
            return None;
        };
        let Inputs::Unary(UnOp::Not, inner) = op.bind(test).ok()? else {
            return None;
        };
        if !matches!(test.kind, ExprKind::Unary { op: UnOp::Not, .. }) {
            return None;
        }
        inner
    };
    let (receiver, []) = method(p, e, expected)? else {
        return None;
    };
    (local_name(p, receiver, &Type::Task)? == owner
        && p.types.get(e.id as usize) == Some(&Type::Bool))
    .then_some(Signal {
        id: e.id,
        channel: receiver.id,
    })
}
