//! Two successive (not nested) selections. The first merge is the second
//! decision. Slot zero can be observed four times, always with a fresh site.
#[cfg(test)]
mod tests;
use super::*;

const DENIED: &str = "expected two ordered root selections with immediate shared waits, certified effects and lexical owners";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ir::resumable) struct UnitGraph {
    choices: [Decision; 2],
    fence: Option<Trace>,
    finish: Trace,
    messages: Vec<(ExprId, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Decision {
    branch: usize,
    condition: ExprId,
    entry: Trace,
    on_true: Arm,
    on_false: Arm,
}

impl ContinuationPlan {
    pub(crate) fn for_unit_graph(
        p: &CheckedProject,
        worker: &FnDef,
        units: Vec<UnitAwait>,
    ) -> Result<Self, String> {
        let body = worker.body.as_ref().ok_or(DENIED)?;
        let owned = match worker.params.as_slice() {
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Task)]
                if units.len() == 7 =>
            {
                false
            }
            [(_, Type::Task), (_, Type::Task), (_, Type::Task), (_, Type::Arc(t))]
                if units.len() == 8 && **t == Type::Int(IntTy::I64) =>
            {
                true
            }
            _ => return Err(DENIED.into()),
        };
        let slots = worker
            .params
            .iter()
            .map(|(_, ty)| Self::slot(ty))
            .collect::<Option<Vec<_>>>()
            .ok_or(DENIED)?;
        let root = ResumeRegion::ROOT;
        let mut names: BTreeSet<_> = worker
            .params
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();
        if names.len() != worker.params.len() {
            return Err(DENIED.into());
        }
        let branches = if owned { [4, 9] } else { [2, 5] };
        let mut sites = Vec::with_capacity(units.len());
        let mut capture =
            |region: ResumeRegion, range: Range<usize>, slot: usize| -> Result<(), String> {
                let block = region.source(body).ok_or(DENIED)?;
                let wait = block
                    .stmts
                    .get(range.start)
                    .and_then(Self::await_binding)
                    .ok_or(DENIED)?;
                let unit = units.get(sites.len()).ok_or(DENIED)?;
                if unit.await_id != wait.id || unit.binding != worker.params[slot].0 {
                    return Err(DENIED.into());
                }
                Self::push_captured_site(&mut sites, wait, region, range, slot, None)?;
                Ok(())
            };
        let mut start = 0;
        for branch in branches {
            let group = start..branch;
            if !straight(&mut names, body.stmts.get(group.clone()).ok_or(DENIED)?) {
                return Err(DENIED.into());
            }
            capture(root, group, 0)?;
            for (truth, slot) in [(true, 1), (false, 2)] {
                let region = root.arm(branch, truth)?;
                let arm = region.source(body).ok_or(DENIED)?;
                if !straight(&mut names.clone(), &arm.stmts) {
                    return Err(DENIED.into());
                }
                capture(region, 0..arm.stmts.len(), slot)?;
            }
            start = branch + 1;
        }
        if !straight(&mut names, body.stmts.get(start..).ok_or(DENIED)?) {
            return Err(DENIED.into());
        }
        if owned {
            capture(root, start..start + 2, 0)?;
            start += 2;
        }
        capture(root, start..body.stmts.len(), if owned { 0 } else { 3 })?;

        let [a, yes_a, no_a, b, yes_b, no_b, merge, rest @ ..] = &mut sites[..] else {
            return Err(DENIED.into());
        };
        for (source, branch, yes, no, next) in [
            (a, branches[0], yes_a, no_a, b.pc),
            (b, branches[1], yes_b, no_b, merge.pc),
        ] {
            source.edge = ResumeEdge::Select {
                branch,
                on_true: yes.pc,
                on_false: no.pc,
            };
            yes.edge = ResumeEdge::Jump(next);
            no.edge = ResumeEdge::Jump(next);
        }
        if let [last] = rest {
            merge.edge = ResumeEdge::Jump(last.pc)
        }
        let mut plan = Self::finish_regions(p, worker, slots, sites, None, units)?;
        // These are initialized *root* prefixes, not lexical temporaries.
        // In particular the second retained clone is not committed on the
        // throwing path of the second condition.
        let retained_types = [
            Type::Bool,
            worker.params[3].1.clone(),
            Type::Int(IntTy::I64),
            Type::Bool,
            worker.params[3].1.clone(),
            Type::Int(IntTy::I64),
            Type::Bool,
        ];
        let (types, new): (&[Type], &[i64]) = if owned {
            (&retained_types, &[7, 0, 0, 56, 0, 0, 64, 0])
        } else {
            (&[Type::Bool, Type::Bool], &[1, 0, 0, 2, 0, 0, 0])
        };
        if plan.spills.len() != types.len()
            || plan
                .spills
                .iter()
                .zip(types)
                .any(|(s, t)| s.region != root || s.mutable || &s.ty != t)
        {
            return Err(DENIED.into());
        }
        let mut live = 0;
        for (site, &added) in plan.sites.iter().zip(new) {
            if site.incoming_mask != live
                || site.new_spill_mask != added
                || site.writeback_mask != 0
                || site.outgoing_mask != (live | added)
            {
                return Err(DENIED.into());
            }
            live |= added;
        }
        let checked = executable_body(p, worker)
            .map_err(|e| e.to_string())?
            .ok_or(DENIED)?;
        let proof = UnitGraph::inspect(p, worker, &plan, checked, owned).ok_or(DENIED)?;
        let fresh = Body::lower(p, body).map_err(|e| e.to_string())?;
        if UnitGraph::inspect(p, worker, &plan, &fresh, owned).as_ref() != Some(&proof) {
            return Err("stale ordered Unit graph".into());
        }
        plan.unit_graph = Some(Box::new(proof));
        Ok(plan)
    }
}

fn collect_messages(body: &Body, out: &mut Vec<(ExprId, String)>) -> Option<()> {
    for step in &body.instructions[..] {
        match &step.op {
            Statement::Branch {
                if_true, if_false, ..
            } => {
                collect_messages(if_true, out)?;
                if let Some(arm) = if_false {
                    collect_messages(arm, out)?;
                }
            }
            Statement::Evaluate(Expr {
                kind: ExprKind::Call { args, .. },
                ..
            }) => {
                for arg in args {
                    if let ExprKind::Str(parts) = &arg.kind {
                        let mut text = String::new();
                        for part in parts {
                            let StrSeg::Text(value) = part else {
                                return None;
                            };
                            text.push_str(value);
                        }
                        out.push((arg.id, text));
                    }
                }
            }
            _ => {}
        }
    }
    Some(())
}

pub(super) fn checked_messages<'a>(
    p: &CheckedProject,
    body: &Body,
    traces: impl IntoIterator<Item = &'a Trace>,
) -> Option<Vec<(ExprId, String)>> {
    let mut messages = Vec::new();
    collect_messages(body, &mut messages)?;
    let mut ids = BTreeSet::new();
    let mut helpers = BTreeSet::new();
    for trace in traces {
        if !trace.ids.iter().all(|id| ids.insert(*id)) {
            return None;
        }
        helpers.extend(trace.helper_keys());
    }
    for key in helpers {
        let f = p.functions.get(key)?;
        let start = messages.len();
        collect_messages(executable_body(p, f).ok()??, &mut messages)?;
        let fresh = Body::lower(p, f.body.as_ref()?).ok()?;
        let mut source = Vec::new();
        collect_messages(&fresh, &mut source)?;
        if messages[start..] != source[..] {
            return None;
        }
    }
    Some(messages)
}

impl UnitGraph {
    fn traces(&self) -> impl Iterator<Item = &Trace> {
        self.choices
            .iter()
            .flat_map(|d| [&d.entry, &d.on_true.effects, &d.on_false.effects])
            .chain(self.fence.iter())
            .chain(std::iter::once(&self.finish))
    }

    pub(super) fn matches(
        &self,
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
    ) -> bool {
        self.traces().all(|t| t.helpers_proved(p))
            && ContinuationPlan::for_unit_graph(p, worker, plan.unit_sites().cloned().collect())
                .is_ok_and(|fresh| &fresh == plan)
    }

    fn inspect(
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
        body: &Body,
        owned: bool,
    ) -> Option<Self> {
        let [first, l1, r1, second, l2, r2, merge, end @ ..] = plan.sites.as_slice() else {
            return None;
        };
        let mut initial = Trace::default();
        let mut next = Trace::default();
        let (a, before) = projection(p, worker, plan, first, body, &mut initial)?;
        let (b, after) = projection(p, worker, plan, second, body, &mut next)?;
        let retained = if owned {
            let ([held, value], [another, subtotal]) = (before, after) else {
                return None;
            };
            let (held, copy) = binding(held)?;
            let (value, read) = binding(value)?;
            let (another, second_copy) = binding(another)?;
            let (subtotal, total) = binding(subtotal)?;
            initial.arc(p, copy, "Clone", &worker.params[3].0)?;
            initial.arc(p, read, "Get", held)?;
            next.arc(p, second_copy, "Clone", &worker.params[3].0)?;
            next.sum(p, total, held, another)?;
            Some((held, value, another, subtotal))
        } else {
            if !before.is_empty() || !after.is_empty() {
                return None;
            }
            None
        };
        let mut check = None;
        let mut predicate = None;
        let mut decision = |site: &ResumeSite,
                            yes: &ResumeSite,
                            no: &ResumeSite,
                            join: &ResumeSite,
                            mut entry: Trace,
                            flag: &str,
                            later: bool| {
            let ResumeEdge::Select {
                branch,
                on_true,
                on_false,
            } = site.edge
            else {
                return None;
            };
            let condition = site.condition(body, branch)?;
            let key = entry.serial_choice(
                p,
                condition,
                flag,
                retained.map(|(_, value, _, _)| value),
                later,
            )?;
            if let Some(previous) = &predicate {
                // One guarded predicate with different marker arguments, or
                // two distinct literal-observer predicates in the gated form.
                if (previous == &key) != owned {
                    return None;
                }
            }
            predicate = Some(key);
            let mut arm = |s: &ResumeSite, truth: bool| {
                if s.pc != (if truth { on_true } else { on_false })
                    || s.region != ResumeRegion::ROOT.arm(branch, truth).ok()?
                    || s.edge != ResumeEdge::Jump(join.pc)
                {
                    return None;
                }
                let mut effects = Trace::default();
                let (selected, tail) = projection(p, worker, plan, s, body, &mut effects)?;
                if let Some((held, value, another, _)) = retained {
                    let [new, verify, output] = tail else {
                        return None;
                    };
                    let (local, copy) = binding(new)?;
                    effects.arc(p, copy, "Clone", if later { another } else { held })?;
                    effects.check_arm_value(
                        p,
                        eval(verify)?,
                        selected,
                        local,
                        value,
                        &mut check,
                    )?;
                    let marker = match (later, truth) {
                        (false, true) => 11,
                        (false, false) => 12,
                        (true, true) => 21,
                        (true, false) => 22,
                    };
                    effects.print_marker(p, eval(output)?, marker)?;
                } else {
                    let [verify, print] = tail else { return None };
                    effects.check_flag(p, eval(verify)?, selected, &mut check)?;
                    effects.print(p, eval(print)?)?;
                }
                Some(Arm {
                    pc: s.pc,
                    region: s.region,
                    await_id: s.await_id,
                    effects,
                })
            };
            Some(Decision {
                branch,
                condition: condition.id,
                entry,
                on_true: arm(yes, true)?,
                on_false: arm(no, false)?,
            })
        };
        let choices = [
            decision(first, l1, r1, second, initial, a, false)?,
            decision(second, l2, r2, merge, next, b, true)?,
        ];
        let mut finish = Trace::default();
        let fence = if let Some((held, _, another, subtotal)) = retained {
            let [last] = end else { return None };
            let mut gate = Trace::default();
            let (c, []) = projection(p, worker, plan, merge, body, &mut gate)? else {
                return None;
            };
            let (d, [same, sum, output]) = projection(p, worker, plan, last, body, &mut finish)?
            else {
                return None;
            };
            finish.check_deliveries(p, eval(same)?, [a, b, c, d], &mut check)?;
            finish.check_total(p, eval(sum)?, subtotal, held, another, &mut check)?;
            finish.print_local(p, eval(output)?, subtotal)?;
            Some(gate)
        } else {
            if !end.is_empty() {
                return None;
            }
            let (c, [verify, print]) = projection(p, worker, plan, merge, body, &mut finish)?
            else {
                return None;
            };
            finish.check_flag(p, eval(verify)?, c, &mut check)?;
            finish.print(p, eval(print)?)?;
            None
        };
        let mut proof = Self {
            choices,
            fence,
            finish,
            messages: Vec::new(),
        };
        // The workers print their milestones as literals. Compare content
        // as well as expression IDs, without requiring any particular words.
        let messages = checked_messages(p, body, proof.traces())?;
        proof.messages = messages;
        Some(proof)
    }
}
