//! Two ordered uses of a private one-slot transport. First it carries a
//! still-independent gate task to the parent. Only after taking that
//! handle can the parent publish its own child and acknowledge this fact.
//! The certificate describes the protocol, never a reusable permit.
mod round;
#[cfg(test)]
mod tests;

use super::handoff::*;
use super::*;
use round::Round;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncSelectScope {
    root: Round,
    taken: Signal,
    sent: Signal,
    child: Start,
    ack: Signal,
    marker: ExprId,
}

impl CheckedProject {
    fn select_scope(&self) -> Option<&AsyncSelectScope> {
        if self.async_ancestor.is_some()
            || self.async_drain.is_some()
            || self.async_failure.is_some()
            || !self.async_scopes.is_empty()
        {
            return None;
        }
        self.async_select_scope.as_deref()
    }

    pub fn async_select_scope_for(&self, key: &str) -> Option<&AsyncSelectScope> {
        let s = self.select_scope()?;
        [s.scope_key(), s.child_key()].contains(&key).then_some(s)
    }

    pub fn async_select_scope_site(&self, id: ExprId) -> Option<&AsyncSelectScope> {
        let s = self.select_scope()?;
        s.sites().contains(&id).then_some(s)
    }
}

impl AsyncSelectScope {
    pub fn scope_key(&self) -> &str {
        &self.root.scope
    }
    pub fn child_key(&self) -> &str {
        &self.child.key
    }
    pub fn targets(&self) -> [ExprId; 3] {
        self.root.waiters.each_ref().map(|w| w.id)
    }
    pub fn gates(&self) -> [ExprId; 3] {
        self.root.waiters.each_ref().map(|w| w.args[2])
    }
    pub fn ready_receives(&self) -> [ExprId; 3] {
        self.root.ready.each_ref().map(|s| s.id)
    }
    pub fn seed(&self) -> ExprId {
        self.root.seed.id
    }
    pub fn seed_operand(&self) -> ExprId {
        self.root.seed_operand
    }
    pub fn launch(&self) -> ExprId {
        self.root.launch
    }
    pub fn worker_ref(&self) -> ExprId {
        self.root.args[0]
    }
    pub fn take_seed(&self) -> ExprId {
        self.taken.id
    }
    pub fn send(&self) -> ExprId {
        self.sent.id
    }
    pub fn receiver(&self) -> ExprId {
        self.sent.channel
    }
    pub fn start(&self) -> ExprId {
        self.child.id
    }
    pub fn ack(&self) -> ExprId {
        self.ack.id
    }
    pub fn ack_receive(&self) -> ExprId {
        self.root.ack.id
    }
    pub fn receive(&self) -> ExprId {
        self.root.observer.id
    }
    pub fn marker(&self) -> ExprId {
        self.marker
    }
    pub fn marker_receive(&self) -> ExprId {
        self.root.marker.id
    }
    pub fn trigger(&self) -> ExprId {
        self.root.trigger.id
    }
    pub fn fire(&self) -> ExprId {
        self.root.fire.id
    }
    pub fn releases(&self) -> [ExprId; 3] {
        self.root.releases.each_ref().map(|s| s.id)
    }

    pub fn matches_delivery(&self, send: ExprId, receiver: ExprId, start: ExprId) -> bool {
        (send, receiver, start) == (self.send(), self.receiver(), self.start())
    }

    fn sites(&self) -> [ExprId; 21] {
        let [a, l, r] = self.targets();
        let [ar, lr, rr] = self.ready_receives();
        let [first, right, left] = self.releases();
        [
            a,
            l,
            r,
            ar,
            lr,
            rr,
            self.seed(),
            self.launch(),
            self.take_seed(),
            self.send(),
            self.start(),
            self.ack(),
            self.ack_receive(),
            self.receive(),
            self.marker(),
            self.marker_receive(),
            self.trigger(),
            self.fire(),
            first,
            right,
            left,
        ]
    }

    // UnitAwait::matches calls back into matches_path, never matches.
    // Validate both directions even if someone retained a stale copy.
    pub fn matches(&self, p: &CheckedProject) -> bool {
        if p.select_scope() != Some(self) {
            return false;
        }
        let Some(plan) = p.continuation(self.child_key()) else {
            return false;
        };
        let Some(worker) = p.functions.get(self.child_key()) else {
            return false;
        };
        plan.is_scoped_select()
            && plan
                .unit_await
                .as_ref()
                .is_some_and(|u| u.matches(p, worker, plan))
    }
    pub(in crate::ir) fn matches_path(&self, p: &CheckedProject) -> bool {
        TYPED_ASYNC_ENABLED
            && p.select_scope() == Some(self)
            && Self::prove(p).as_ref() == Some(self)
    }

    fn prove(p: &CheckedProject) -> Option<Self> {
        let root = Round::prove(p)?;
        let scope = p.functions.get(&root.scope)?;
        let (taken, sent, child, ack) = checked_body(
            p,
            scope,
            false,
            &[Type::Task, Type::Task, transport(), signal_type()],
            |ops| {
                let [take, publish, confirm] = ops else {
                    return None;
                };
                let pipe = &scope.params[2].0;
                let (right, taken) = receive_task(p, take, pipe)?;
                if scope.params.iter().any(|(name, _)| name == right) {
                    return None;
                }
                let (sent, e) = send_task(p, publish, pipe)?;
                let captures = [
                    scope.params[0].clone(),
                    scope.params[1].clone(),
                    (right.into(), Type::Task),
                    scope.params[3].clone(),
                ];
                let child = Start::prove(p, e, &captures)?;
                let send = evaluate(confirm)?;
                let (out, [ten]) = method(p, send, "Send")? else {
                    return None;
                };
                if local_name(p, out, &signal_type())? != scope.params[3].0.as_str()
                    || !matches!(ten.kind, ExprKind::Int(10))
                    || !matches!(p.resolutions.get(ten.id as usize), Some(Res::None))
                    || p.types.get(send.id as usize) != Some(&Type::Void)
                {
                    return None;
                }
                Some((
                    taken,
                    sent,
                    child,
                    Signal {
                        id: send.id,
                        channel: out.id,
                    },
                ))
            },
        )?;
        let plan = p.continuation(&child.key)?;
        if !plan.is_scoped_select() {
            return None;
        }
        let proof = Self {
            root,
            taken,
            sent,
            child,
            ack,
            marker: plan.selection_marker()?,
        };
        let ids = proof.sites();
        if ids.iter().enumerate().any(|(i, id)| ids[..i].contains(id))
            || !exclusive_entries(
                p,
                &[
                    (proof.scope_key(), proof.worker_ref()),
                    (proof.child_key(), proof.start()),
                ],
            )
        {
            return None;
        }
        Some(proof)
    }

    pub(in crate::ir::typed_scope) fn claim(
        p: &mut CheckedProject,
        starts: &mut BTreeMap<ExprId, Span>,
    ) -> Result<(), Vec<Diagnostic>> {
        let Some((key, _)) = p
            .resumable_tasks
            .iter()
            .find(|(_, plan)| plan.is_scoped_select())
        else {
            return Ok(());
        };
        let span = p.functions[key].span;
        let invalid = || {
            vec![Diagnostic::error_code(Some(p.modules[p.entry].source.clone()),span,
            "E_ASYNC_UNPROVEN","a scoped selection needs one exclusive seed, one acknowledged observer and independent gated targets")]
        };
        let proof = Self::prove(p).ok_or_else(invalid)?;
        if proof.child_key() != key
            || starts.len() != 1
            || starts.remove(&proof.start()).is_none()
            || p.async_select_scope.is_some()
        {
            return Err(invalid());
        }
        p.async_select_scope = Some(Box::new(proof));
        Ok(())
    }
}
