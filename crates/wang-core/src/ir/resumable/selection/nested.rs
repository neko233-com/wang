//! One selection inside the true arm of another. Both joins are immediate,
//! at *different* lexical depths. A serial graph cannot authenticate this.
mod locals;

use super::*;
use crate::types::FloatTy;
use locals::Catalogue;

const DENIED: &str = "expected two ordered lexical Unit selections with scoped scalar spills and immediate inner and outer convergence";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ir::resumable) struct NestedGraph {
    choices: [(ResumeRegion, ExprId, ResumeEdge); 2],
    locals: Catalogue,
    traces: Vec<Trace>,
    messages: Vec<(ExprId, String)>,
}

impl ContinuationPlan {
    /// The source checker supplies the nominal projection; revalidation
    /// supplies the stored site, whose IDs must independently match both
    /// the executable and freshly lowered source at the same path.
    pub(crate) fn for_unit_nested(
        p: &CheckedProject,
        worker: &FnDef,
        mut pair: impl FnMut(&[Stmt]) -> Result<UnitAwait, String>,
    ) -> Result<Self, String> {
        let body = worker.body.as_ref().ok_or(DENIED)?;
        let owned = match worker.params.as_slice() {
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Task)] => false,
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Arc(t))]
                if **t == Type::Int(IntTy::I64) =>
            {
                true
            }
            _ => return Err(DENIED.into()),
        };
        let slots = worker
            .params
            .iter()
            .map(|(_, t)| Self::slot(t))
            .collect::<Option<Vec<_>>>()
            .ok_or(DENIED)?;
        let (outer, inner) = if owned { (4, 4) } else { (2, 3) };
        let root = ResumeRegion::ROOT;
        let chosen = root.arm(outer, true)?;
        let skipped = root.arm(outer, false)?;
        let yes = chosen.arm(inner, true)?;
        let no = chosen.arm(inner, false)?;
        let mut units = Vec::new();
        let mut sites = Vec::new();
        let mut push = |region: ResumeRegion,
                        start: usize,
                        end: Option<usize>,
                        slot: usize|
         -> Result<(), String> {
            let stmts = &region.source(body).ok_or(DENIED)?.stmts;
            let range = start..end.unwrap_or(stmts.len());
            let step = stmts.get(range.clone()).ok_or(DENIED)?;
            if !step.iter().all(|s| {
                matches!(
                    s,
                    Stmt::Let {
                        mutable: false,
                        ty: None,
                        ..
                    } | Stmt::Expr(_)
                )
            }) {
                return Err(DENIED.into());
            }
            let wait = step.first().and_then(Self::await_binding).ok_or(DENIED)?;
            let unit = pair(step)?;
            if unit.await_id != wait.id || unit.binding != worker.params[slot].0 {
                return Err(DENIED.into());
            }
            Self::push_captured_site(&mut sites, wait, region, range, slot, None)?;
            units.push(unit);
            Ok(())
        };
        push(root, 0, Some(outer), 0)?;
        push(chosen, 0, Some(inner), 1)?;
        push(yes, 0, None, 2)?;
        push(no, 0, None, 0)?;
        push(chosen, inner + 1, None, if owned { 2 } else { 3 })?;
        push(skipped, 0, None, 2)?;
        if owned {
            push(root, outer + 1, Some(outer + 3), 0)?;
            push(root, outer + 3, None, 0)?;
        } else {
            push(root, outer + 1, None, 0)?;
        }
        let [a, b, yes, no, inner_join, fallback, outer_join, rest @ ..] = &mut sites[..] else {
            return Err(DENIED.into());
        };
        a.edge = ResumeEdge::Select {
            branch: outer,
            on_true: b.pc,
            on_false: fallback.pc,
        };
        b.edge = ResumeEdge::Select {
            branch: inner,
            on_true: yes.pc,
            on_false: no.pc,
        };
        yes.edge = ResumeEdge::Jump(inner_join.pc);
        no.edge = ResumeEdge::Jump(inner_join.pc);
        inner_join.edge = ResumeEdge::Jump(outer_join.pc);
        fallback.edge = ResumeEdge::Jump(outer_join.pc);
        if let [last] = rest {
            outer_join.edge = ResumeEdge::Jump(last.pc);
        }
        let mut plan = Self::finish_regions(p, worker, slots, sites, None, units)?;
        if !NestedGraph::profile(&plan, owned, chosen) {
            return Err(DENIED.into());
        }
        let checked = executable_body(p, worker)
            .map_err(|e| e.to_string())?
            .ok_or(DENIED)?;
        let proof = NestedGraph::inspect(p, worker, &plan, checked, owned).ok_or(DENIED)?;
        let fresh = Body::lower(p, body).map_err(|e| e.to_string())?;
        if NestedGraph::inspect(p, worker, &plan, &fresh, owned).as_ref() != Some(&proof) {
            return Err("stale nested Unit graph".into());
        }
        plan.unit_nested = Some(Box::new(proof));
        Ok(plan)
    }
}

impl NestedGraph {
    pub(super) fn matches(
        &self,
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
    ) -> bool {
        let mut projections = plan.unit_sites().cloned();
        self.traces.iter().all(|t| t.helpers_proved(p))
            && ContinuationPlan::for_unit_nested(p, worker, |_| {
                projections.next().ok_or_else(|| DENIED.to_owned())
            })
            .is_ok_and(|fresh| &fresh == plan)
    }

    fn profile(plan: &ContinuationPlan, owned: bool, chosen: ResumeRegion) -> bool {
        use Type::{Bool, Float, Int};
        let root = ResumeRegion::ROOT;
        let wide = Int(IntTy::I64);
        // PC5 leaves the true arm. The old scalar slots are retired, not
        // overwritten: the final root flag is bit six, never bit three.
        let retained = [
            (root, Bool),
            (root, Type::Arc(Box::new(wide.clone()))),
            (root, wide.clone()),
            (chosen, Bool),
            (chosen, wide),
            (chosen, Float(FloatTy::F64)),
            (root, Bool),
        ];
        let gated = [(root, Bool), (chosen, Bool), (chosen, Int(IntTy::I32))];
        let (slots, masks): (&[(ResumeRegion, Type)], &[(i64, i64, i64)]) = if owned {
            (
                &retained,
                &[
                    (0, 7, 7),
                    (7, 56, 63),
                    (63, 0, 63),
                    (63, 0, 63),
                    (63, 0, 7),
                    (7, 0, 7),
                    (7, 64, 71),
                    (71, 0, 71),
                ],
            )
        } else {
            (
                &gated,
                &[
                    (0, 1, 1),
                    (1, 6, 7),
                    (7, 0, 7),
                    (7, 0, 7),
                    (7, 0, 1),
                    (1, 0, 1),
                    (1, 0, 1),
                ],
            )
        };
        plan.spills.len() == slots.len()
            && plan
                .spills
                .iter()
                .zip(slots)
                .all(|(s, (r, t))| s.region == *r && !s.mutable && &s.ty == t)
            && plan.sites.len() == masks.len()
            && plan.sites.iter().zip(masks).all(|(s, &m)| {
                s.writeback_mask == 0 && (s.incoming_mask, s.new_spill_mask, s.outgoing_mask) == m
            })
    }

    fn inspect(
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
        body: &Body,
        owned: bool,
    ) -> Option<Self> {
        // Every region has a terminal step. A stale cache cannot hide an
        // extra instruction outside the range of that final step.
        for s in &plan.sites {
            if !matches!(s.edge, ResumeEdge::Select { .. })
                && s.region.lowered(body)?.instructions.len()
                    != s.region.source(worker.body.as_ref()?)?.stmts.len()
            {
                return None;
            }
        }
        let condition = |s: &ResumeSite| {
            let ResumeEdge::Select { branch, .. } = s.edge else {
                return None;
            };
            s.condition(body, branch)
        };
        let first = &plan.sites[0];
        let second = &plan.sites[1];
        let outer = condition(first)?;
        let inner = condition(second)?;
        let choices = [
            (first.region, outer.id, first.edge),
            (second.region, inner.id, second.edge),
        ];
        let mut traces = vec![Trace::default(); plan.sites.len()];
        let steps = plan
            .sites
            .iter()
            .zip(&mut traces)
            .map(|(s, t)| projection(p, worker, plan, s, body, t))
            .collect::<Option<Vec<_>>>()?;
        let [a, b, yes, no, merge, fallback, exit, rest @ ..] = &mut traces[..] else {
            return None;
        };
        let mut check = None;
        match (&steps[..], rest) {
            (
                [(initial, [held, value]), (middle, [shadow, scale]), (y, y_tail), (n, n_tail), (joined, j_tail), (f, f_tail), (before, []), (after, [verify, output])],
                [last],
            ) if owned => {
                let (held, copy) = binding(held)?;
                let (value, get) = binding(value)?;
                let (shadow, add) = binding(shadow)?;
                let (scale, constant) = binding(scale)?;
                if value != shadow {
                    return None;
                }
                a.arc(p, copy, "Clone", &worker.params[3].0)?;
                a.arc(p, get, "Get", held)?;
                let decide = a.nested_choice(p, outer, initial, Some(value), false)?;
                b.nested_pair(p, add, value, constant)?;
                if b.nested_choice(p, inner, middle, Some(held), true)? != decide {
                    return None;
                }
                let live = [held, value, scale];
                yes.nested_arm(p, y, y_tail, live, true, &mut check)?;
                no.nested_arm(p, n, n_tail, live, false, &mut check)?;
                merge.nested_merge(p, joined, j_tail, live, &mut check)?;
                fallback.nested_fallback(p, f, f_tail, held, &mut check)?;
                last.nested_final(
                    p,
                    eval(verify)?,
                    [initial, before, after],
                    held,
                    value,
                    &mut check,
                )?;
                last.print_local(p, eval(output)?, value)?;
            }
            (
                [(initial, []), (middle, [local]), (y, [verify, message]), (_, [bad_inner]), (joined, [same]), (_, [bad_outer]), (final_flag, [done, output])],
                [],
            ) if !owned => {
                let (local, number) = binding(local)?;
                let decide = a.nested_choice(p, outer, initial, None, false)?;
                b.nested_local(p, number)?;
                if b.nested_choice(p, inner, middle, None, true)? != decide {
                    return None;
                }
                yes.check_local(p, eval(verify)?, y, local, &mut check)?;
                yes.print(p, eval(message)?)?;
                no.nested_panic(p, eval(bad_inner)?)?;
                merge.check_local(p, eval(same)?, joined, local, &mut check)?;
                fallback.nested_panic(p, eval(bad_outer)?)?;
                exit.check_flag(p, eval(done)?, final_flag, &mut check)?;
                exit.print(p, eval(output)?)?;
            }
            _ => return None,
        }
        let locals = Catalogue::inspect(p, worker, plan, body, owned)?;
        let messages = graph::checked_messages(p, body, &traces)?;
        Some(Self {
            choices,
            locals,
            traces,
            messages,
        })
    }
}
