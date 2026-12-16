//! A constructive, bounded proof of one synchronous cold prefix.
//! Facts are not VM values; no user code, resource operation or call is run.
use super::{requires_initializer, resolved_global, CheckedProject, FnDef, GlobalDef, Read, Res, StructDef};
use crate::ast::{BinOp, Expr, ExprKind, UnOp};
use crate::ir::{executable_body, Body, Call, CallTarget, ConstructorPlan, Inputs, Jump, Place, Statement, StoreValue};
use crate::{Span, Type};
use std::collections::HashMap;

const STEPS_PER_ROOT: usize = 512;
const MAX_CALL_DEPTH: usize = 12;

mod boolean_match;
mod ranges;

#[derive(Clone, Copy)]
enum Value<'a> {
    Unit,
    Bool(bool),
    Integer,
    Class(&'a StructDef),
    Function(&'a FnDef),
}

impl Value<'_> {
    fn fits(self, ty: &Type) -> bool {
        match (self, ty) {
            (Self::Unit, Type::Void) | (Self::Bool(_), Type::Bool) => true,
            (Self::Integer, Type::Int(_) | Type::UInt(_) | Type::LitInt(_)) => true,
            (Self::Class(def), Type::Struct(key)) => def.key == *key || def.implements.contains(key),
            (Self::Function(def), Type::Fn(params, ret)) => def.ret == **ret
                && def.params.iter().map(|(_, ty)| ty).eq(params),
            _ => false,
        }
    }
}

type Stores<'a> = HashMap<&'a str, Value<'a>>;
pub(super) type Blocked<'a> = (Read<'a>, Span, Option<&'a FnDef>);

pub(super) enum RootProof<'a> {
    Unproven,
    Completed,
    Blocked(Blocked<'a>),
}

enum Failure<'a> {
    Unproven,
    Blocked(Blocked<'a>),
}
use Failure::Unproven;
type Proof<'a, T> = Result<T, Failure<'a>>;

enum Flow<'a> {
    Next,
    Return(Value<'a>),
    Jump(Jump),
}

pub(super) struct Prefix<'a, 'r> {
    project: &'a CheckedProject,
    ranks: &'r HashMap<&'a str, usize>,
    committed: Stores<'a>,
    closed: bool,
    #[cfg(test)]
    visits: Vec<(String, bool)>,
}

impl<'a, 'r> Prefix<'a, 'r> {
    pub(super) fn new(project: &'a CheckedProject, ranks: &'r HashMap<&'a str, usize>) -> Self {
        Self {
            project, ranks, committed: Stores::new(), closed: true,
            #[cfg(test)]
            visits: Vec::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn advance(&mut self, slot: &'a GlobalDef, rank: usize) -> Option<Blocked<'a>> {
        match self.advance_proof(slot, rank) {
            RootProof::Blocked(witness) => Some(witness),
            _ => None,
        }
    }

    pub(super) fn advance_proof(&mut self, slot: &'a GlobalDef, rank: usize) -> RootProof<'a> {
        if !self.closed { return RootProof::Unproven; }
        let Some(init) = &slot.init else { return RootProof::Unproven };
        // Hot-preserved state and unavailable source are not cold facts.
        if slot.hot {
            self.closed = false;
            return RootProof::Unproven;
        }
        let mut walker = Walker {
            project: self.project, ranks: self.ranks, rank, committed: &self.committed,
            staged: Stores::new(), stack: Vec::new(), remaining: STEPS_PER_ROOT,
            range_iterations: ranges::MAX_RANGE_ITERATIONS_PER_ROOT,
            #[cfg(test)]
            visits: &mut self.visits,
        };
        match walker.expr(init, &Frame::default()) {
            Ok(value) if value.fits(&slot.ty) => {
                self.committed.extend(walker.staged);
                self.committed.insert(slot.key.as_str(), value);
                RootProof::Completed
            }
            Err(Failure::Blocked(witness)) => {
                self.closed = false;
                RootProof::Blocked(witness)
            }
            _ => {
                // An earlier unknown effect could have changed the state or
                // outlived its root. Do not restart the nominal proof later.
                self.closed = false;
                RootProof::Unproven
            }
        }
    }
}

#[derive(Default)]
struct Frame<'a> {
    function: Option<&'a FnDef>,
    initiating: Option<Span>,
    lexical: Vec<Stores<'a>>,
}

struct Walker<'a, 'r> {
    project: &'a CheckedProject,
    ranks: &'r HashMap<&'a str, usize>,
    rank: usize,
    committed: &'r Stores<'a>,
    staged: Stores<'a>,
    stack: Vec<&'a str>,
    remaining: usize,
    range_iterations: u8,
    #[cfg(test)]
    visits: &'r mut Vec<(String, bool)>,
}

impl<'a> Walker<'a, '_> {
    fn step(&mut self) -> Proof<'a, ()> {
        self.remaining = self.remaining.checked_sub(1).ok_or(Unproven)?;
        Ok(())
    }

    fn read(&self, slot: &'a GlobalDef, e: &Expr, frame: &Frame<'a>) -> Proof<'a, Value<'a>> {
        if self.ranks[slot.key.as_str()] >= self.rank {
            if requires_initializer(&slot.ty) {
                let read = Read { global: slot, span: e.span };
                return Err(Failure::Blocked((read, frame.initiating.unwrap_or(e.span), frame.function)));
            }
            return Err(Unproven);
        }
        if slot.hot || (slot.mutable && slot.ty == Type::Bool) { return Err(Unproven); }
        self.staged.get(slot.key.as_str()).or_else(|| self.committed.get(slot.key.as_str()))
            .copied().filter(|value| value.fits(&slot.ty)).ok_or(Unproven)
    }

    fn expr(&mut self, e: &'a Expr, frame: &Frame<'a>) -> Proof<'a, Value<'a>> {
        self.step()?;
        if let Some(slot) = resolved_global(self.project, e) {
            return self.read(slot, e, frame);
        }
        let ty = self.project.types.get(e.id as usize).ok_or(Unproven)?;
        let res = self.project.resolutions.get(e.id as usize).ok_or(Unproven)?;
        match (&e.kind, res) {
            (ExprKind::Bool(b), Res::None) if *ty == Type::Bool => Ok(Value::Bool(*b)),
            (ExprKind::Int(_), _) if Value::Integer.fits(ty) => Ok(Value::Integer),
            (ExprKind::Ident(name), Res::None) => frame.lexical.iter().rev()
                .find_map(|scope| scope.get(name.as_str())).copied()
                .filter(|v| v.fits(ty)).ok_or(Unproven),
            (ExprKind::Ident(_), Res::FnRef { module, name }) => self.project.functions
                .get(&format!("m{module}::{name}")).filter(|f| Self::ordinary(f))
                .map(Value::Function).filter(|v| v.fits(ty)).ok_or(Unproven),
            (ExprKind::StructLit { .. }, Res::StructCtor { .. }) => {
                let plan = ConstructorPlan::lower(self.project, e).map_err(|_| Unproven)?;
                let def = plan.definition;
                if def.is_value || !def.type_params.is_empty() || def.generic_instance.is_some() {
                    return Err(Unproven);
                }
                for field in plan.initializers() {
                    let field = field.map_err(|_| Unproven)?;
                    // Track nominal construction of complete scalar classes,
                    // not borrowed fields, owners, or arbitrary object contents.
                    if !matches!(field.ty, Type::Bool | Type::Int(_) | Type::UInt(_)) {
                        return Err(Unproven);
                    }
                    if !self.expr(field.expression, frame)?.fits(field.ty) { return Err(Unproven); }
                }
                Ok(Value::Class(def))
            }
            (ExprKind::Field { base, name }, _) => {
                let Value::Class(def) = self.expr(base, frame)? else { return Err(Unproven) };
                let field = def.field_type(name).ok_or(Unproven)?;
                if Value::Integer.fits(field) && field == ty { Ok(Value::Integer) } else { Err(Unproven) }
            }
            (ExprKind::Match { .. }, _) => self.boolean_match(e, ty, frame),
            (ExprKind::Call { .. }, _) => self.call(e, frame),
            (_, Res::Compute { op }) => match op.bind(e).map_err(|_| Unproven)? {
                Inputs::Unary(UnOp::Not, inner) => {
                    let Value::Bool(value) = self.expr(inner, frame)? else { return Err(Unproven) };
                    Ok(Value::Bool(!value))
                }
                Inputs::StopOn(stop, first, second) => {
                    let Value::Bool(first) = self.expr(first, frame)? else { return Err(Unproven) };
                    if first == stop { Ok(Value::Bool(first)) } else { self.expr(second, frame) }
                }
                Inputs::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul, left, right)
                    if op.integer.is_some() && Value::Integer.fits(ty) =>
                {
                    // The checked integer forms wrap and do not trap.
                    let Value::Integer = self.expr(left, frame)? else { return Err(Unproven) };
                    let Value::Integer = self.expr(right, frame)? else { return Err(Unproven) };
                    Ok(Value::Integer)
                }
                Inputs::Constant(_) if Value::Integer.fits(ty) => Ok(Value::Integer),
                _ => Err(Unproven),
            },
            _ => Err(Unproven),
        }
    }

    fn ordinary(f: &FnDef) -> bool {
        !f.is_async && !f.is_extern && f.body.is_some()
            && f.type_params.is_empty() && f.generic_instance.is_none()
            && f.take_params.is_empty() && f.mutable_params.is_empty() && f.annotations.is_empty()
            && !f.has_payload_signature()
    }

    fn call(&mut self, e: &'a Expr, frame: &Frame<'a>) -> Proof<'a, Value<'a>> {
        let program = self.project;
        let plan = Call::lower(e, program.resolutions.get(e.id as usize).ok_or(Unproven)?)
            .ok_or(Unproven)?;
        if plan.requires_checked_direct_call() { return Err(Unproven); }
        let (function, receiver) = match plan.target {
            CallTarget::Function { module, name, is_extern: false } =>
                (program.functions.get(&format!("m{module}::{name}")), None),
            CallTarget::InterfaceMethod { interface, method, receiver } => {
                // Capture the actual checked object before argument effects.
                let Value::Class(class) = self.expr(receiver, frame)? else { return Err(Unproven) };
                if !class.implements.iter().any(|key| key == interface) { return Err(Unproven); }
                (program.functions.get(&format!("{}::{method}", class.key)), Some(class))
            }
            CallTarget::UserMethod { key, receiver } => {
                let Value::Class(class) = self.expr(receiver, frame)? else { return Err(Unproven) };
                let (owner, _) = key.rsplit_once("::").ok_or(Unproven)?;
                if owner != class.key.as_str() { return Err(Unproven); }
                (program.functions.get(key), Some(class))
            }
            _ => {
                // Reaching a premature operand does not depend on proving
                // the subsequent operation, e.g. a view's Len method.
                for operand in plan.operands() { self.expr(operand, frame)?; }
                return Err(Unproven);
            }
        };
        let f = function.filter(|f| Self::ordinary(f)).ok_or(Unproven)?;
        let args = plan.arguments();
        if args.len() != f.params.len() { return Err(Unproven); }
        let mut lexical = Stores::new();
        if let Some(class) = receiver {
            lexical.insert("self", Value::Class(class));
        }
        for ((name, ty), arg) in f.params.iter().zip(args) {
            let value = self.expr(arg, frame)?;
            if !value.fits(ty) { return Err(Unproven); }
            lexical.insert(name.as_str(), value);
        }
        if self.stack.len() >= MAX_CALL_DEPTH || self.stack.contains(&f.key.as_str()) {
            return Err(Unproven);
        }
        let body = executable_body(program, f).map_err(|_| Unproven)?.ok_or(Unproven)?;
        let mut called = Frame {
            function: Some(f),
            initiating: Some(frame.initiating.unwrap_or(e.span)),
            lexical: vec![lexical],
        };
        self.stack.push(&f.key);
        let result = self.body(body, &mut called);
        self.stack.pop();
        let value = match result? {
            Flow::Next if f.ret == Type::Void => Value::Unit,
            Flow::Return(value) => value,
            // No function body can transfer to a loop in its caller.
            Flow::Next | Flow::Jump(_) => return Err(Unproven),
        };
        if value.fits(&f.ret) { Ok(value) } else { Err(Unproven) }
    }

    fn body(&mut self, body: &'a Body, frame: &mut Frame<'a>) -> Proof<'a, Flow<'a>> {
        frame.lexical.push(Stores::new());
        let result = self.statements(body, frame);
        frame.lexical.pop();
        result
    }

    fn statements(&mut self, body: &'a Body, frame: &mut Frame<'a>) -> Proof<'a, Flow<'a>> {
        for instruction in &body.instructions {
            self.step()?;
            let result = match &instruction.op {
                Statement::Bind { name, init } => {
                    let value = self.expr(init, frame)?;
                    frame.lexical.last_mut().ok_or(Unproven)?.insert(name, value);
                    Flow::Next
                }
                Statement::Assign(store) => {
                    let StoreValue::Set(rhs) = store.value_plan() else { return Err(Unproven) };
                    let value = self.expr(rhs, frame)?;
                    if !value.fits(&store.ty) { return Err(Unproven); }
                    match store.destination() {
                        Place::Local(name) => {
                            let dest = frame.lexical.iter_mut().rev().find_map(|scope| scope.get_mut(name))
                                .ok_or(Unproven)?;
                            *dest = value;
                        }
                        Place::Global { module, name } => {
                            let slot = self.project.globals.get(&format!("m{module}::{name}")).ok_or(Unproven)?;
                            if !slot.mutable || slot.hot || slot.ty != store.ty
                                || !matches!(&slot.ty, Type::Struct(_))
                                || self.ranks[slot.key.as_str()] >= self.rank {
                                return Err(Unproven);
                            }
                            self.staged.insert(slot.key.as_str(), value);
                        }
                        _ => return Err(Unproven),
                    }
                    Flow::Next
                }
                Statement::Evaluate(e) => { self.expr(e, frame)?; Flow::Next }
                Statement::Scope(child) => self.body(child, frame)?,
                Statement::Branch { condition, if_true, if_false } => {
                    let Value::Bool(taken) = self.expr(condition, frame)? else { return Err(Unproven) };
                    #[cfg(test)]
                    if let Some(f) = frame.function { self.visits.push((f.key.clone(), taken)); }
                    match (taken, if_false) {
                        (true, _) => self.body(if_true, frame)?,
                        (false, Some(other)) => self.body(other, frame)?,
                        (false, None) => Flow::Next,
                    }
                }
                Statement::Range { id, binding, bounds, body } => self.range(*id, binding, bounds, body, frame)?,
                Statement::Jump(jump) => Flow::Jump(*jump),
                Statement::Return(value) => Flow::Return(match value {
                    Some(e) => self.expr(e, frame)?,
                    None => Value::Unit,
                }),
                _ => return Err(Unproven),
            };
            if !matches!(&result, Flow::Next) { return Ok(result); }
        }
        Ok(Flow::Next)
    }
}

#[cfg(test)]
mod tests;
