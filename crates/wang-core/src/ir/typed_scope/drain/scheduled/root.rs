//! Binding and observation order in the private root. An input task stays
//! independent even while its handle is captured by a parent's child.
use super::handoff::task_assertion;
use super::*;
use crate::ast::UnOp;
use crate::ir::Inputs;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Root {
    pub(super) jobs: [Job; 5],
    pub(super) ready: [Signal; 5],
    pub(super) direct: Start,
    pub(super) parent: String,
    pub(super) launch: ExprId,
    pub(super) args: [ExprId; 5],
    releases: [Signal; 4],
    checks: [Signal; 11],
    // Include the nested call, condition and literal IDs, not merely the
    // outer Assert statement or the handle in its argument.
    trace: Trace,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Trace {
    ids: Vec<ExprId>,
    names: Vec<String>,
    strings: Vec<String>,
}
impl Trace {
    fn expression(&mut self, e: &Expr) -> Option<()> {
        self.ids.push(e.id);
        match &e.kind {
            ExprKind::Call { callee, args } => {
                self.expression(callee)?;
                for arg in args {
                    self.expression(arg)?;
                }
            }
            ExprKind::Field { base, .. } => self.expression(base)?,
            ExprKind::Unary { expr, .. } => self.expression(expr)?,
            ExprKind::Ident(name) => self.names.push(name.clone()),
            ExprKind::Str(_) => self.strings.push(literal(e)?.into()),
            ExprKind::Int(_) => {}
            _ => return None,
        }
        Some(())
    }

    fn observe(&mut self, ops: &[Instruction]) -> Option<()> {
        for op in ops {
            match &op.op {
                Statement::While {
                    condition, body, ..
                } => {
                    self.expression(condition)?;
                    self.observe(&body.instructions)?;
                }
                Statement::Bind { name, init } => {
                    self.names.push(name.clone());
                    self.expression(init)?;
                }
                Statement::Evaluate(e) => self.expression(e)?,
                _ => return None,
            }
        }
        Some(())
    }
}

fn literal(e: &Expr) -> Option<&str> {
    let ExprKind::Str(parts) = &e.kind else {
        return None;
    };
    let [StrSeg::Text(s)] = &parts[..] else {
        return None;
    };
    (!s.is_empty()).then_some(s)
}

fn release_barrier<'a>(p: &CheckedProject, op: &'a Instruction) -> Option<&'a str> {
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
    literal(path)
}

impl Root {
    pub(super) fn prove(p: &CheckedProject) -> Option<Self> {
        let entry = p.functions.get(&p.main_key()?)?;
        // Source-only mutability and shadowing disappear after lowering.
        // The five file waits below each contain only a checked SleepMs.
        checked_body_where(
            p,
            entry,
            false,
            &[],
            |block| {
                let mut names = BTreeSet::new();
                block.stmts.iter().all(|s| match s {
                    Stmt::Let {
                        name,
                        mutable: false,
                        ty,
                        init,
                        ..
                    } => {
                        names.insert(name.as_str())
                            && (p.async_start(init.id).is_none() || ty.is_none())
                    }
                    Stmt::While { body, .. } => matches!(&body.stmts[..], [Stmt::Expr(_)]),
                    Stmt::Expr(_) => true,
                    _ => false,
                })
            },
            |ops| Self::check(p, ops),
        )
    }

    fn check(p: &CheckedProject, ops: &[Instruction]) -> Option<Self> {
        // The receiver is shared only for readiness. Each of the first
        // four senders has signalled before the direct binding, and the
        // fifth cannot exist until the successful root joins below.
        let [ready, ga, gl, gr, gz, a, l, r, z, ra, rl, rr, rz, direct_body @ ..] = ops else {
            return None;
        };
        let [pending, baseline, first, release_a, alternate, cancel_r, join_r, rest @ ..] =
            direct_body
        else {
            return None;
        };
        let [primary, probe_l, release_l, final_gate, release_z, joins @ ..] = rest else {
            return None;
        };
        let [join_pending, join_a, join_l, join_z, inherited @ ..] = joins else {
            return None;
        };
        let [late, held, rh, launch, stop, cancel_scope, join_scope, probe_held, release_held, join_held, end] =
            inherited
        else {
            return None;
        };
        let signal = signal_type();
        let (ready, _) = create_channel(p, ready, &signal, 4)?;
        let (ga, _) = create_channel(p, ga, &signal, 1)?;
        let (gl, _) = create_channel(p, gl, &signal, 1)?;
        let (gr, _) = create_channel(p, gr, &signal, 1)?;
        let (gz, _) = create_channel(p, gz, &signal, 1)?;
        let (late, _) = create_channel(p, late, &signal, 1)?;
        let (a, first_job) = Job::prove(p, a, ready, ga, false)?;
        let (l, left) = Job::prove(p, l, ready, gl, false)?;
        let (r, right) = Job::prove(p, r, ready, gr, false)?;
        let (z, last) = Job::prove(p, z, ready, gz, false)?;
        let (held, external) = Job::prove(p, held, ready, late, false)?;
        let jobs = [first_job, left, right, last, external];
        if jobs.iter().any(|j| j.key != jobs[0].key) {
            return None;
        }
        let take = |op| receive(p, evaluate(op)?, ready);
        let ready = [take(ra)?, take(rl)?, take(rr)?, take(rz)?, take(rh)?];
        let (pending, direct) = binding(pending)?;
        let direct = Start::prove(p, direct, &[a, l, r, z].map(|n| (n.to_owned(), Type::Task)))?;
        let mut paths = BTreeSet::new();
        for barrier in [first, alternate, primary, final_gate, stop] {
            if !paths.insert(release_barrier(p, barrier)?) {
                return None;
            }
        }
        if !literal_print(p, baseline) || !literal_print(p, end) {
            return None;
        }
        let (scope, launch) = binding(launch)?;
        let [reference, arg_a, arg_l, arg_h, arg_z] = builtin(p, launch, "Task.Launch")? else {
            return None;
        };
        if local_name(p, arg_a, &Type::Task)? != a
            || local_name(p, arg_l, &Type::Task)? != l
            || local_name(p, arg_h, &Type::Task)? != held
            || local_name(p, arg_z, &Type::Task)? != z
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let parent = callback(p, reference)?.key.clone();
        let releases = [
            send_one(p, evaluate(release_a)?, "Send", ga)?,
            send_one(p, evaluate(release_l)?, "Send", gl)?,
            send_one(p, evaluate(release_z)?, "Send", gz)?,
            send_one(p, evaluate(release_held)?, "Send", late)?,
        ];
        let checks = [
            task_assertion(p, cancel_r, r, "Cancel", true)?,
            task_assertion(p, join_r, r, "Join", false)?,
            task_assertion(p, probe_l, l, "IsDone", false)?,
            task_assertion(p, join_pending, pending, "Join", true)?,
            task_assertion(p, join_a, a, "Join", true)?,
            task_assertion(p, join_l, l, "Join", true)?,
            task_assertion(p, join_z, z, "Join", true)?,
            task_assertion(p, cancel_scope, scope, "Cancel", true)?,
            task_assertion(p, join_scope, scope, "Join", false)?,
            task_assertion(p, probe_held, held, "IsDone", false)?,
            task_assertion(p, join_held, held, "Join", true)?,
        ];
        let mut trace = Trace::default();
        trace.observe(ops)?;
        if trace.ids.iter().collect::<BTreeSet<_>>().len() != trace.ids.len() {
            return None;
        }
        Some(Self {
            jobs,
            ready,
            direct,
            parent,
            launch: launch.id,
            args: [reference.id, arg_a.id, arg_l.id, arg_h.id, arg_z.id],
            releases,
            checks,
            trace,
        })
    }
}
