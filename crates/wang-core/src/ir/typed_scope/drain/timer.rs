//! A single Task parameter does not grant admission. The observer must
//! borrow an exact timer created by a checked lexical root window.
mod root;
#[cfg(test)]
mod tests;
use super::*;
use crate::ir::{resumable::TimerStep, Inputs};
use root::Window;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncTimerObserver {
    worker: String,
    step: TimerStep,
    windows: Vec<Window>,
}

type Observers = BTreeMap<String, AsyncTimerObserver>;

impl CheckedProject {
    pub fn async_timer_observer_for(&self, key: &str) -> Option<&AsyncTimerObserver> {
        self.async_timer_observers
            .get(key)
            .filter(|t| t.worker_key() == key)
    }
    pub fn async_timer_observer_site(&self, start: ExprId) -> Option<&AsyncTimerObserver> {
        self.async_timer_observers
            .values()
            .find(|t| t.window(start).is_some())
    }
    pub fn async_timer_observer_producer(&self, id: ExprId) -> Option<&AsyncTimerObserver> {
        self.async_timer_observers
            .values()
            .find(|t| t.start_for_producer(id).is_some())
    }
}

impl AsyncTimerObserver {
    pub fn worker_key(&self) -> &str {
        &self.worker
    }
    pub fn expected(&self) -> TaskOutcomeCase {
        self.step.expected
    }
    fn window(&self, id: ExprId) -> Option<&Window> {
        self.windows.iter().find(|w| w.start.id == id)
    }
    pub fn producer(&self, start: ExprId) -> Option<ExprId> {
        Some(self.window(start)?.producer)
    }
    pub fn operand(&self, start: ExprId) -> Option<ExprId> {
        self.window(start)?.start.args.first().copied()
    }
    pub fn discarded(&self, start: ExprId) -> bool {
        self.window(start).is_some_and(|w| w.discarded)
    }
    pub fn start_for_producer(&self, id: ExprId) -> Option<ExprId> {
        Some(self.windows.iter().find(|w| w.producer == id)?.start.id)
    }

    pub fn matches(&self, p: &CheckedProject) -> bool {
        if p.async_timer_observer_for(&self.worker) != Some(self) {
            return false;
        }
        let Some(f) = p.functions.get(&self.worker) else {
            return false;
        };
        let Some(plan) = p.continuation(&self.worker) else {
            return false;
        };
        plan.requires_nested_drain()
            && plan
                .unit_await
                .as_ref()
                .is_some_and(|u| u.matches(p, f, plan))
    }

    // Called by UnitAwait::matches; rebuild all linked roots, never call
    // that method again while proving the lexical origin.
    pub(in crate::ir) fn matches_path(&self, p: &CheckedProject) -> bool {
        TYPED_ASYNC_ENABLED
            && self.step.helpers_proved(p)
            && p.async_timer_observer_for(&self.worker) == Some(self)
            && p.async_scopes.is_empty()
            && p.async_scheduled.is_none()
            && p.async_ancestor.is_none()
            && p.async_drain.is_none()
            && p.async_failure.is_none()
            && p.async_select_scope.is_none()
            && Self::prove(p).as_ref() == Some(&p.async_timer_observers)
    }

    fn prove(p: &CheckedProject) -> Option<Observers> {
        let entry = p.functions.get(&p.main_key()?)?;
        let checked = checked_body(p, entry, false, &[], |ops| root::observe(p, ops))?;
        if checked.is_empty() || checked.len() != p.resumable_tasks.len() {
            return None;
        }
        // Include references in dead helpers and opaque callback positions,
        // not just publicly reachable or syntactically executed code.
        for (i, res) in p.resolutions.iter().enumerate() {
            let id = i as ExprId;
            if let Some(start) = p.async_start(id) {
                checked.get(&start.target)?.window(id)?;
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
            if name == "main" {
                return None;
            }
            if let Some(worker) = checked.get(&format!("m{module}::{name}")) {
                worker.window(id)?;
            }
        }
        Some(checked)
    }

    /// Determine eligibility from a real main statement, not a one-slot
    /// layout. Non-root nested leaves keep their existing entry obligations.
    pub(crate) fn claim(p: &mut CheckedProject) -> Result<(), Vec<Diagnostic>> {
        let Some(entry) = p.main_key().and_then(|key| p.functions.get(&key)) else {
            return Ok(());
        };
        let Some(body) = entry.body.as_ref() else {
            return Ok(());
        };
        let Some(span) = body.stmts.iter().find_map(|s| {
            let call = match s {
                Stmt::Let { init, .. } | Stmt::Expr(init) => init,
                _ => return None,
            };
            let plan = p.continuation(&p.async_start(call.id)?.target)?;
            (plan.requires_nested_drain() && plan.slots == [ResumeSlot::Task]).then_some(call.span)
        }) else {
            return Ok(());
        };
        let claimed=Self::prove(p).ok_or_else(||vec![Diagnostic::error_code(
            Some(p.modules[p.entry].source.clone()),span,"E_ASYNC_UNPROVEN",
            "one captured timer requires an exclusive checked producer, terminal projection and root observation"
        )])?;
        p.async_timer_observers = claimed;
        Ok(())
    }
}
