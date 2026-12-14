//! Source-level mutation is erased by lowering. Verify the single assignable
//! gate alias before comparing both executable views of the complete round.
mod tail;
use super::*;
use crate::ast::{BinOp, UnOp};
use crate::ir::{Inputs, Integer, Place, Update};
use std::collections::BTreeSet;
const WORD: Type = Type::Int(IntTy::I32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Round {
    bounds: [ExprId; 2],
    creates: [ExprId; 7],
    pub(super) waiters: [Job; 3],
    pub(super) ready: [Signal; 3],
    pub(super) seed: Signal,
    pub(super) seed_operand: ExprId,
    pub(super) scope: String,
    pub(super) launch: ExprId,
    pub(super) args: [ExprId; 5],
    pub(super) ack: Signal,
    pub(super) observer: Signal,
    pub(super) marker: Signal,
    pub(super) trigger: Job,
    pub(super) fire: Signal,
    pub(super) releases: [Signal; 3],
    assignment: [ExprId; 3],
    effects: Vec<ExprId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Job {
    pub(super) id: ExprId,
    pub(super) args: [ExprId; 3],
    key: String,
    body: [Signal; 2],
}

impl Job {
    // The three inputs wait on independent gates. The trigger is their
    // dual: it first waits for fire, then releases only the selected gate.
    fn prove<'a>(
        p: &CheckedProject,
        op: &'a Instruction,
        a: &str,
        b: &str,
        trigger: bool,
    ) -> Option<(&'a str, Self)> {
        let (name, launch) = binding(op)?;
        let [reference, first, second] = builtin(p, launch, "Task.Launch")? else {
            return None;
        };
        if local_name(p, first, &signal_type())? != a
            || local_name(p, second, &signal_type())? != b
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let f = callback(p, reference)?;
        let body = checked_body(p, f, false, &[signal_type(), signal_type()], |body| {
            let [x, y] = body else { return None };
            let one = &f.params[0].0;
            let two = &f.params[1].0;
            if trigger {
                Some([
                    receive(p, evaluate(x)?, one)?,
                    send_one(p, evaluate(y)?, "Send", two)?,
                ])
            } else {
                Some([
                    send_one(p, evaluate(x)?, "Send", one)?,
                    receive(p, evaluate(y)?, two)?,
                ])
            }
        })?;
        Some((
            name,
            Self {
                id: launch.id,
                args: [reference.id, first.id, second.id],
                key: f.key.clone(),
                body,
            },
        ))
    }
}

impl Round {
    pub(super) fn prove(p: &CheckedProject) -> Option<Self> {
        let main = p.functions.get(&p.main_key()?)?;
        if main.module != p.entry
            || main.is_async
            || main.is_extern
            || main.is_pub
            || main.ret != Type::Void
            || !main.params.is_empty()
            || !main.annotations.is_empty()
            || !main.type_params.is_empty()
            || main.generic_instance.is_some()
            || !main.mutable_params.is_empty()
            || !main.take_params.is_empty()
        {
            return None;
        }
        let source = main.body.as_ref()?;
        let mut loops = source.stmts.iter().filter_map(|s| match s {
            Stmt::For { var, body, .. } => Some((var, body)),
            _ => None,
        });
        let (index, block) = loops.next()?;
        if loops.next().is_some() {
            return None;
        }
        let mut names = BTreeSet::from([index.as_str()]);
        let mut mutable = None;
        for stmt in &block.stmts {
            if let Stmt::Let {
                name,
                init,
                mutable: change,
                ..
            } = stmt
            {
                if !names.insert(name.as_str()) || (*change && mutable.replace(init.id).is_some()) {
                    return None;
                }
            }
        }
        let alias = mutable?;
        let prove = |body: &Body| {
            let mut program = body.instructions.iter().filter(|op| !literal_print(p, op));
            let Statement::Range {
                binding,
                bounds,
                body,
                ..
            } = &program.next()?.op
            else {
                return None;
            };
            if program.next().is_some()
                || binding != index
                || bounds.integer != Integer::Signed(IntTy::I32)
                || !number(p, &bounds.start, 0)
                || !number(p, &bounds.end, 100)
            {
                return None;
            }
            Self::check(
                p,
                &body.instructions,
                binding,
                alias,
                [bounds.start.id, bounds.end.id],
            )
        };
        let checked = prove(executable_body(p, main).ok()??)?;
        (prove(&Body::lower(p, source).ok()?)? == checked).then_some(checked)
    }

    fn check(
        p: &CheckedProject,
        ops: &[Instruction],
        index: &str,
        alias: ExprId,
        bounds: [ExprId; 2],
    ) -> Option<Self> {
        let order: Vec<_> = ops.iter().filter(|op| !literal_print(p, op)).collect();
        let [ready, ga, gl, gr, out, fire, pipe, first, left, right, ra, rl, rr, choice, seed, launch, ack, waiting, commit, marker, selected, choose, trigger, start, tail @ ..] =
            order.as_slice()
        else {
            return None;
        };
        let (ready, a) = create_channel(p, ready, &signal_type(), 3)?;
        let (ga, b) = create_channel(p, ga, &signal_type(), 1)?;
        let (gl, c) = create_channel(p, gl, &signal_type(), 1)?;
        let (gr, d) = create_channel(p, gr, &signal_type(), 1)?;
        let (out, e) = create_channel(p, out, &signal_type(), 3)?;
        let (fire, f) = create_channel(p, fire, &signal_type(), 1)?;
        let (pipe, g) = create_channel(p, pipe, &transport(), 1)?;
        let (first, x) = Job::prove(p, first, ready, ga, false)?;
        let (left, y) = Job::prove(p, left, ready, gl, false)?;
        let (right, z) = Job::prove(p, right, ready, gr, false)?;
        if x.key != y.key || x.key != z.key {
            return None;
        }
        let ready = [
            receive(p, evaluate(ra)?, ready)?,
            receive(p, evaluate(rl)?, ready)?,
            receive(p, evaluate(rr)?, ready)?,
        ];

        let (choice, even) = binding(choice)?;
        let (parity, zero) = binary(p, even, BinOp::Eq, &Type::Bool)?;
        let (counter, two) = binary(p, parity, BinOp::Mod, &WORD)?;
        let (seed, task) = send_task(p, seed, pipe)?;
        let (owner, launch) = binding(launch)?;
        let [reference, head, yes, handoff, sink] = builtin(p, launch, "Task.LaunchScoped")? else {
            return None;
        };
        if local_name(p, counter, &WORD)? != index
            || !number(p, two, 2)
            || !number(p, zero, 0)
            || local_name(p, task, &Type::Task)? != right
            || local_name(p, head, &Type::Task)? != first
            || local_name(p, yes, &Type::Task)? != left
            || local_name(p, handoff, &transport())? != pipe
            || local_name(p, sink, &signal_type())? != out
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let scope = callback(p, reference)?;
        // Without this exact acknowledgement the seed is also a well-typed
        // Task. Reading the observer early would race the parent itself.
        let ack = receive(p, equality(p, ack, 10)?, out)?;
        let (observer_name, observer) = receive_task(p, waiting, pipe)?;
        let (condition, [allow, done], [cancel, stopped]) = fork(commit)? else {
            return None;
        };
        if local_name(p, condition, &Type::Bool)? != choice {
            return None;
        }
        let release = send_one(p, evaluate(allow)?, "Send", ga)?;
        task_assertion(p, done, first, "Join", true)?;
        task_assertion(p, cancel, first, "Cancel", true)?;
        task_assertion(p, stopped, first, "Join", false)?;
        let marker = receive(p, equality(p, marker, 1)?, out)?;

        let (selected, preferred) = binding(selected)?;
        let (other, [assign]) = guard(choose)? else {
            return None;
        };
        let Statement::Assign(store) = &assign.op else {
            return None;
        };
        if preferred.id != alias
            || local_name(p, preferred, &signal_type())? != gl
            || local_name(p, not(p, other)?, &Type::Bool)? != choice
            || store.update != Update::Set
            || store.ty != signal_type()
            || !matches!(store.destination(),Place::Local(name) if name==selected)
            || local_name(p, &store.target, &signal_type())? != selected
            || local_name(p, &store.rhs, &signal_type())? != gr
        {
            return None;
        }
        let (armed, trigger) = Job::prove(p, trigger, fire, selected, true)?;
        let fire = send_one(p, evaluate(start)?, "Send", fire)?;
        let [right_open, left_open] = tail::Observation {
            owner,
            observer: observer_name,
            armed,
            choice,
            out,
            left,
            right,
            gl,
            gr,
        }
        .prove(p, tail)?;
        let mut effects = Vec::new();
        trace(&mut effects, ops)?;
        if effects.iter().collect::<BTreeSet<_>>().len() != effects.len() {
            return None;
        }
        Some(Self {
            bounds,
            creates: [a, b, c, d, e, f, g],
            waiters: [x, y, z],
            ready,
            seed,
            seed_operand: task.id,
            scope: scope.key.clone(),
            launch: launch.id,
            args: [reference.id, head.id, yes.id, handoff.id, sink.id],
            ack,
            observer,
            marker,
            trigger,
            fire,
            releases: [release, right_open, left_open],
            assignment: [preferred.id, store.target.id, store.rhs.id],
            effects,
        })
    }
}

fn trace(ids: &mut Vec<ExprId>, ops: &[Instruction]) -> Option<()> {
    for op in ops {
        match &op.op {
            Statement::Bind { init, .. } | Statement::Evaluate(init) => ids.push(init.id),
            Statement::Assign(store) => ids.extend([store.target.id, store.rhs.id]),
            Statement::Branch {
                condition,
                if_true,
                if_false,
            } => {
                ids.push(condition.id);
                trace(ids, &if_true.instructions)?;
                if let Some(other) = if_false {
                    trace(ids, &other.instructions)?;
                }
            }
            _ => return None,
        }
    }
    Some(())
}

fn guard(op: &Instruction) -> Option<(&Expr, &[Instruction])> {
    let Statement::Branch {
        condition,
        if_true,
        if_false: None,
    } = &op.op
    else {
        return None;
    };
    Some((condition, &if_true.instructions))
}
fn fork(op: &Instruction) -> Option<(&Expr, &[Instruction], &[Instruction])> {
    let Statement::Branch {
        condition,
        if_true,
        if_false: Some(other),
    } = &op.op
    else {
        return None;
    };
    Some((condition, &if_true.instructions, &other.instructions))
}
fn binary<'a>(
    p: &CheckedProject,
    e: &'a Expr,
    expected: BinOp,
    ty: &Type,
) -> Option<(&'a Expr, &'a Expr)> {
    let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
        return None;
    };
    let Inputs::Binary(kind, a, b) = op.bind(e).ok()? else {
        return None;
    };
    (kind == expected
        && matches!(e.kind,ExprKind::Binary{op,..} if op==expected)
        && p.types.get(e.id as usize) == Some(ty))
    .then_some((a, b))
}
fn unary<'a>(p: &CheckedProject, e: &'a Expr, expected: UnOp) -> Option<&'a Expr> {
    let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
        return None;
    };
    let Inputs::Unary(kind, a) = op.bind(e).ok()? else {
        return None;
    };
    (kind == expected && matches!(e.kind,ExprKind::Unary{op,..} if op==expected)).then_some(a)
}
fn not<'a>(p: &CheckedProject, e: &'a Expr) -> Option<&'a Expr> {
    unary(p, e, UnOp::Not)
}
fn number(p: &CheckedProject, e: &Expr, expected: i64) -> bool {
    matches!(e.kind,ExprKind::Int(v) if v==expected)
        && matches!(p.resolutions.get(e.id as usize), Some(Res::None))
}
fn equality<'a>(p: &CheckedProject, op: &'a Instruction, n: i64) -> Option<&'a Expr> {
    let e = evaluate(op)?;
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    let [value, expected] = args.as_slice() else {
        return None;
    };
    let literal = if n < 0 {
        unary(p, expected, UnOp::Neg)?
    } else {
        expected
    };
    if !matches!(&callee.kind,ExprKind::Ident(name) if name=="AssertEq")
        || !matches!(checked_call(p, e)?.target, CallTarget::Builtin("AssertEq"))
        || !number(p, literal, n.abs())
    {
        return None;
    }
    Some(value)
}
