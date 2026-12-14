//! Decode a timer observation window, not an arbitrary Task variable.
//! Statements outside the window may execute normally but cannot retain,
//! mutate, publish or inspect the timer or its observer.
use super::handoff::task_assertion;
use super::*;
use crate::ast::UnOp;
use std::collections::BTreeSet;

const I32: Type = Type::Int(IntTy::I32);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Window {
    pub(super) producer: ExprId,
    pub(super) start: Start,
    pub(super) discarded: bool,
    local: String,
    delay: Duration,
    accesses: Vec<Signal>,
    code: Option<[ExprId; 4]>,
    join: Option<Signal>,
    order: Vec<ExprId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Duration {
    id: ExprId,
    millis: i64,
    computed: Option<(String, ExprId, ExprId, [ExprId; 3])>,
}

// The dynamic producer remains a call. Check one observable argument
// evaluation followed by a return of that same parameter. Never fold it
// into a literal AfterMs, which would change the rejection semantics.
fn duration(p: &CheckedProject, e: &Expr, expected: TaskOutcomeCase) -> Option<Duration> {
    if p.types.get(e.id as usize) != Some(&I32) {
        return None;
    }
    if expected != TaskOutcomeCase::Failed {
        let ExprKind::Int(ms) = e.kind else {
            return None;
        };
        crate::ir::task_delay_ms(ms)?;
        if !matches!(p.resolutions.get(e.id as usize), Some(Res::None))
            || (ms == 0 && expected == TaskOutcomeCase::Cancelled)
        {
            return None;
        }
        return Some(Duration {
            id: e.id,
            millis: ms,
            computed: None,
        });
    }
    let ExprKind::Call { callee, args } = &e.kind else {
        return None;
    };
    let [arg] = &args[..] else {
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
    let key = format!("m{module}::{name}");
    let f = p.functions.get(&key)?;
    let [(param, ty)] = &f.params[..] else {
        return None;
    };
    if *module != p.entry
        || f.module != *module
        || f.key != key
        || &f.name != name
        || !matches!(&callee.kind,ExprKind::Ident(n) if n==name)
        || !take_params.is_empty()
        || !mutable_params.is_empty()
        || *ty != I32
        || f.ret != I32
        || p.types.get(arg.id as usize) != Some(&I32)
        || f.is_async
        || f.is_extern
        || f.is_pub
        || f.generic_instance.is_some()
        || !f.annotations.is_empty()
        || !f.type_params.is_empty()
        || !f.mutable_params.is_empty()
        || !f.take_params.is_empty()
    {
        return None;
    }
    let (millis, magnitude) = match &arg.kind {
        ExprKind::Unary { op: UnOp::Neg, .. } => {
            let Res::Compute { op } = p.resolutions.get(arg.id as usize)? else {
                return None;
            };
            let Inputs::Unary(UnOp::Neg, value) = op.bind(arg).ok()? else {
                return None;
            };
            let ExprKind::Int(v) = value.kind else {
                return None;
            };
            (v.checked_neg()?, value.id)
        }
        ExprKind::Int(v) => (*v, arg.id),
        _ => return None,
    };
    if !matches!(p.resolutions.get(magnitude as usize), Some(Res::None))
        || i32::try_from(millis).is_err()
        || crate::ir::task_delay_ms(millis).is_some()
    {
        return None;
    }
    let inspect = |body: &Body| {
        let [log, ret] = &body.instructions[..] else {
            return None;
        };
        let call = evaluate(log)?;
        let [printed] = builtin(p, call, "Io.Println")? else {
            return None;
        };
        let Statement::Return(Some(result)) = &ret.op else {
            return None;
        };
        (local_name(p, printed, &I32)? == param
            && local_name(p, result, &I32)? == param
            && printed.id != result.id
            && p.types.get(call.id as usize) == Some(&Type::Void))
        .then_some([call.id, printed.id, result.id])
    };
    let witness = inspect(executable_body(p, f).ok()??)?;
    let source = f.body.as_ref()?;
    if !matches!(&source.stmts[..], [Stmt::Expr(_), Stmt::Return { .. }])
        || inspect(&Body::lower(p, source).ok()?)? != witness
    {
        return None;
    }
    Some(Duration {
        id: e.id,
        millis,
        computed: Some((key, arg.id, magnitude, witness)),
    })
}

#[derive(Default)]
struct Lexical<'a> {
    bindings: BTreeSet<&'a str>,
    ids: BTreeSet<ExprId>,
    reads: BTreeMap<&'a str, Vec<ExprId>>,
}

impl<'a> Lexical<'a> {
    fn visit(&mut self, e: &'a Expr) -> Option<()> {
        if !self.ids.insert(e.id) {
            return None;
        }
        match &e.kind {
            ExprKind::Ident(name) => self.reads.entry(name).or_default().push(e.id),
            ExprKind::Call { callee, args } => {
                self.visit(callee)?;
                for arg in args {
                    self.visit(arg)?;
                }
            }
            ExprKind::Field { base, .. } => self.visit(base)?,
            ExprKind::Unary { expr, .. } => self.visit(expr)?,
            ExprKind::Binary { left, right, .. } => {
                self.visit(left)?;
                self.visit(right)?;
            }
            ExprKind::Int(_) | ExprKind::Bool(_) => {}
            ExprKind::Str(parts) if parts.iter().all(|s| matches!(s, StrSeg::Text(_))) => {}
            _ => return None,
        }
        Some(())
    }

    fn root(ops: &'a [Instruction]) -> Option<(Self, Vec<&'a Expr>)> {
        let mut names = Self::default();
        let mut values = Vec::new();
        for inst in ops {
            let expr = if let Some((name, init)) = binding(inst) {
                if !names.bindings.insert(name) {
                    return None;
                }
                init
            } else {
                evaluate(inst)?
            };
            names.visit(expr)?;
            values.push(expr);
        }
        Some((names, values))
    }
}

pub(super) fn observe(p: &CheckedProject, ops: &[Instruction]) -> Option<Observers> {
    let (root, values) = Lexical::root(ops)?;
    let mut result = Observers::new();
    let mut origins = BTreeSet::new();
    for (i, &call) in values.iter().enumerate() {
        let Some(target) = p.async_start(call.id) else {
            continue;
        };
        let worker = p.functions.get(&target.target)?;
        let step = TimerStep::prove(p, worker)?;
        let failed = step.expected == TaskOutcomeCase::Failed;
        let cancel = step.expected == TaskOutcomeCase::Cancelled;
        let begin = i.checked_sub(if failed { 6 } else { 1 })?;
        let (timer, producer) = binding(&ops[begin])?;
        let [delay] = builtin(p, producer, "Task.AfterMs")? else {
            return None;
        };
        if !origins.insert(producer.id) || p.types.get(producer.id as usize) != Some(&Type::Task) {
            return None;
        }
        let delay = duration(p, delay, step.expected)?;
        let start = Start::prove(p, call, &[(timer.to_owned(), Type::Task)])?;
        let mut reads = Vec::new();
        let mut accesses = Vec::new();
        let mut code = None;
        if failed {
            for (offset, (name, positive)) in [
                ("IsDone", true),
                ("IsFailed", true),
                ("Cancel", false),
                ("Join", false),
            ]
            .into_iter()
            .enumerate()
            {
                let signal = task_assertion(p, &ops[begin + offset + 1], timer, name, positive)?;
                reads.push(signal.channel);
                accesses.push(signal);
            }
            let query = TimerStep::range_rejection(p, assertion(p, &ops[i - 1], "Assert")?, timer)?;
            reads.push(query[2]);
            code = Some(query);
        }
        reads.push(*start.args.first()?);
        let mut next = i + 1;
        if cancel {
            for (name, positive) in [("IsDone", false), ("Cancel", true), ("Join", false)] {
                let signal = task_assertion(p, ops.get(next)?, timer, name, positive)?;
                next += 1;
                reads.push(signal.channel);
                accesses.push(signal);
            }
        }
        let join = if let Some((observer, _)) = binding(&ops[i]) {
            let signal = task_assertion(p, ops.get(next)?, observer, "Join", true)?;
            if root.reads.get(observer)?.as_slice() != [signal.channel] {
                return None;
            }
            next += 1;
            Some(signal)
        } else {
            // No general permission to discard a captured, failed, or
            // cancellable observer. The real root drains the last call.
            if step.expected != TaskOutcomeCase::Ready || next != ops.len() {
                return None;
            }
            None
        };
        if cancel {
            let signal = task_assertion(p, ops.get(next)?, timer, "Cancel", false)?;
            next += 1;
            reads.push(signal.channel);
            accesses.push(signal);
        }
        if root.reads.get(timer)? != &reads {
            return None;
        }
        let window = Window {
            producer: producer.id,
            start,
            discarded: join.is_none(),
            local: timer.into(),
            delay,
            accesses,
            code,
            join,
            order: values.get(begin..next)?.iter().map(|e| e.id).collect(),
        };
        result
            .entry(worker.key.clone())
            .or_insert_with(|| AsyncTimerObserver {
                worker: worker.key.clone(),
                step,
                windows: Vec::new(),
            })
            .windows
            .push(window);
    }
    Some(result)
}
