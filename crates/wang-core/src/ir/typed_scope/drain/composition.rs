//! A combined root is one closed set of incoming edges, not permission
//! to mix independently admitted workers. Partition by the calls actually
//! resolved in main and the callback bodies, never by slot layouts.
use super::handoff::direct;
use super::*;
use std::collections::BTreeSet;
mod choice;

#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Prefix {
    mode: String,
    calls: [ExprId; 3],
    arguments: [ExprId; 3],
    pub(super) failure: (String, ExprId),
    pub(super) ancestor: (String, ExprId),
    marker: ExprId,
}

impl Prefix {
    pub(super) fn read(p: &CheckedProject, ops: &[Instruction]) -> Option<Self> {
        let [one, two, three, pair, own, tail @ ..] = ops else {
            return None;
        };
        // The ordinary drain remains the terminal region. In particular
        // there can be no call or join after releasing its target.
        if tail.len() != 11 || !literal_print(p, &tail[9]) {
            return None;
        }
        let marker = evaluate(&tail[9])?.id;
        let mode_call = |op, n| {
            let (key, call) = direct(p, op, Some(n))?;
            let ExprKind::Call { args, .. } = &evaluate(op)?.kind else {
                return None;
            };
            Some((key, call, args.first()?.id))
        };
        let (mode, a, x) = mode_call(one, 0)?;
        let (second, b, y) = mode_call(two, 1)?;
        let (third, c, z) = mode_call(three, 2)?;
        let failure = direct(p, pair, None)?;
        let ancestor = direct(p, own, None)?;
        (mode == second
            && mode == third
            && distinct([&mode, &failure.0, &ancestor.0])
            && distinct([a, b, c, x, y, z, failure.1, ancestor.1, marker]))
        .then_some(Self {
            mode,
            calls: [a, b, c],
            arguments: [x, y, z],
            failure,
            ancestor,
            marker,
        })
    }
}

fn distinct<T: Ord>(xs: impl IntoIterator<Item = T>) -> bool {
    let mut seen = BTreeSet::new();
    xs.into_iter().all(|x| seen.insert(x))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Composition {
    prefix: Prefix,
    choice: choice::Choice,
    owner: Delivery,
    effect: [ExprId; 4],
}

pub(super) fn admission(
    p: &CheckedProject,
    ops: &[Instruction],
) -> Option<(Admission, Option<Box<Composition>>)> {
    if let Some(root) = Admission::prove(p, ops) {
        return Some((root, None));
    }
    let prefix = Prefix::read(p, ops)?;
    let root = Admission::prove(p, &ops[5..])?;
    let choice = choice::Choice::prove(p, &prefix.mode)?;
    let (owner, effect) = choice.owner_delivery(p)?;
    Some((
        root,
        Some(Box::new(Composition {
            prefix,
            choice,
            owner,
            effect,
        })),
    ))
}

/// Before continuation construction there is no delivery proof. Leave
/// exactly the independent retained-owner start for the ordinary C2 pass.
pub(super) fn ancestor_obligations(
    p: &CheckedProject,
    starts: &BTreeMap<ExprId, Span>,
    id: ExprId,
) -> bool {
    let Some(main) = p.main_key().and_then(|key| p.functions.get(&key)) else {
        return false;
    };
    checked_body(p, main, false, &[], |ops| {
        if let [only] = ops {
            direct(p, only, None)?;
            return Some(starts.len() == 1);
        }
        let prefix = Prefix::read(p, ops)?;
        let child = choice::Choice::prove(p, &prefix.mode)?.child;
        Some(starts.len() == 2 && id != child.id && starts.contains_key(&child.id))
    }) == Some(true)
}

impl Composition {
    fn binds(&self, f: &AsyncFailure, a: &AsyncAncestor) -> bool {
        self.prefix.failure.0 == f.driver_key()
            && self.prefix.failure.1 == f.driver_call()
            && self.prefix.ancestor.0 == a.driver_key()
            && self.prefix.ancestor.1 == a.driver_call()
    }

    fn roles(&self, d: &AsyncDrain, f: &AsyncFailure, a: &AsyncAncestor) -> bool {
        self.binds(f, a)
            && distinct([
                self.prefix.mode.as_str(),
                self.choice.parent.as_str(),
                self.choice.child.key.as_str(),
                f.driver_key(),
                f.scope_key(),
                f.parent_key(),
                f.leaf_key(),
                f.sibling_key(),
                a.driver_key(),
                a.scope_key(),
                a.child_key(),
                d.scope_key(),
                d.parent_key(),
                d.leaf_key(),
            ])
            && distinct(
                self.prefix
                    .calls
                    .into_iter()
                    .chain(self.prefix.arguments)
                    .chain([self.prefix.marker, f.driver_call(), a.driver_call()])
                    .chain(self.choice.sites())
                    .chain([
                        self.owner.site.await_id,
                        self.owner.site.match_id,
                        self.owner.guard,
                    ])
                    .chain(self.effect)
                    .chain(f.sites())
                    .chain([f.worker_ref(), f.sibling_ref(), f.await_id(), f.operand()])
                    .chain(a.sites())
                    .chain([a.worker_ref(), a.await_id(), a.operand()])
                    .chain([
                        d.target_launch(),
                        d.ready_receive(),
                        d.launch(),
                        d.worker_ref(),
                        d.parent_start(),
                        d.leaf_start(),
                        d.announce(),
                        d.receive(),
                        d.await_id(),
                        d.operand(),
                        d.leaf_delivery.site.await_id,
                        d.root.release.id,
                    ]),
            )
    }
}

pub(super) fn assemble(
    p: &CheckedProject,
    starts: &BTreeMap<ExprId, Span>,
    roles: &[&String],
) -> Option<(AsyncDrain, AsyncFailure)> {
    if starts.len() != 4 || roles.len() != 4 {
        return None;
    }
    let a = p.async_ancestor.as_deref()?;
    let d = AsyncDrain::prove(p)?;
    let f = AsyncFailure::prove(p)?;
    let c = d.composition.as_deref()?;
    let expected = [d.parent_key(), d.leaf_key(), f.parent_key(), f.leaf_key()];
    (c.roles(&d, &f, a)
        && a.source_matches(p)
        && [
            d.parent_start(),
            d.leaf_start(),
            f.parent_start(),
            f.leaf_start(),
        ]
        .iter()
        .all(|id| starts.contains_key(id))
        && roles.iter().all(|key| expected.contains(&key.as_str())))
    .then_some((d, f))
}

impl CheckedProject {
    // Used from UnitAwait::matches, so never recurse into a plan check here.
    pub(super) fn protocols_agree(&self) -> bool {
        match (
            self.async_drain.as_deref(),
            self.async_failure.as_deref(),
            self.async_ancestor.as_deref(),
        ) {
            // The seed/ACK root owns a different private main. Do not let
            // a stale selection witness coexist with the combined graph
            // even when all the original calls and layouts still match.
            (Some(d), Some(f), Some(a)) => {
                self.async_select_scope.is_none()
                    && d.composition.as_ref().is_some_and(|c| c.binds(f, a))
            }
            (Some(d), None, None) => d.composition.is_none(),
            (None, None, _) | (None, Some(_), None) => true,
            _ => false,
        }
    }

    pub(in crate::ir::typed_scope) fn composition_matches(&self) -> bool {
        if !self.protocols_agree() {
            return false;
        }
        let (Some(d), Some(f), Some(a)) = (
            self.async_drain.as_deref(),
            self.async_failure.as_deref(),
            self.async_ancestor.as_deref(),
        ) else {
            // A stripped combined certificate must not downgrade to a
            // standalone observer just because one driver survived.
            if self.async_failure.is_none() && self.async_ancestor.is_none() {
                return true;
            }
            return self
                .main_key()
                .and_then(|key| self.functions.get(&key))
                .and_then(|f| f.body.as_ref())
                .is_some_and(|b| b.stmts.len() == 1);
        };
        let Some(c) = d.composition.as_deref() else {
            return false;
        };
        c.roles(d, f, a)
            && AsyncDrain::prove(self).as_ref() == Some(d)
            && AsyncFailure::prove(self).as_ref() == Some(f)
            && a.source_matches(self)
            && [
                d.parent_key(),
                d.leaf_key(),
                f.parent_key(),
                f.leaf_key(),
                a.child_key(),
                c.choice.child.key.as_str(),
            ]
            .into_iter()
            .all(|key| {
                let (Some(plan), Some(worker)) = (self.continuation(key), self.functions.get(key))
                else {
                    return false;
                };
                plan.unit_await
                    .as_ref()
                    .is_some_and(|site| site.matches(self, worker, plan))
            })
    }

    /// At this point both the lexical start scan and the complete incoming
    /// reference scan have finished. No unclaimed starts or callers remain.
    pub(crate) fn complete_scope_entries(
        &self,
        starts: usize,
        drivers: &BTreeMap<String, BTreeSet<ExprId>>,
    ) -> bool {
        if !self.protocols_agree() {
            return false;
        }
        let Some(d) = self.async_drain.as_deref() else {
            return self.composition_matches();
        };
        let Some(c) = d.composition.as_deref() else {
            return true;
        };
        let Some(scope) = self.async_scope_parent(&c.choice.parent) else {
            return false;
        };
        let head = &c.prefix;
        starts == 6
            && self.resumable_tasks.len() == 6
            && self.async_scopes.len() == 1
            && drivers.len() == 3
            && drivers.get(&head.mode) == Some(&BTreeSet::from(head.calls))
            && drivers.get(&head.failure.0) == Some(&BTreeSet::from([head.failure.1]))
            && drivers.get(&head.ancestor.0) == Some(&BTreeSet::from([head.ancestor.1]))
            && scope.start_id() == c.choice.child.id
            && scope.child_key() == c.choice.child.key
            && scope.entry == c.choice.entry
            && scope.send == c.choice.send.id
            && scope.matches(self)
            && d.matches(self)
    }
}
