//! The private signal queue is empty before each activation. Each unit
//! step has one writer per arm, and every read follows that activation's
//! terminal Join. Even a failed Join is not evidence that a value exists:
//! admission failure never enters the worker and must not synthesize -1.
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Root {
    pub(super) channel: ExprId,
    pub(super) starts: [ExprId; 3],
    pub(super) joins: [ExprId; 3],
    pub(super) receives: [ExprId; 3],
    pub(super) trace: Trace,
}

pub(super) fn pair<'a>(
    p: &CheckedProject,
    e: &'a Expr,
    want: BinOp,
) -> Option<(&'a Expr, &'a Expr)> {
    if !matches!(e.kind,ExprKind::Binary{op,..} if op==want)
        || p.types.get(e.id as usize) != Some(&Type::Bool)
    {
        return None;
    }
    let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
        return None;
    };
    match (want, op.bind(e).ok()?) {
        (BinOp::And, Inputs::StopOn(false, l, r))
        | (BinOp::Eq, Inputs::Binary(BinOp::Eq, l, r)) => Some((l, r)),
        _ => None,
    }
}

pub(super) fn equal<'a>(p: &CheckedProject, stmt: &'a Instruction) -> Option<(&'a Expr, &'a Expr)> {
    let call = evaluate(stmt)?;
    let ExprKind::Call { callee, args } = &call.kind else {
        return None;
    };
    let [l, r] = args.as_slice() else { return None };
    (matches!(&callee.kind,ExprKind::Ident(n) if n=="AssertEq")
        && matches!(
            checked_call(p, call)?.target,
            CallTarget::Builtin("AssertEq")
        ))
    .then_some((l, r))
}

pub(super) fn check_task(
    p: &CheckedProject,
    e: &Expr,
    name: &str,
    probe: &str,
    positive: bool,
) -> Option<ExprId> {
    let call = if positive { e } else { unary(p, e, UnOp::Not)? };
    let (receiver, []) = method(p, call, probe)? else {
        return None;
    };
    (p.types.get(call.id as usize) == Some(&Type::Bool)
        && local_name(p, receiver, &Type::Task)? == name)
        .then_some(call.id)
}

pub(super) fn strong_count(p: &CheckedProject, e: &Expr, arc: &str) -> Option<()> {
    let (receiver, []) = method(p, e, "StrongCount")? else {
        return None;
    };
    (local_name(p, receiver, &owner())? == arc && p.types.get(e.id as usize) == Some(&I64))
        .then_some(())
}

impl Root {
    pub(super) fn prove(p: &CheckedProject, key: &str) -> Option<Self> {
        let f = p.functions.get(&p.main_key()?)?;
        checked_body_where(
            p,
            f,
            false,
            &[],
            |block| {
                let mut names = BTreeSet::new();
                block.stmts.iter().all(|s| match s {
                    Stmt::Let {
                        name,
                        mutable: false,
                        init,
                        ty,
                        ..
                    } => {
                        names.insert(name.as_str())
                            && (p.async_start(init.id).is_none() || ty.is_none())
                    }
                    Stmt::Expr(_) => true,
                    _ => false,
                })
            },
            |ops| Self::decode(p, key, ops),
        )
    }

    fn decode(p: &CheckedProject, key: &str, ops: &[Instruction]) -> Option<Self> {
        let [create, retain, baseline, windows @ ..] = ops else {
            return None;
        };
        let (signals, channel) = create_channel(p, create, &signal_type(), 1)?;
        let (arc, new) = binding(retain)?;
        let [payload] = builtin(p, new, "Arc.New")? else {
            return None;
        };
        let (count, initial) = binding(baseline)?;
        strong_count(p, initial, arc)?;
        if !integer(p, payload, 233)
            || p.types.get(new.id as usize) != Some(&owner())
            || windows.len() != 18
        {
            return None;
        }
        let mut proof = Self {
            channel,
            starts: [0; 3],
            joins: [0; 3],
            receives: [0; 3],
            trace: Trace::read(ops)?,
        };
        for (i, ms) in [0, 40, 60001].into_iter().enumerate() {
            let [input, start, test, a, b, log] = &windows[6 * i..6 * i + 6] else {
                return None;
            };
            let (delay, duration) = binding(input)?;
            let (active, call) = binding(start)?;
            let capture = [
                (delay.to_owned(), I32),
                (signals.to_owned(), signal_type()),
                (arc.to_owned(), owner()),
            ];
            let launch = Start::prove(p, call, &capture)?;
            if !integer(p, duration, ms)
                || p.types.get(duration.id as usize) != Some(&I32)
                || launch.key != key
                || !literal_print(p, log)
            {
                return None;
            }
            proof.starts[i] = launch.id;

            // The reject probe is left-associated. Require the negative
            // Join to run first; neither IsFailed nor a Boolean OR suffices.
            let result = assertion(p, test, "Assert")?;
            let rejected = ms == 60001;
            let pair_test = if rejected {
                let (first, not_cancelled) = pair(p, result, BinOp::And)?;
                check_task(p, not_cancelled, active, "IsCancelled", false)?;
                first
            } else {
                result
            };
            let (join, status) = pair(p, pair_test, BinOp::And)?;
            proof.joins[i] = check_task(p, join, active, "Join", !rejected)?;
            check_task(
                p,
                status,
                active,
                if rejected { "IsFailed" } else { "IsCompleted" },
                true,
            )?;

            // The timed-success path observes the signal before checking
            // the owner. The other two branches first reject late Cancel.
            let (message, current, saved) = if i == 1 {
                let (current, saved) = equal(p, b)?;
                (a, current, saved)
            } else {
                let (cancel, restored) = pair(p, assertion(p, a, "Assert")?, BinOp::And)?;
                check_task(p, cancel, active, "Cancel", false)?;
                let (current, saved) = pair(p, restored, BinOp::Eq)?;
                (b, current, saved)
            };
            strong_count(p, current, arc)?;
            if local_name(p, saved, &I64)? != count {
                return None;
            }

            let (recv, expected) = equal(p, message)?;
            let expected = if rejected {
                unary(p, expected, UnOp::Neg)?
            } else {
                expected
            };
            if !integer(p, expected, if rejected { 1 } else { 233 })
                || p.types.get(recv.id as usize) != Some(&I64)
            {
                return None;
            }
            proof.receives[i] = receive(p, recv, signals)?.id;
        }
        Some(proof)
    }
}
