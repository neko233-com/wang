//! The same worker has two different owners. A direct root binding does
//! not entitle an ordinary job to start it. The second edge is the only
//! instruction in one private callback, with the third argument replaced
//! by a fresh external task. This certificate is not a runtime permit.
mod root;
#[cfg(test)]
mod tests;
use super::*;
use root::Root;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncScheduled {
    root: Root,
    inherited: Start,
}

impl CheckedProject {
    fn scheduled(&self) -> Option<&AsyncScheduled> {
        if self.async_drain.is_some()
            || self.async_ancestor.is_some()
            || self.async_failure.is_some()
            || self.async_select_scope.is_some()
            || !self.async_scopes.is_empty()
            || self.resumable_tasks.len() != 1
        {
            return None;
        }
        self.async_scheduled.as_deref()
    }

    pub fn async_scheduled_for(&self, key: &str) -> Option<&AsyncScheduled> {
        let s = self.scheduled()?;
        [s.parent_key(), s.child_key()].contains(&key).then_some(s)
    }

    pub fn async_scheduled_site(&self, id: ExprId) -> Option<&AsyncScheduled> {
        let s = self.scheduled()?;
        [s.root_start(), s.launch(), s.child_start()]
            .contains(&id)
            .then_some(s)
    }
}

impl AsyncScheduled {
    pub fn parent_key(&self) -> &str {
        &self.root.parent
    }
    pub fn child_key(&self) -> &str {
        &self.inherited.key
    }
    pub fn worker_ref(&self) -> ExprId {
        self.root.args[0]
    }
    pub fn launch(&self) -> ExprId {
        self.root.launch
    }
    pub fn root_start(&self) -> ExprId {
        self.root.direct.id
    }
    pub fn child_start(&self) -> ExprId {
        self.inherited.id
    }
    pub fn targets(&self) -> [ExprId; 5] {
        self.root.jobs.each_ref().map(|j| j.id)
    }
    pub fn ready_receives(&self) -> [ExprId; 5] {
        self.root.ready.each_ref().map(|s| s.id)
    }

    pub fn matches(&self, p: &CheckedProject) -> bool {
        if p.scheduled() != Some(self) {
            return false;
        }
        let Some(plan) = p.continuation(self.child_key()) else {
            return false;
        };
        let Some(worker) = p.functions.get(self.child_key()) else {
            return false;
        };
        plan.is_scheduled_unit_range()
            && plan
                .unit_await
                .as_ref()
                .is_some_and(|u| u.matches(p, worker, plan))
    }

    // UnitAwait::matches has already checked the worker and will reprove
    // the entire range. Rebuild just its incoming graph here, not matches().
    pub(in crate::ir) fn matches_path(&self, p: &CheckedProject) -> bool {
        TYPED_ASYNC_ENABLED && p.scheduled() == Some(self) && Self::prove(p).as_ref() == Some(self)
    }

    fn prove(p: &CheckedProject) -> Option<Self> {
        let root = Root::prove(p)?;
        let parent = p.functions.get(&root.parent)?;
        let signature = [Type::Task, Type::Task, Type::Task, Type::Task];
        let inherited = checked_body(p, parent, false, &signature, |ops| {
            let [only] = ops else {
                return None;
            };
            Start::prove(p, evaluate(only)?, &parent.params)
        })?;
        if root.direct.key != inherited.key
            || root.direct.id == inherited.id
            || !p.continuation(&inherited.key)?.is_scheduled_unit_range()
            || !exclusive_entries(p, &[(&root.parent, root.args[0])])
        {
            return None;
        }
        let proof = Self { root, inherited };
        // Both allowed occurrences must be ordinary direct calls. A FnRef,
        // window callback, dead helper or extra direct use is never a second
        // way to enter either the child or the root's five gated jobs.
        let worker = p.functions.get(proof.child_key())?;
        let gate = p.functions.get(&proof.root.jobs[0].key)?;
        let permitted = [proof.root_start(), proof.child_start()];
        let refs = proof.root.jobs.each_ref().map(|j| j.args[0]);
        for (i, res) in p.resolutions.iter().enumerate() {
            let id = i as ExprId;
            if p.async_start(id).is_some() && !permitted.contains(&id) {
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
            if module != p.entry {
                continue;
            }
            if (name == &worker.name && !permitted.contains(&id))
                || (name == &gate.name && !refs.contains(&id))
            {
                return None;
            }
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
            .find(|(_, plan)| plan.is_scheduled_unit_range())
        else {
            return Ok(());
        };
        let span = p.functions[key].span;
        let invalid = || {
            vec![Diagnostic::error_code(Some(p.modules[p.entry].source.clone()),span,
            "E_ASYNC_UNPROVEN","a scheduled Unit range needs one direct root binding, a unique ordinary parent and a separate held target")]
        };
        let proof = Self::prove(p).ok_or_else(invalid)?;
        if proof.child_key() != key.as_str()
            || p.resumable_tasks.len() != 1
            || p.async_scheduled.is_some()
            || starts.len() != 1
            || starts.remove(&proof.child_start()).is_none()
        {
            return Err(invalid());
        }
        p.async_scheduled = Some(Box::new(proof));
        Ok(())
    }
}
