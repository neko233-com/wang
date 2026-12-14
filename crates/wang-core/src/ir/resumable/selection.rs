//! A four-PC selection contains two possible histories, not a linear
//! sequence. The native edge bitmap intentionally loses the truth order;
//! never use it to reconstruct the condition or to authorize an arm.
mod effects;
mod graph;
mod nested;
mod range;
mod timer;
pub(super) use graph::UnitGraph;
pub(super) use nested::NestedGraph;
pub(super) use range::UnitRange;
pub(in crate::ir) use timer::TimerStep;
#[cfg(test)]
mod tests;
use super::*;
use crate::ir::{PatternPlan, TaskOutcomeCase, UnitAwait};
use crate::types::IntTy;
use effects::Trace;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct UnitSelect {
    source: Selector,
    branch: usize,
    condition: ExprId,
    entry: Trace,
    on_true: Arm,
    on_false: Arm,
    merge: Trace,
}

// The same target and adjacency bitmaps can have different ownership:
// returning to slot zero does not distinguish an Arc from a scoped sink.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Selector {
    Tasks,
    Retained,
    Scoped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Arm {
    pc: ResumePc,
    region: ResumeRegion,
    await_id: ExprId,
    effects: Trace,
}

const REFUSED: &str = "a Unit selection requires one checked predicate, two ordered lexical awaits, and one immediate convergence";

impl ContinuationPlan {
    pub(crate) fn is_unit_select(&self) -> bool {
        self.unit_select.is_some() || self.unit_graph.is_some() || self.is_unit_nested()
    }

    pub(crate) fn is_unit_nested(&self) -> bool {
        self.unit_nested.is_some()
    }

    pub(crate) fn is_unit_graph(&self) -> bool {
        self.unit_graph.is_some()
    }

    pub(crate) fn is_scoped_select(&self) -> bool {
        self.unit_select
            .as_deref()
            .is_some_and(|s| s.source == Selector::Scoped)
    }

    pub(in crate::ir) fn selection_marker(&self) -> Option<ExprId> {
        self.unit_select.as_deref()?.entry.marker
    }

    pub(crate) fn for_unit_select(
        p: &CheckedProject,
        worker: &FnDef,
        units: [UnitAwait; 4],
    ) -> Result<Self, String> {
        let Some(body) = &worker.body else {
            return Err(REFUSED.into());
        };
        let mode = match worker.params.as_slice() {
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Task)] => Selector::Tasks,
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Arc(t))]
                if **t == Type::Int(IntTy::I64) =>
            {
                Selector::Retained
            }
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Channel(t))]
                if **t == Type::Int(IntTy::I64) =>
            {
                Selector::Scoped
            }
            _ => return Err("unsupported Unit selection captures".into()),
        };
        let owned = mode == Selector::Retained;
        let branch = match mode {
            Selector::Tasks => 2,
            Selector::Scoped => 3,
            Selector::Retained => 4,
        };
        let Some(Stmt::If {
            then_block,
            else_block: Some(other),
            ..
        }) = body.stmts.get(branch)
        else {
            return Err(REFUSED.into());
        };
        // A fresh set for each lexical arm permits equal local names in
        // disjoint arms, never replacement of a live capture or root spill.
        let mut root: BTreeSet<&str> = worker
            .params
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        if root.len() != worker.params.len()
            || !straight(&mut root, &body.stmts[..branch])
            || !straight(&mut root.clone(), &then_block.stmts)
            || !straight(&mut root.clone(), &other.stmts)
            || !straight(&mut root, &body.stmts[branch + 1..])
        {
            return Err(REFUSED.into());
        }
        let slots = worker
            .params
            .iter()
            .map(|(_, t)| Self::slot(t))
            .collect::<Option<_>>()
            .ok_or(REFUSED)?;
        let mut sites = Vec::with_capacity(4);
        let ranges = [
            (ResumeRegion::ROOT, 0..branch, 0),
            (
                ResumeRegion::ROOT.arm(branch, true)?,
                0..then_block.stmts.len(),
                1,
            ),
            (
                ResumeRegion::ROOT.arm(branch, false)?,
                0..other.stmts.len(),
                2,
            ),
            (
                ResumeRegion::ROOT,
                branch + 1..body.stmts.len(),
                if mode == Selector::Tasks { 3 } else { 0 },
            ),
        ];
        for ((region, range, slot), unit) in ranges.into_iter().zip(units.iter()) {
            let wait = region
                .source(body)
                .and_then(|b| b.stmts.get(range.start))
                .and_then(Self::await_binding)
                .ok_or(REFUSED)?;
            if wait.id != unit.await_id || worker.params[slot].0 != unit.binding {
                return Err(
                    "a Unit selection must keep each ordered wait on its exact captured operand"
                        .into(),
                );
            }
            Self::push_captured_site(&mut sites, wait, region, range, slot, None)?;
        }
        let [first, yes, no, last] = &mut sites[..] else {
            return Err(REFUSED.into());
        };
        first.edge = ResumeEdge::Select {
            branch,
            on_true: yes.pc,
            on_false: no.pc,
        };
        yes.edge = ResumeEdge::Jump(last.pc);
        no.edge = ResumeEdge::Jump(last.pc);
        let mut plan = Self::finish_regions(p, worker, slots, sites, None, units.into())?;
        // The nominal values are consumed immediately. The only surviving
        // ownership comes from the root, not a clone in either arm.
        let mask = if owned { 7 } else { 1 };
        let profile = match plan.spills.as_slice() {
            [initial] if !owned => initial.ty == Type::Bool,
            [initial, held, outer] if owned => {
                initial.ty == Type::Bool
                    && held.ty == worker.params[3].1
                    && outer.ty == Type::Int(IntTy::I64)
            }
            _ => false,
        };
        if !profile
            || plan
                .spills
                .iter()
                .any(|s| s.mutable || s.region != ResumeRegion::ROOT)
            || plan.sites.iter().enumerate().any(|(i, s)| {
                s.incoming_mask != (if i == 0 { 0 } else { mask })
                    || s.new_spill_mask != (if i == 0 { mask } else { 0 })
                    || s.outgoing_mask != mask
                    || s.writeback_mask != 0
            })
        {
            return Err(REFUSED.into());
        }
        let cached = executable_body(p, worker)
            .map_err(|e| e.to_string())?
            .ok_or(REFUSED)?;
        let fresh = Body::lower(p, body).map_err(|e| e.to_string())?;
        let proof = UnitSelect::inspect(p, worker, &plan, cached, mode).ok_or(REFUSED)?;
        if UnitSelect::inspect(p, worker, &plan, &fresh, mode).as_ref() != Some(&proof) {
            return Err("stale Unit selection body".into());
        }
        plan.unit_select = Some(Box::new(proof));
        Ok(plan)
    }

    /// Compare a newly derived plan, including its ordered arm paths,
    /// against all cached PC identities, boundaries, masks and effects.
    pub(in crate::ir) fn matches_unit_select(&self, p: &CheckedProject, worker: &FnDef) -> bool {
        if let Some(nested) = self.unit_nested.as_deref() {
            return self.unit_select.is_none()
                && self.unit_graph.is_none()
                && nested.matches(p, worker, self);
        }
        if let Some(graph) = self.unit_graph.as_deref() {
            return self.unit_select.is_none() && graph.matches(p, worker, self);
        }
        let Some(proof) = self.unit_select.as_deref() else {
            return false;
        };
        let Ok(units) = self.unit_sites().cloned().collect::<Vec<_>>().try_into() else {
            return false;
        };
        if proof.source == Selector::Scoped
            && !p
                .async_select_scope_for(&worker.key)
                .is_some_and(|s| s.child_key() == worker.key && s.matches_path(p))
        {
            return false;
        }
        proof.traces().all(|t| t.helpers_proved(p))
            && Self::for_unit_select(p, worker, units).is_ok_and(|fresh| &fresh == self)
    }
}

fn straight<'a>(names: &mut BTreeSet<&'a str>, statements: &'a [Stmt]) -> bool {
    statements.iter().all(|s| match s {
        Stmt::Let {
            name,
            mutable: false,
            ty: None,
            ..
        } => names.insert(name.as_str()),
        Stmt::Expr(_) => true,
        _ => false,
    })
}

impl UnitSelect {
    fn traces(&self) -> impl Iterator<Item = &Trace> {
        [
            &self.entry,
            &self.on_true.effects,
            &self.on_false.effects,
            &self.merge,
        ]
        .into_iter()
    }

    fn inspect(
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
        body: &Body,
        mode: Selector,
    ) -> Option<Self> {
        let [first, yes, no, last] = plan.sites.as_slice() else {
            return None;
        };
        let ResumeEdge::Select {
            branch,
            on_true,
            on_false,
        } = first.edge
        else {
            return None;
        };
        let condition = first.condition(body, branch)?;
        let mut entry = Trace::default();
        let (initial, setup) = projection(p, worker, plan, first, body, &mut entry)?;
        let sink = (mode == Selector::Scoped).then(|| worker.params[3].0.as_str());
        let retained = if mode == Selector::Retained {
            let [clone, get] = setup else { return None };
            let (held, copy) = binding(clone)?;
            let (outer, value) = binding(get)?;
            entry.arc(p, copy, "Clone", &worker.params[3].0)?;
            entry.arc(p, value, "Get", held)?;
            Some((held, outer))
        } else {
            None
        };
        if let Some(output) = sink {
            let [notify] = setup else { return None };
            entry.notify(p, eval(notify)?, output, 1)?;
            entry.local(p, condition, &Type::Bool, initial)?;
        } else {
            if retained.is_none() && !setup.is_empty() {
                return None;
            }
            entry.predicate(p, condition, initial, retained.map(|(_, outer)| outer))?;
        }
        let mut check = None;
        let mut arm = |site: &ResumeSite, truth: bool| {
            if site.pc != (if truth { on_true } else { on_false })
                || site.region != ResumeRegion::ROOT.arm(branch, truth).ok()?
                || site.edge != ResumeEdge::Jump(last.pc)
            {
                return None;
            }
            let mut effects = Trace::default();
            let (result, tail) = projection(p, worker, plan, site, body, &mut effects)?;
            if let Some((held, outer)) = retained {
                let [copy, tail @ ..] = tail else { return None };
                let (lexical, clone) = binding(copy)?;
                effects.arc(p, clone, "Clone", held)?;
                let rest = if truth {
                    let [guard, rest @ ..] = tail else {
                        return None;
                    };
                    effects.check_owner(p, eval(guard)?, lexical)?;
                    rest
                } else {
                    tail
                };
                let [valid, equal, print] = rest else {
                    return None;
                };
                effects.check_flag(p, eval(valid)?, result, &mut check)?;
                effects.check_saved(p, eval(equal)?, lexical, outer, &mut check)?;
                effects.print(p, eval(print)?)?;
            } else if let Some(output) = sink {
                let [helper] = tail else { return None };
                effects.notify_arm(p, eval(helper)?, result, output, truth, &mut check)?;
            } else {
                let [valid, print] = tail else { return None };
                effects.check_flag(p, eval(valid)?, result, &mut check)?;
                effects.print(p, eval(print)?)?;
            }
            Some(Arm {
                pc: site.pc,
                region: site.region,
                await_id: site.await_id,
                effects,
            })
        };
        let on_true = arm(yes, true)?;
        let on_false = arm(no, false)?;
        let mut merge = Trace::default();
        let (final_result, tail) = projection(p, worker, plan, last, body, &mut merge)?;
        if let Some((held, outer)) = retained {
            let [same, equal, print] = tail else {
                return None;
            };
            merge.check_same(p, eval(same)?, final_result, initial, &mut check)?;
            merge.check_saved(p, eval(equal)?, held, outer, &mut check)?;
            merge.print(p, eval(print)?)?;
        } else if let Some(output) = sink {
            let [notify] = tail else { return None };
            merge.notify(p, eval(notify)?, output, 3)?;
        } else {
            let [valid, print] = tail else { return None };
            merge.check_flag(p, eval(valid)?, final_result, &mut check)?;
            merge.print(p, eval(print)?)?;
        }
        let select = Self {
            source: mode,
            branch,
            condition: condition.id,
            entry,
            on_true,
            on_false,
            merge,
        };
        let mut ids = BTreeSet::new();
        if !select
            .traces()
            .flat_map(|t| t.ids.iter())
            .all(|id| ids.insert(*id))
        {
            return None;
        }
        Some(select)
    }
}

fn binding(op: &Instruction) -> Option<(&str, &Expr)> {
    let Statement::Bind { name, init } = &op.op else {
        return None;
    };
    Some((name, init))
}
fn eval(op: &Instruction) -> Option<&Expr> {
    let Statement::Evaluate(e) = &op.op else {
        return None;
    };
    Some(e)
}

fn projection<'a>(
    p: &CheckedProject,
    worker: &FnDef,
    plan: &ContinuationPlan,
    site: &ResumeSite,
    body: &'a Body,
    trace: &mut Trace,
) -> Option<(&'a str, &'a [Instruction])> {
    let step = site.instructions(body)?;
    let [_, projected, tail @ ..] = step else {
        return None;
    };
    let (name, matched) = binding(projected)?;
    let unit = plan.unit_site(site.pc)?;
    let proof = UnitAwait::terminal_match(p, worker.module, matched)?;
    if !unit.matches_step(p, worker, step)
        || p.types.get(matched.id as usize) != Some(&Type::Bool)
        || !matches!(p.resolutions.get(unit.subject_id as usize), Some(Res::None))
    {
        return None;
    }
    trace
        .ids
        .extend([unit.await_id, unit.operand, unit.match_id, unit.subject_id]);
    let ready = TaskOutcomeCase::Ready.unit_descriptor(worker.module);
    for arm in proof.arms() {
        let PatternPlan::PayloadCase(case, None) = arm.pattern else {
            return None;
        };
        if !matches!(arm.result.kind,ExprKind::Bool(v) if v==(case==&ready))
            || !matches!(p.resolutions.get(arm.result.id as usize), Some(Res::None))
        {
            return None;
        }
        trace.ids.push(arm.result.id);
    }
    Some((name, tail))
}
