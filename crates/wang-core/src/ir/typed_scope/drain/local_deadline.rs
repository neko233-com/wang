//! A local timer is an owned child, not an argument captured by the
//! caller. Its expression describes one PC0 operation. Only the terminal
//! continuation may use the result; no Task value is exposed to the tail.
mod root;
#[cfg(test)]
mod tests;
use super::*;
use crate::ast::{BinOp, MatchPattern, UnOp};
use crate::ir::{ContinuationPlan, Inputs, Integer, ResumeEdge, ResumeRegion};
use root::Root;
use std::collections::BTreeSet;

const I32: Type = Type::Int(IntTy::I32);
const I64: Type = Type::Int(IntTy::I64);
fn owner() -> Type {
    Type::Arc(Box::new(I64))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncLocalDeadline {
    worker: String,
    step: Step,
    root: Root,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Step {
    producer: ExprId,
    wait: UnitAwait,
    signals: [ExprId; 2],
    trace: Trace,
}

impl CheckedProject {
    pub fn async_local_deadline_for(&self, key: &str) -> Option<&AsyncLocalDeadline> {
        self.async_local_deadline
            .as_deref()
            .filter(|d| d.worker_key() == key)
    }
    pub fn async_local_deadline_site(&self, id: ExprId) -> Option<&AsyncLocalDeadline> {
        self.async_local_deadline.as_deref().filter(|d| {
            [d.producer(), d.await_id(), d.operand()].contains(&id)
                || d.is_direct_start(id)
                || d.signals().contains(&id)
                || d.root_receives().contains(&id)
        })
    }
}

impl AsyncLocalDeadline {
    pub fn worker_key(&self) -> &str {
        &self.worker
    }
    pub fn producer(&self) -> ExprId {
        self.step.producer
    }
    pub fn await_id(&self) -> ExprId {
        self.step.wait.await_id
    }
    pub fn operand(&self) -> ExprId {
        self.step.wait.operand
    }
    pub fn signals(&self) -> &[ExprId] {
        &self.step.signals
    }
    pub fn channel(&self) -> ExprId {
        self.root.channel
    }
    pub fn starts(&self) -> &[ExprId] {
        &self.root.starts
    }
    pub fn root_receives(&self) -> &[ExprId] {
        &self.root.receives
    }
    pub fn root_joins(&self) -> &[ExprId] {
        &self.root.joins
    }
    pub fn is_direct_start(&self, id: ExprId) -> bool {
        self.starts().contains(&id)
    }

    /// The only provisional typing decision: which immutable binding can
    /// supply a Unit operand? The result never grants admission on its own.
    pub(crate) fn candidate(f: &FnDef, entry: usize) -> Option<ExprId> {
        if !TYPED_ASYNC_ENABLED
            || !f.is_async
            || f.module != entry
            || f.is_pub
            || f.is_extern
            || f.name == "main"
            || f.ret != Type::Void
            || !f.annotations.is_empty()
            || !f.type_params.is_empty()
            || f.generic_instance.is_some()
            || !f.mutable_params.is_empty()
            || !f.take_params.is_empty()
            || f.key != format!("m{entry}::{}", f.name)
            || !f
                .params
                .iter()
                .map(|(_, t)| t)
                .eq([I32, signal_type(), owner()].iter())
        {
            return None;
        }
        let [Stmt::Expr(_), Stmt::Let {
            name,
            init,
            ty: None,
            mutable: false,
            ..
        }, Stmt::Let {
            init: wait,
            ty: None,
            mutable: false,
            ..
        }, Stmt::Let {
            ty: None,
            mutable: false,
            ..
        }, Stmt::If { .. }] = &f.body.as_ref()?.stmts[..]
        else {
            return None;
        };
        let ExprKind::Await(task) = &wait.kind else {
            return None;
        };
        (matches!(&task.kind, ExprKind::Ident(n) if n==name)
            && matches!(init.kind, ExprKind::Call { .. }))
        .then_some(init.id)
    }

    pub fn matches(&self, p: &CheckedProject) -> bool {
        p.functions
            .get(&self.worker)
            .is_some_and(|worker| self.matches_worker(p, worker))
    }

    pub(in crate::ir) fn matches_worker(&self, p: &CheckedProject, worker: &FnDef) -> bool {
        if self.worker != worker.key
            || p.async_local_deadline_for(&self.worker) != Some(self)
            || !p.may_unwind_fallible_task(&self.worker)
        {
            return false;
        }
        let Some(actual) = p.functions.get(&self.worker) else {
            return false;
        };
        Self::prove(p, actual).as_ref() == Some(self)
            && (std::ptr::eq(actual, worker) || Step::prove(p, worker).as_ref() == Some(&self.step))
    }

    fn prove(p: &CheckedProject, f: &FnDef) -> Option<Self> {
        if p.resumable_tasks.len() != 1
            || !p.async_timer_observers.is_empty()
            || !p.async_scopes.is_empty()
            || p.async_scheduled.is_some()
            || p.async_ancestor.is_some()
            || p.async_drain.is_some()
            || p.async_failure.is_some()
            || p.async_select_scope.is_some()
            || !exclusive_entries(p, &[])
        {
            return None;
        }
        let step = Step::prove(p, f)?;
        let root = Root::prove(p, &f.key)?;
        let mut ids = BTreeSet::new();
        if !step
            .trace
            .ids
            .iter()
            .chain(root.trace.ids.iter())
            .all(|id| ids.insert(*id))
        {
            return None;
        }
        for (i, res) in p.resolutions.iter().enumerate() {
            let id = i as ExprId;
            if p.async_start(id).is_some() && !root.starts.contains(&id) {
                return None;
            }
            let (module, name) = match res {
                Res::Fn { module, name, .. }
                | Res::FnRef { module, name }
                | Res::Extension { module, name }
                | Res::ReadWindow {
                    module,
                    reader: name,
                } => (*module, name),
                _ => continue,
            };
            if module == p.entry && name == &f.name && !root.starts.contains(&id) {
                return None;
            }
        }
        Some(Self {
            worker: f.key.clone(),
            step,
            root,
        })
    }

    pub(crate) fn claim(p: &mut CheckedProject) -> Result<(), Vec<Diagnostic>> {
        let Some((key, _)) = p
            .resumable_tasks
            .iter()
            .find(|(_, plan)| plan.deadline_start.is_some() && plan.unit_await.is_some())
        else {
            return Ok(());
        };
        let f = &p.functions[key];
        let proof=Self::prove(p,f).ok_or_else(||vec![Diagnostic::error_code(
            Some(p.modules[f.module].source.clone()),f.span,"E_ASYNC_UNPROVEN",
            "a local typed deadline requires a unique producer and exclusive joined signal receipts")])?;
        p.async_local_deadline = Some(Box::new(proof));
        Ok(())
    }
}

impl Step {
    fn prove(p: &CheckedProject, f: &FnDef) -> Option<Self> {
        let candidate = AsyncLocalDeadline::candidate(f, p.entry)?;
        let plan = p.continuation(&f.key)?;
        let unit = plan.unit_await.as_ref()?;
        // Reconstruct the full plan, including the private start ordinal,
        // delay ID, exact PC range, zero masks and absence of other routes.
        if ContinuationPlan::for_unit_deadline(p, f, unit.clone())
            .ok()?
            .ne(plan)
            || plan.slots
                != [
                    ResumeSlot::Scalar,
                    ResumeSlot::Channel,
                    ResumeSlot::RetainedArc,
                ]
            || !matches!(&plan.sites[..],[s] if s.pc==ResumePc::FIRST
                && s.region==ResumeRegion::ROOT && s.range==(2..5) && s.edge==ResumeEdge::Stop)
        {
            return None;
        }
        let start = plan.deadline_start.as_ref()?;
        let inspect = |body: &Body| {
            let [print] = start.prefix(body)? else {
                return None;
            };
            let [_, bind, tail @ ..] = &body.instructions[..] else {
                return None;
            };
            let [_, project, branch] = tail else {
                return None;
            };
            let (local, producer) = binding(bind)?;
            let [delay] = builtin(p, producer, "Task.AfterMs")? else {
                return None;
            };
            let Statement::Branch {
                condition,
                if_true,
                if_false: Some(other),
            } = &branch.op
            else {
                return None;
            };
            let (flag, matched) = binding(project)?;
            let shape = UnitAwait::terminal_match(p, f.module, matched)?;
            let mut names = f
                .params
                .iter()
                .map(|(n, _)| n.as_str())
                .collect::<BTreeSet<_>>();
            if names.len() != 3
                || !names.insert(local)
                || !names.insert(binding(&tail[0])?.0)
                || !names.insert(flag)
                || !literal_print(p, print)
                || producer.id != candidate
                || producer.id != start.producer
                || local != start.binding
                || local != unit.binding
                || p.types.get(producer.id as usize) != Some(&Type::Task)
                || start.delay(body)?.id != delay.id
                || !unit.matches_step(p, f, tail)
                || p.types.get(matched.id as usize) != Some(&Type::Bool)
                || !matches!(
                    p.resolutions.get(shape.subject.id as usize),
                    Some(Res::None)
                )
                || local_name(p, condition, &Type::Bool)? != flag
            {
                return None;
            }
            let ready = TaskOutcomeCase::Ready.unit_descriptor(f.module);
            for arm in shape.arms() {
                let PatternPlan::PayloadCase(case, None) = arm.pattern else {
                    return None;
                };
                if !matches!(arm.result.kind,ExprKind::Bool(v) if v==(case==&ready))
                    || !matches!(p.resolutions.get(arm.result.id as usize), Some(Res::None))
                    || p.types.get(arm.result.id as usize) != Some(&Type::Bool)
                {
                    return None;
                }
            }
            let Res::Compute { op } = p.resolutions.get(delay.id as usize)? else {
                return None;
            };
            let Inputs::Binary(BinOp::Add, left, right) = op.bind(delay).ok()? else {
                return None;
            };
            if op.integer != Some(Integer::Signed(IntTy::I32))
                || !matches!(delay.kind, ExprKind::Binary { op: BinOp::Add, .. })
                || p.types.get(delay.id as usize) != Some(&I32)
                || local_name(p, left, &I32)? != f.params[0].0
                || !integer(p, right, 0)
                || p.types.get(right.id as usize) != Some(&I32)
            {
                return None;
            }
            let send = |arm: &Body, yes: bool| {
                let [only] = &arm.instructions[..] else {
                    return None;
                };
                let call = evaluate(only)?;
                let (receiver, [value]) = method(p, call, "TrySend")? else {
                    return None;
                };
                if local_name(p, receiver, &signal_type())? != f.params[1].0
                    || p.types.get(call.id as usize) != Some(&Type::Bool)
                    || p.types.get(value.id as usize) != Some(&I64)
                {
                    return None;
                }
                if yes {
                    let (held, []) = method(p, value, "Get")? else {
                        return None;
                    };
                    if local_name(p, held, &owner())? != f.params[2].0 {
                        return None;
                    }
                } else if !integer(p, unary(p, value, UnOp::Neg)?, 1) {
                    return None;
                }
                Some(call.id)
            };
            Some(Self {
                producer: producer.id,
                wait: unit.clone(),
                signals: [send(if_true, true)?, send(other, false)?],
                trace: Trace::read(&body.instructions)?,
            })
        };
        let checked = inspect(executable_body(p, f).ok()??)?;
        (inspect(&Body::lower(p, f.body.as_ref()?).ok()?)? == checked).then_some(checked)
    }
}

fn integer(p: &CheckedProject, e: &Expr, n: i64) -> bool {
    matches!(e.kind,ExprKind::Int(value) if value==n)
        && matches!(p.resolutions.get(e.id as usize), Some(Res::None))
}

fn unary<'a>(p: &CheckedProject, e: &'a Expr, want: UnOp) -> Option<&'a Expr> {
    let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
        return None;
    };
    let Inputs::Unary(actual, value) = op.bind(e).ok()? else {
        return None;
    };
    (actual == want && matches!(e.kind,ExprKind::Unary{op,..} if op==want)).then_some(value)
}

// Include the identities of nested reads, operands and branch expressions.
// A stale executable body can retain all top-level call IDs.
#[derive(Default, Clone, Debug, PartialEq, Eq)]
struct Trace {
    ids: Vec<ExprId>,
    names: Vec<String>,
}
impl Trace {
    fn read(ops: &[Instruction]) -> Option<Self> {
        let mut trace = Self::default();
        trace.block(ops)?;
        Some(trace)
    }
    fn block(&mut self, ops: &[Instruction]) -> Option<()> {
        for op in ops {
            match &op.op {
                Statement::Bind { name, init } => {
                    self.names.push(name.clone());
                    self.expr(init)?;
                }
                Statement::Evaluate(e) => self.expr(e)?,
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    self.expr(condition)?;
                    self.block(&if_true.instructions)?;
                    if let Some(other) = if_false {
                        self.block(&other.instructions)?;
                    }
                }
                _ => return None,
            }
        }
        Some(())
    }
    fn expr(&mut self, e: &Expr) -> Option<()> {
        self.ids.push(e.id);
        match &e.kind {
            ExprKind::Call { callee, args } => {
                self.expr(callee)?;
                for arg in args {
                    self.expr(arg)?;
                }
            }
            ExprKind::Binary { left, right, .. } => {
                self.expr(left)?;
                self.expr(right)?;
            }
            ExprKind::Unary { expr, .. } | ExprKind::Await(expr) => self.expr(expr)?,
            ExprKind::Field { base, name } => {
                self.names.push(name.clone());
                self.expr(base)?;
            }
            ExprKind::Ident(name) => self.names.push(name.clone()),
            ExprKind::Int(_) | ExprKind::Bool(_) => {}
            ExprKind::Str(parts) => {
                for part in parts {
                    let StrSeg::Text(text) = part else {
                        return None;
                    };
                    self.names.push(text.clone());
                }
            }
            ExprKind::Match { subject, arms } => {
                self.expr(subject)?;
                for arm in arms {
                    let MatchPattern::Constant(pattern) = &arm.pattern else {
                        return None;
                    };
                    self.expr(pattern)?;
                    self.expr(&arm.result)?;
                }
            }
            _ => return None,
        }
        Some(())
    }
}
