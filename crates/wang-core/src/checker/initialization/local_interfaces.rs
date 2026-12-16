//! Cold-only nominal receiver facts for function-local bindings.
//!
//! This pass interprets checked control edges, not expressions. The existing
//! initialization scanner still determines which expression operands execute.
mod boolean_match;

use super::{checked_bool, resolved_global, CheckedProject, Res, StructDef};
use crate::ast::{Expr, ExprId, ExprKind};
use crate::ir::{Body, ConstructorPlan, Jump, Place, ResultSuccess, Statement, StoreValue};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) enum Candidates<'a> {
    // No part of this input has been proved by the local receiver analysis.
    #[default]
    Untracked,
    Closed(BTreeSet<&'a str>),
    // An input to a tracked definition was not established. Keep the
    // dispatch edge, but use the whole checked interface candidate set.
    Open,
}

impl<'a> Candidates<'a> {
    fn one(key: &'a str) -> Self {
        Self::Closed(BTreeSet::from([key]))
    }

    fn merge(&mut self, other: Self) {
        match (self, other) {
            (Self::Closed(here), Self::Closed(there)) => here.extend(there),
            (Self::Untracked, Self::Untracked) | (Self::Open, _) => {}
            (slot, _) => *slot = Self::Open,
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct Binding<'a> {
    // Checked initializer ID of a lexical Bind, retained across assignments.
    // Loop indices and synthetic bindings have no such declaration proof.
    declaration: Option<ExprId>,
    candidates: Candidates<'a>,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Locals<'a>(Vec<HashMap<&'a str, Binding<'a>>>);

impl<'a> Locals<'a> {
    fn binding(&self, name: &str) -> Option<&Binding<'a>> {
        self.0.iter().rev().find_map(|scope| scope.get(name))
    }

    pub(super) fn get(&self, name: &str) -> Option<&Candidates<'a>> {
        self.binding(name).map(|binding| &binding.candidates)
    }

    pub(super) fn closed_declaration(&self, name: &str) -> Option<&BTreeSet<&'a str>> {
        let binding = self.binding(name)?;
        binding.declaration?;
        match &binding.candidates {
            Candidates::Closed(classes) if !classes.is_empty() => Some(classes),
            _ => None,
        }
    }

    fn declare(&mut self, name: &'a str, declaration: Option<ExprId>, candidates: Candidates<'a>) {
        let scope = self.0.last_mut().expect("scope for checked binding");
        scope.insert(name, Binding { declaration, candidates });
    }

    fn assign(&mut self, name: &str, mut value: Candidates<'a>) {
        if let Some(slot) = self.0.iter_mut().rev().find_map(|scope| scope.get_mut(name)) {
            if value == Candidates::Untracked && slot.candidates != Candidates::Untracked {
                value = Candidates::Open;
            }
            slot.candidates = value;
        }
    }

    fn merge(&mut self, other: Self) {
        debug_assert_eq!(self.0.len(), other.0.len());
        for (here, there) in self.0.iter_mut().zip(other.0) {
            debug_assert_eq!(here.len(), there.len());
            for (name, value) in there {
                let binding = here.get_mut(name).expect("same scope at join");
                if binding.declaration != value.declaration {
                    binding.declaration = None;
                }
                binding.candidates.merge(value.candidates);
            }
        }
    }

    fn has_candidate(&self) -> bool {
        self.0.iter().any(|s| s.values().any(|v| v.candidates != Candidates::Untracked))
    }
}

fn join<'a>(here: &mut Option<Locals<'a>>, there: Option<Locals<'a>>) {
    if let Some(there) = there {
        if let Some(here) = here {
            here.merge(there);
        } else {
            *here = Some(there);
        }
    }
}

#[derive(Default)]
struct Exits<'a> {
    next: Option<Locals<'a>>,
    breaks: Option<Locals<'a>>,
    back: Option<Locals<'a>>,
}

impl<'a> Exits<'a> {
    fn next(state: Locals<'a>) -> Self {
        Self { next: Some(state), ..Self::default() }
    }

    fn merge(&mut self, other: Self) {
        join(&mut self.next, other.next);
        join(&mut self.breaks, other.breaks);
        join(&mut self.back, other.back);
    }
}

pub(super) type Sites<'a> = HashMap<ExprId, Rc<Locals<'a>>>;

pub(super) fn prove<'a>(
    project: &'a CheckedProject,
    classes: &HashMap<&'a str, &'a StructDef>,
    body: &'a Body,
) -> Sites<'a> {
    if project.interfaces.is_empty() {
        return Sites::new();
    }
    let mut proof = Proof { project, classes, sites: Sites::new() };
    proof.block(body, Locals::default(), None, true);
    proof.sites
}

struct Proof<'a, 'm> {
    project: &'a CheckedProject,
    classes: &'m HashMap<&'a str, &'a StructDef>,
    sites: Sites<'a>,
}

impl<'a> Proof<'a, '_> {
    fn root(&mut self, expr: &Expr, state: &Locals<'a>, record: bool) {
        if record && state.has_candidate() {
            self.sites.insert(expr.id, Rc::new(state.clone()));
        }
    }

    fn source(&self, expr: &'a Expr, state: &Locals<'a>) -> Candidates<'a> {
        match self.project.resolutions.get(expr.id as usize) {
            Some(Res::StructCtor { .. }) => {
                if let Ok(plan) = ConstructorPlan::lower(self.project, expr) {
                    if !plan.definition.is_value && !plan.definition.implements.is_empty() {
                        return Candidates::one(&plan.definition.key);
                    }
                }
            }
            Some(Res::Global { .. }) => {
                if let Some(class) = resolved_global(self.project, expr)
                    .and_then(|slot| self.classes.get(slot.key.as_str()).copied())
                {
                    return Candidates::one(&class.key);
                }
            }
            Some(Res::None) => {
                if let ExprKind::Ident(name) = &expr.kind {
                    return state.get(name).cloned().unwrap_or_default();
                }
                if matches!(expr.kind, ExprKind::Match { .. }) {
                    return boolean_match::candidates(self.project, expr).unwrap_or_default();
                }
            }
            _ => {}
        }
        Candidates::Untracked
    }

    fn block(
        &mut self, body: &'a Body, mut state: Locals<'a>, index: Option<&'a str>, record: bool,
    ) -> Exits<'a> {
        state.0.push(HashMap::new());
        if let Some(index) = index {
            state.declare(index, None, Candidates::Untracked);
        }
        let mut exits = Exits::next(state);
        for instruction in &body.instructions {
            let Some(state) = exits.next.take() else { break };
            let mut step = self.statement(&instruction.op, state, record);
            // Early jumps may occur before this block's later declarations.
            // Remove this scope before accumulating those outgoing edges.
            for edge in [&mut step.breaks, &mut step.back].into_iter().flatten() {
                edge.0.pop().expect("checked jump scope");
            }
            exits.merge(step);
        }
        if let Some(edge) = &mut exits.next {
            edge.0.pop().expect("checked block scope");
        }
        exits
    }

    fn statement(&mut self, statement: &'a Statement, mut state: Locals<'a>, record: bool) -> Exits<'a> {
        match statement {
            Statement::Bind { name, init } => {
                self.root(init, &state, record);
                let value = self.source(init, &state);
                state.declare(name, Some(init.id), value);
            }
            Statement::PropagateResult { success, operand, .. } => {
                self.root(operand, &state, record);
                match success {
                    ResultSuccess::ReturnOk => return Exits::default(),
                    ResultSuccess::Bind(name) => state.declare(name, None, Candidates::Untracked),
                }
            }
            Statement::Assign(store) => {
                for expr in store.operands() {
                    self.root(expr, &state, record);
                }
                if let Place::Local(name) = store.destination() {
                    let value = match store.value_plan() {
                        StoreValue::Set(rhs) => self.source(rhs, &state),
                        StoreValue::Compound { .. } => Candidates::Untracked,
                    };
                    state.assign(name, value);
                }
            }
            Statement::Evaluate(expr) | Statement::Spawn(expr) => self.root(expr, &state, record),
            Statement::Scope(child) => return self.block(child, state, None, record),
            Statement::Branch { condition, if_true, if_false } => {
                self.root(condition, &state, record);
                let truth = checked_bool(self.project, condition);
                let mut exits = Exits::default();
                if truth != Some(false) {
                    exits.merge(self.block(if_true, state.clone(), None, record));
                }
                if truth != Some(true) {
                    let otherwise = match if_false {
                        Some(body) => self.block(body, state, None, record),
                        None => Exits::next(state),
                    };
                    exits.merge(otherwise);
                }
                return exits;
            }
            Statement::While { condition, body, .. } => {
                let truth = checked_bool(self.project, condition);
                if truth == Some(false) {
                    self.root(condition, &state, record);
                } else {
                    return self.loop_exits(body, Some(condition), None, state, record);
                }
            }
            Statement::Range { bounds, binding, body, .. } => {
                self.root(&bounds.start, &state, record);
                self.root(&bounds.end, &state, record);
                if !matches!((&bounds.start.kind, &bounds.end.kind),
                    (ExprKind::Int(start), ExprKind::Int(end)) if !bounds.less_than(*start, *end))
                {
                    return self.loop_exits(body, None, Some(binding), state, record);
                }
            }
            Statement::Jump(Jump::Break(_)) => {
                return Exits { breaks: Some(state), ..Exits::default() };
            }
            Statement::Jump(Jump::Continue(_)) => {
                return Exits { back: Some(state), ..Exits::default() };
            }
            Statement::Return(value) => {
                if let Some(expr) = value {
                    self.root(expr, &state, record);
                }
                return Exits::default();
            }
        }
        Exits::next(state)
    }

    fn loop_exits(
        &mut self, body: &'a Body, condition: Option<&'a Expr>, index: Option<&'a str>,
        entry: Locals<'a>, record: bool,
    ) -> Exits<'a> {
        let mut head = entry.clone();
        loop {
            let crossed = self.block(body, head.clone(), index, false);
            let mut next = Some(entry.clone());
            join(&mut next, crossed.next);
            join(&mut next, crossed.back);
            let next = next.expect("loop entry");
            if head == next { break; }
            head = next;
        }
        if let Some(condition) = condition {
            self.root(condition, &head, record);
        }
        let crossed = self.block(body, head.clone(), index, record);
        // An unknown condition or a range can skip the body; a true while
        // falls through only on a break. Returns never leave an outgoing edge.
        let mut exit = if condition.and_then(|condition| checked_bool(self.project, condition)) == Some(true) { None } else { Some(head) };
        join(&mut exit, crossed.breaks);
        Exits { next: exit, ..Exits::default() }
    }
}
