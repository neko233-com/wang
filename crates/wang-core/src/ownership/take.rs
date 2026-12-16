//! Mandatory local checks for explicit parameter modes and scoped storage.
use super::{arena, join_edge, Binding, Edges, State, E_ARENA_ENDED, E_ARENA_ESCAPE, E_BORROW_ESCAPE, E_MOVE_USE};
use crate::ast::{BinOp, Expr, ExprId, ExprKind, StrSeg};
use crate::checker::{CheckedProject, Res};
use crate::ir::{
    executable_body, Body, Call, CallTarget, ConstructorPlan, Jump, MatchPlan, PatternPlan, Place, SimdOp, Statement,
    StoreValue,
};
use crate::{Diagnostic, SourceFile, Type};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

mod growth;
mod send_window;
pub(crate) use growth::ByteGrowth;
pub(crate) use send_window::TcpSendWindow;

const E_TAKE_OWNER: &str = "E_TAKE_OWNER";
const E_TAKE_SIGNATURE: &str = "E_TAKE_SIGNATURE";
const E_VAR_SIGNATURE: &str = "E_VAR_SIGNATURE";
const E_VAR_OWNER: &str = "E_VAR_OWNER";
const E_VAR_EXCLUSIVE: &str = "E_VAR_EXCLUSIVE";
const E_READ_WINDOW_OWNER: &str = "E_READ_WINDOW_OWNER";
const E_RESULT_TEMP_BORROW: &str = "E_RESULT_TEMP_BORROW";

fn copy_field(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::Str | Type::Enum(_)
    )
}

fn class_handle(project: &CheckedProject, ty: &Type) -> bool {
    match ty {
        Type::Struct(key) => project.structs.get(key).is_some_and(|def| {
            !def.is_value
                && def.type_params.is_empty()
                && def.fields.iter().all(|(_, ty, _)| copy_field(ty))
        }),
        _ => false,
    }
}

pub(crate) fn check_explicit_parameters(
    project: &CheckedProject,
    byte_growth: &mut HashMap<ExprId, ByteGrowth>,
    tcp_send_windows: &mut HashMap<ExprId, TcpSendWindow>,
) -> Vec<Diagnostic> {
    if !project
        .functions
        .values()
        .any(|def| !def.take_params.is_empty() || !def.mutable_params.is_empty())
        && !project.resolutions.iter().any(|res|
            matches!(res, Res::ReadWindow { .. } | Res::WriteWindow { .. } | Res::ResultPropagation { .. })
                || matches!(res, Res::Builtin { name } if name == "Bytes.TryGrow" || name == "Net.TcpSendWindow")
                || arena::begins_frame(res))
    {
        return Vec::new();
    }
    // A var memview declaration is not general mutation permission. Require
    // a resolved site; the dedicated body proof also runs for every such target.
    let writers: HashSet<_> = project.resolutions.iter().filter_map(|res| match res {
        Res::WriteWindow { module, writer } => Some((*module, writer.as_str())),
        _ => None,
    }).collect();
    let mut keys: Vec<_> = project.functions.keys().collect();
    keys.sort();
    let mut diagnostics = Vec::new();
    for key in keys {
        let def = &project.functions[key];
        let file = &project.modules[def.module].source;
        let window_writer = def.is_window_writer()
            && writers.contains(&(def.module, def.name.as_str()));
        for &i in def.take_params.iter() {
            if let Some((name, ty)) = def.params.get(i) {
                if !class_handle(project, ty) {
                    diagnostics.push(Diagnostic::error_code(Some(file.clone()), def.span,
                        E_TAKE_SIGNATURE, format!("take parameter {name} requires a concrete class with only scalar, enum or string fields")));
                }
            }
        }
        for &i in def.mutable_params.iter() {
            if let Some((name, ty)) = def.params.get(i) {
                if !window_writer && !class_handle(project, ty) {
                    diagnostics.push(Diagnostic::error_code(Some(file.clone()), def.span,
                        E_VAR_SIGNATURE, format!("var parameter {name} requires a concrete class with only scalar, enum or string fields")));
                }
            }
        }
        let body = match executable_body(project, def) {
            Ok(Some(body)) => body,
            Ok(None) => continue,
            Err(err) => {
                diagnostics.push(Diagnostic::error(
                    Some(file.clone()),
                    err.span,
                    err.to_string(),
                ));
                continue;
            }
        };
        let mut initial = State::default();
        initial.enter_scope();
        for (i, (name, ty)) in def.params.iter().enumerate() {
            initial.declare(
                name,
                Binding {
                    take_eligible: def.take_params.binary_search(&i).is_ok()
                        && class_handle(project, ty),
                    mutable_formal: def.mutable_params.binary_search(&i).is_ok(),
                    ..Binding::default()
                },
            );
        }
        Proof {
            project,
            file,
            diagnostics: &mut diagnostics,
            function: def,
            byte_growth: &mut *byte_growth,
            tcp_send_windows: &mut *tcp_send_windows,
            reported: HashSet::new(),
            reserved: HashSet::new(),
            in_loop: false,
            window_param: window_writer.then(|| def.params[0].0.as_str()),
        }
        .block(body, initial, None);
    }
    diagnostics
}

struct Proof<'a> {
    project: &'a CheckedProject,
    file: &'a Arc<SourceFile>,
    diagnostics: &'a mut Vec<Diagnostic>,
    function: &'a crate::checker::FnDef,
    byte_growth: &'a mut HashMap<ExprId, ByteGrowth>,
    tcp_send_windows: &'a mut HashMap<ExprId, TcpSendWindow>,
    reported: HashSet<(ExprId, &'static str)>,
    // Expressions cannot bind locals; a name here denotes one lexical binding
    // throughout the current operand list, including nested calls.
    reserved: HashSet<String>,
    in_loop: bool,
    window_param: Option<&'a str>,
}

impl Proof<'_> {
    fn report(&mut self, expr: &Expr, code: &'static str, message: impl Into<String>) {
        if self.reported.insert((expr.id, code)) {
            self.diagnostics.push(Diagnostic::error_code(
                Some(self.file.clone()),
                expr.span,
                code,
                message,
            ));
        }
    }

    fn fresh(&self, expr: &Expr) -> bool {
        matches!(expr.kind, ExprKind::StructLit { .. })
            && self
                .project
                .types
                .get(expr.id as usize)
                .is_some_and(|ty| class_handle(self.project, ty))
    }

    fn is_bytes(&self, expr: &Expr) -> bool {
        self.project.types.get(expr.id as usize) == Some(&Type::Bytes)
    }

    fn fresh_bytes(&self, expr: &Expr) -> bool {
        self.is_bytes(expr) && (matches!(expr.kind, ExprKind::BytesLit(_))
            || matches!(self.project.resolutions.get(expr.id as usize),
                Some(Res::Builtin { name }) if name == "Bytes.New"))
    }

    fn buffer_base(&self, expr: &Expr) -> bool {
        self.is_bytes(expr) || (matches!(&expr.kind, ExprKind::Ident(name)
            if self.window_param == Some(name.as_str()))
            && self.project.types.get(expr.id as usize) == Some(&Type::MemView))
    }

    fn is_concrete_byte_slice(&self, expr: &Expr, receiver: &Expr, bounds: &[Expr]) -> bool {
        self.is_bytes(receiver)
            && self.is_bytes(expr)
            && bounds.len() == 2
            && bounds.iter().all(|bound| {
                self.project.types.get(bound.id as usize) == Some(&Type::Int(crate::types::IntTy::I32))
            })
    }

    // This access can preserve the source's existing allocation proof, but
    // only if it was still private before evaluating the two bounds.
    fn copies_local_bytes(&self, expr: &Expr, receiver: &Expr, bounds: &[Expr], state: &State) -> bool {
        let ExprKind::Ident(name) = &receiver.kind else { return false };
        self.is_concrete_byte_slice(expr, receiver, bounds)
            && matches!(self.project.resolutions.get(receiver.id as usize), Some(Res::None))
            && state.binding(name).is_some_and(|b| b.fresh_bytes && !b.moved)
    }

    // The checked intrinsic copies even if its source already has aliases.
    // Issue only a local write-window fact, not general allocation authority.
    fn detached_slice_binding(&self, init: &Expr) -> bool {
        let Some(call) = self.project.resolutions.get(init.id as usize)
            .and_then(|res| Call::lower(init, res)) else { return false };
        let CallTarget::BuiltinMethod { name: "Slice", receiver } = call.target else { return false };
        self.is_concrete_byte_slice(init, receiver, call.arguments())
    }

    // All resolved SIMD memory operations finish their byte access before
    // returning a vector or void. They cannot publish a buffer descriptor.
    // This is an access to an existing owner, not an allocation certificate.
    fn observe_owned_simd(
        &mut self,
        expr: &Expr,
        call: Call<'_>,
        op: SimdOp,
        state: &mut State,
    ) -> bool {
        let Some(memory) = op.memory() else { return false };
        if self.function.is_async {
            return false;
        }
        let (parameters, result) = op.signature();
        let args = call.arguments();
        if parameters.first() != Some(&Type::Bytes)
            || args.len() != parameters.len()
            || !matches!(
                (memory.writes, &result),
                (true, Type::Void) | (false, Type::Int32x4 | Type::Float32x4)
            )
            || self.project.types.get(expr.id as usize) != Some(&result)
            || !args.iter().zip(parameters).all(|(arg, ty)| {
                self.project.types.get(arg.id as usize) == Some(ty)
            })
        {
            return false;
        }

        let mut operands = call.operands();
        let Some(owner) = operands.next() else { return false };
        if !args.first().is_some_and(|arg| std::ptr::eq(arg, owner)) {
            return false;
        }
        let ExprKind::Ident(name) = &owner.kind else { return false };
        if !matches!(self.project.resolutions.get(owner.id as usize), Some(Res::None))
            || !state.binding(name).is_some_and(|binding| {
                binding.fresh_bytes && !binding.moved && !binding.mutable_formal
            })
        {
            return false;
        }

        self.inspect_base(owner, state); // Same reservation and liveness checks.
        if let Some(binding) = state.binding_mut(name) {
            binding.take_eligible = false;
            binding.fresh_for_tcp_window = None;
        }
        // Later operands may publish this owner; process them in order and
        // never restore a freshness fact invalidated by any of their effects.
        for operand in operands {
            self.expression(operand, state);
        }
        true
    }

    fn verify_window(&mut self, call: Call<'_>, state: &mut State) {
        let [owner, start, end, _] = call.arguments() else { unreachable!("checked window arity") };
        self.inspect_base(owner, state);
        self.expression(start, state);
        self.expression(end, state);
        // The loan starts after evaluating the bounds. Those operands may
        // inspect but may not expose the owner.
        let write = matches!(call.target, CallTarget::WriteWindow { .. });
        let detached = write
            && self.is_bytes(owner)
            && matches!(self.project.resolutions.get(owner.id as usize), Some(Res::None));
        if !matches!(&owner.kind, ExprKind::Ident(name) if state.binding(name).is_some_and(|b| {
            !b.moved && (b.fresh_bytes || (detached && b.fresh_slice_for_write_window))
        })) {
            let (code, message) = if write {
                ("E_WRITE_WINDOW_OWNER",
                 "write window owner must still be a fresh unaliased byte[] local from a literal, Bytes.New or a direct byte[].Slice")
            } else {
                (E_READ_WINDOW_OWNER,
                 "window owner must still be a fresh unaliased byte[] local from a literal or Bytes.New")
            };
            self.report(owner, code, message);
        }
    }

    fn block(&mut self, body: &Body, mut state: State, index: Option<&str>) -> Edges {
        state.enter_scope();
        if let Some(index) = index {
            state.declare(index, Binding::default());
        }
        let mut flow = Edges::fallthrough(state);
        for instr in &body.instructions {
            let Some(state) = flow.next.take() else { break };
            let mut step = self.statement(&instr.op, state);
            for edge in [&mut step.breaks, &mut step.continues]
                .into_iter()
                .flatten()
            {
                edge.leave_scope();
            }
            flow.join(step);
        }
        if let Some(edge) = &mut flow.next {
            edge.leave_scope();
        }
        flow
    }

    fn statement(&mut self, stmt: &Statement, mut state: State) -> Edges {
        match stmt {
            Statement::Bind { name, init } => {
                if matches!(self.project.resolutions.get(init.id as usize),
                    Some(Res::Builtin { name }) if name == "Bytes.TryGrow")
                {
                    self.verify_growth(init, &mut state);
                } else if arena::copies_local_owner(self.project, &state, init) {
                    self.inspect_base(init, &mut state);
                } else {
                    self.expression(init, &mut state);
                }
                let arena = arena::binding(self.project, &state, init);
                state.declare(
                    name,
                    Binding {
                        take_eligible: self.fresh(init),
                        fresh_bytes: self.fresh_bytes(init),
                        fresh_slice_for_write_window: self.detached_slice_binding(init),
                        fresh_for_tcp_window: self.tcp_window_birth(init),
                        arena,
                        ..Binding::default()
                    },
                );
            }
            Statement::PropagateResult { success, operand, .. } => {
                if let Err(arg) = crate::ir::checked_result_temporary_call(self.project, operand) {
                    self.report(arg, E_RESULT_TEMP_BORROW,
                        "cannot prove this inline strong reference is only borrowed by the Result.Try call; bind the reference before Result.Try if the callee only borrows it");
                }
                self.expression(operand, &mut state);
                match success {
                    crate::ir::ResultSuccess::Bind(name) => state.declare(name, Binding::default()),
                    crate::ir::ResultSuccess::ReturnOk => return Edges::default(),
                }
            }
            Statement::Assign(store) => {
                if let StoreValue::Compound { read, .. } = store.value_plan() {
                    self.expression(read, &mut state);
                }
                self.expression(&store.rhs, &mut state);
                match store.destination() {
                    Place::Local(name) if matches!(store.value_plan(), StoreValue::Set(_)) => {
                        // Do not carry a loop's Begin site across iterations
                        // as if it identified one runtime frame.
                        let arena = if self.in_loop || state.binding(name).is_some_and(|b| b.mutable_formal) {
                            arena::Origin::default()
                        } else {
                            arena::assigned_weak_copy(self.project, &state, &store.rhs, &store.ty)
                        };
                        if let Some(binding) = state.binding_mut(name) {
                            *binding = Binding {
                                take_eligible: self.fresh(&store.rhs),
                                fresh_bytes: self.fresh_bytes(&store.rhs),
                                arena,
                                ..Binding::default()
                            };
                        }
                    }
                    Place::Field { base, .. } => self.inspect_base(base, &mut state),
                    Place::Index { base, index } => {
                        if self.buffer_base(base) { self.inspect_base(base, &mut state); }
                        else { self.expression(base, &mut state); }
                        self.expression(index, &mut state);
                    }
                    Place::PackedRecord { index, .. } => self.expression(index, &mut state),
                    Place::Local(_) | Place::Global { .. } => {}
                }
            }
            Statement::Evaluate(expr) | Statement::Spawn(expr) => self.expression(expr, &mut state),
            Statement::Scope(body) => return self.block(body, state, None),
            Statement::Branch {
                condition,
                if_true,
                if_false,
            } => {
                self.expression(condition, &mut state);
                let mut result = self.block(if_true, state.clone(), None);
                result.join(if let Some(other) = if_false {
                    self.block(other, state, None)
                } else {
                    Edges::fallthrough(state)
                });
                return result;
            }
            Statement::While {
                condition, body, ..
            } => return self.loop_flow(body, Some(condition), None, state),
            Statement::Range {
                binding,
                bounds,
                body,
                ..
            } => {
                self.expression(&bounds.start, &mut state);
                self.expression(&bounds.end, &mut state);
                return self.loop_flow(body, None, Some(binding), state);
            }
            Statement::Jump(Jump::Break(_)) => {
                return Edges {
                    breaks: Some(state),
                    ..Edges::default()
                }
            }
            Statement::Jump(Jump::Continue(_)) => {
                return Edges {
                    continues: Some(state),
                    ..Edges::default()
                }
            }
            Statement::Return(expr) => {
                if let Some(expr) = expr {
                    self.expression(expr, &mut state);
                    if arena::returns_local_slot(self.project, &state, expr) {
                        self.report(expr, E_ARENA_ESCAPE,
                            "cannot return a weak slot from a local arena; copy the value before returning");
                    }
                }
                return Edges::default();
            }
        }
        Edges::fallthrough(state)
    }

    fn loop_flow(
        &mut self,
        body: &Body,
        condition: Option<&Expr>,
        index: Option<&str>,
        entry: State,
    ) -> Edges {
        let previously_in_loop = std::mem::replace(&mut self.in_loop, true);
        let mut head = entry.clone();
        loop {
            let mut tested = head.clone();
            if let Some(condition) = condition {
                self.expression(condition, &mut tested);
            }
            let flow = self.block(body, tested.clone(), index);
            let mut next = Some(entry.clone());
            join_edge(&mut next, flow.next);
            join_edge(&mut next, flow.continues);
            let next = next.expect("loop entry");
            if next == head {
                let mut exit = Some(tested);
                join_edge(&mut exit, flow.breaks);
                self.in_loop = previously_in_loop;
                return Edges {
                    next: exit,
                    ..Edges::default()
                };
            }
            head = next;
        }
    }

    fn conflicts_with_var(&mut self, name: &str, expr: &Expr) -> bool {
        if self.reserved.contains(name) {
            self.report(expr, E_VAR_EXCLUSIVE, format!(
                "cannot access {name} after its exclusive var borrow while evaluating the same call"
            ));
            return true;
        }
        false
    }

    fn read(&mut self, name: &str, expr: &Expr, state: &mut State, expose: bool) {
        self.read_with_tcp_fact(name, expr, state, expose, false);
    }

    fn read_with_tcp_fact(
        &mut self, name: &str, expr: &Expr, state: &mut State, expose: bool, preserve_tcp: bool,
    ) {
        if self.conflicts_with_var(name, expr) {
            return;
        }
        if let Some(binding) = state.binding_mut(name) {
            if expose && binding.mutable_formal {
                let message = if self.window_param == Some(name) {
                    "the exclusive window cannot be aliased, stored or passed to another function"
                } else {
                    "a var parameter may be used only as the base of its own field read or write"
                };
                self.report(expr, E_BORROW_ESCAPE, message);
            }
            if binding.moved {
                self.report(
                    expr,
                    E_MOVE_USE,
                    format!("use of explicitly taken value {name}"),
                );
            }
            if expose {
                binding.take_eligible = false;
                binding.fresh_bytes = false;
                binding.fresh_slice_for_write_window = false;
                if !preserve_tcp {
                    binding.fresh_for_tcp_window = None;
                }
            }
        }
    }

    fn inspect_base(&mut self, base: &Expr, state: &mut State) {
        if let ExprKind::Ident(name) = &base.kind {
            self.read(name, base, state, false);
        } else {
            self.expression(base, state);
        }
    }

    fn take(&mut self, operand: &Expr, state: &mut State) {
        if let ExprKind::Ident(name) = &operand.kind {
            if self.conflicts_with_var(name, operand) {
                return;
            }
            if let Some(binding) = state.binding_mut(name) {
                if binding.moved {
                    self.report(
                        operand,
                        E_MOVE_USE,
                        format!("value {name} was already taken"),
                    );
                    return;
                }
                if binding.take_eligible {
                    binding.moved = true;
                    binding.take_eligible = false;
                    return;
                }
            }
        } else if self.fresh(operand) {
            self.expression(operand, state);
            return;
        }
        self.report(
            operand,
            E_TAKE_OWNER,
            "take requires a fresh unaliased class local, taken formal or direct class constructor",
        );
        self.expression(operand, state);
    }

    fn mutable_argument<'a>(&mut self, operand: &'a Expr, state: &mut State) -> Option<&'a str> {
        if let ExprKind::Ident(name) = &operand.kind {
            if self.conflicts_with_var(name, operand) {
                return None;
            }
            if let Some(binding) = state.binding(name) {
                if binding.moved {
                    self.report(operand, E_MOVE_USE, format!("value {name} was already taken"));
                    return None;
                }
                if binding.mutable_formal {
                    self.report(operand, E_BORROW_ESCAPE, "a var parameter cannot be forwarded");
                    return None;
                }
                if binding.take_eligible {
                    // The caller keeps the original value and uniqueness proof.
                    self.reserved.insert(name.clone());
                    return Some(name);
                }
            }
        }
        self.report(operand, E_VAR_OWNER,
            "var requires a fresh unaliased class local or a still-owned take parameter");
        self.expression(operand, state);
        None
    }

    fn pattern(&mut self, pattern: PatternPlan<'_>, state: &mut State) {
        match pattern {
            // Inline-sum payloads cannot shadow tracked locals (checked before this proof).
            PatternPlan::Any | PatternPlan::InlineSum(..) | PatternPlan::PayloadCase(..) => {}
            PatternPlan::Constant(expr) => self.expression(expr, state),
            PatternPlan::Sequence(seq) => {
                // Length or any preceding comparison may fail, before later parts.
                let mut joined = state.clone();
                for (_, pattern) in seq.parts() {
                    self.pattern(pattern, state);
                    joined.join(state);
                }
                *state = joined;
            }
        }
    }

    fn expression(&mut self, expr: &Expr, state: &mut State) {
        match &expr.kind {
            ExprKind::Ident(name) => {
                arena::expose_owner(self.project, state, expr);
                self.read(name, expr, state, true);
            }
            ExprKind::Call { callee, args } => {
                if let Some(plan) = self
                    .project
                    .resolutions
                    .get(expr.id as usize)
                    .and_then(|res| Call::lower(expr, res))
                {
                    match plan.target {
                        CallTarget::Builtin("Bytes.TryGrow") => {
                            self.report(expr, "E_BYTES_GROW_SITE",
                                "growth cannot be nested; bind the result with let");
                            return;
                        }
                        CallTarget::Builtin("Net.TcpSendWindow") => {
                            self.verify_tcp_send_window(expr, plan, state);
                            return;
                        }
                        CallTarget::Builtin("Net.TcpRecvInto")
                            if self.project.is_direct_tcp_receive(expr.id) =>
                        {
                            self.observe_direct_tcp_receive(plan, state);
                            return;
                        }
                        CallTarget::ReadWindow { .. } | CallTarget::WriteWindow { .. } => {
                            self.verify_window(plan, state);
                            return;
                        }
                        CallTarget::Simd(op)
                            if self.observe_owned_simd(expr, plan, op, state) =>
                        {
                            return;
                        }
                        CallTarget::Builtin("Bytes.SnapshotUtf8Window") => {
                            if let [owner, start, end] = plan.arguments() {
                                let types = &self.project.types;
                                let signed = Type::Int(crate::types::IntTy::I64);
                                if let ExprKind::Ident(name) = &owner.kind {
                                    if self.is_bytes(owner)
                                        && matches!(self.project.resolutions.get(owner.id as usize), Some(Res::None))
                                        && state.binding(name).is_some_and(|b| {
                                            b.fresh_bytes && !b.moved && !b.mutable_formal
                                        })
                                        && types.get(start.id as usize) == Some(&signed)
                                        && types.get(end.id as usize) == Some(&signed)
                                    {
                                        // The resolved snapshot never publishes a view.
                                        // Keep only the existing fresh byte fact. Any
                                        // effects of the bounds can still invalidate it.
                                        self.inspect_base(owner, state);
                                        if let Some(binding) = state.binding_mut(name) {
                                            binding.take_eligible = false;
                                            binding.fresh_for_tcp_window = None;
                                        }
                                        self.expression(start, state);
                                        self.expression(end, state);
                                        return;
                                    }
                                }
                            }
                        }
                        CallTarget::BuiltinMethod { name, receiver }
                            if (matches!(name, "Len" | "Get" | "Set") && self.buffer_base(receiver))
                                || (name == "Slice"
                                    && self.copies_local_bytes(expr, receiver, plan.arguments(), state)) =>
                        {
                            self.inspect_base(receiver, state);
                            // A bound can still publish this owner. Keep its effects
                            // in order, including when an earlier check reported an error.
                            for arg in plan.arguments() { self.expression(arg, state); }
                            return;
                        }
                        _ => {}
                    }
                    let mut held_here = Vec::new();
                    for (i, operand) in plan.operands().enumerate() {
                        if arena::is_owner_receiver(self.project, &plan, operand) {
                            self.inspect_base(operand, state);
                        } else if plan.takes_argument(i) {
                            self.take(operand, state);
                        } else if plan.borrows_argument_mutably(i) {
                            if let Some(name) = self.mutable_argument(operand, state) {
                                held_here.push(name);
                            }
                        } else {
                            self.expression(operand, state);
                        }
                    }
                    if let Some((receiver, message)) = arena::observe(self.project, state, plan) {
                        self.report(receiver, E_ARENA_ENDED, message);
                    }
                    for name in held_here {
                        self.reserved.remove(name);
                    }
                } else {
                    // An unknown operation must not hide a use of a borrow.
                    self.expression(callee, state);
                    for operand in args {
                        self.expression(operand, state);
                    }
                }
            }
            ExprKind::Binary { op, left, right } => {
                self.expression(left, state);
                if matches!(op, BinOp::And | BinOp::Or) {
                    let mut evaluated = state.clone();
                    self.expression(right, &mut evaluated);
                    state.join(&evaluated);
                } else {
                    self.expression(right, state);
                }
            }
            ExprKind::Range { start, end } => {
                self.expression(start, state);
                self.expression(end, state);
            }
            ExprKind::Match { .. } => {
                let plan = MatchPlan::checked(expr, &self.project.resolutions).expect("checked match");
                self.expression(plan.subject, state);
                let mut remaining = state.clone();
                let mut results = None;
                for arm in plan.arms() {
                    self.pattern(arm.pattern, &mut remaining);
                    let mut selected = remaining.clone();
                    if let Some(guard) = arm.guard {
                        self.expression(guard, &mut selected);
                        remaining.join(&selected);
                    }
                    self.expression(arm.result, &mut selected);
                    join_edge(&mut results, Some(selected));
                }
                if let Some(results) = results {
                    *state = results;
                }
            }
            ExprKind::Field { base, .. } => {
                if !matches!(
                    self.project.resolutions.get(expr.id as usize),
                    Some(Res::Global { .. })
                ) {
                    self.inspect_base(base, state);
                }
            }
            ExprKind::Index { base, index } => {
                if self.buffer_base(base) { self.inspect_base(base, state); }
                else { self.expression(base, state); }
                self.expression(index, state);
            }
            ExprKind::StructLit { .. } => {
                if let Ok(plan) = ConstructorPlan::lower(self.project, expr) {
                    for initializer in plan.initializers().flatten() {
                        self.expression(initializer.expression, state);
                    }
                }
            }
            ExprKind::Array(items) => {
                for item in items {
                    self.expression(item, state);
                }
            }
            ExprKind::Str(segments) => {
                for segment in segments {
                    if let StrSeg::Expr(expr) = segment {
                        self.expression(expr, state);
                    }
                }
            }
            ExprKind::Unary { expr, .. } | ExprKind::Await(expr) | ExprKind::Cast { expr, .. } => {
                self.expression(expr, state)
            }
            ExprKind::Int(_)
            | ExprKind::WideInt(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::BytesLit(_)
            | ExprKind::EnumVariant { .. } => {}
        }
    }
}
