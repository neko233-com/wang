//! A cold initializer must not read a required-initializer global before its
//! own initializer has finished. Follow resolved synchronous Wang calls only;
//! indirect/host effects and detached bodies are not inferred here.

use std::collections::{HashMap, HashSet, VecDeque};

use crate::ast::{BinOp, Block, Expr, ExprId, ExprKind, MatchPattern, Stmt, StrSeg, UnOp};
use crate::ir::{executable_body, Body, Call, CallTarget, ConstructorPlan, Statement};
use crate::source::{Diagnostic, Span};
use crate::types::Type;

use super::{CheckedProject, FnDef, GlobalDef, Res, StructDef};

pub(super) fn requires_initializer(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Enum(_)
            | Type::Struct(_)
            | Type::MemView
            | Type::Channel(_)
            | Type::Task
            | Type::Cancellation
            | Type::Rc(_)
            | Type::Arc(_)
            | Type::Weak(_)
            | Type::Arena
            | Type::ArenaRef(_)
    )
}

pub(super) fn check(project: &CheckedProject) -> Vec<Diagnostic> {
    if !project
        .globals
        .values()
        .any(|g| requires_initializer(&g.ty))
    {
        return vec![];
    }
    let ranks: HashMap<_, _> = project
        .globals_in_initialization_order()
        .enumerate()
        .map(|(rank, global)| (global.key.as_str(), rank))
        .collect();
    let classes = immutable_classes(project);
    let mut diagnostics = Vec::new();
    let mut functions = HashMap::new();
    for (rank, global) in project.globals_in_initialization_order().enumerate() {
        let Some(init) = &global.init else { continue };
        let mut scan = Scan::new(project, &classes);
        scan.expr(init);
        let blocked = |read: &&Read<'_>| ranks[read.global.key.as_str()] >= rank;
        let mut failure = scan
            .facts
            .reads
            .iter()
            .find(blocked)
            .map(|read| (*read, read.span, None));
        if failure.is_none() {
            // Walk the reachable call graph iteratively. Recursive calls
            // cannot hide a read, and each checked body is scanned once.
            let mut queue: VecDeque<_> = scan.facts.calls.into_iter().collect();
            let mut visited = HashSet::new();
            while let Some((function, root_span)) = queue.pop_front() {
                if !visited.insert(function.key.as_str()) {
                    continue;
                }
                let facts = functions.entry(function.key.as_str()).or_insert_with(|| {
                    let mut scan = Scan::new(project, &classes);
                    if let (Some(source), Ok(Some(body))) =
                        (&function.body, executable_body(project, function))
                    {
                        scan.index_callback_lets(source);
                        scan.body(body);
                    }
                    scan.facts
                });
                if let Some(read) = facts.reads.iter().find(blocked) {
                    failure = Some((*read, root_span, Some(function)));
                    break;
                }
                queue.extend(facts.calls.iter().map(|(callee, _)| (*callee, root_span)));
            }
        }
        if let Some((read, root_span, through)) = failure {
            let mut diagnostic = Diagnostic::error_code(
                Some(project.modules[global.module].source.clone()),
                root_span,
                "E_GLOBAL_INIT_ORDER",
                format!(
                    "global initializer for `{}` may read `{}` before its initializer completes",
                    global.name, read.global.name
                ),
            );
            if let Some(function) = through {
                let source = &project.modules[function.module].source;
                let (line, column) = source.line_col(read.span.start);
                diagnostic.notes.push(format!(
                    "read in `{}` at {}:{line}:{column}",
                    function.name,
                    source.display_path()
                ));
            }
            let target = &project.modules[read.global.module].source;
            let (line, column) = target.line_col(read.global.span.start);
            diagnostic.notes.push(format!(
                "`{}` has no valid default; its initializer is declared at {}:{line}:{column}",
                read.global.name,
                target.display_path()
            ));
            diagnostics.push(diagnostic);
        }
    }
    diagnostics
}

#[derive(Clone, Copy)]
struct Read<'a> {
    global: &'a GlobalDef,
    span: Span,
}

#[derive(Default)]
struct Facts<'a> {
    reads: Vec<Read<'a>>,
    calls: Vec<(&'a FnDef, Span)>,
}

fn resolved_global<'a>(project: &'a CheckedProject, expr: &Expr) -> Option<&'a GlobalDef> {
    let Res::Global { module, name } = project.resolutions.get(expr.id as usize)? else {
        return None;
    };
    project.globals.get(&format!("m{module}::{name}"))
}

// A class-to-interface coercion changes the checked type, not the object's
// class. Only invariant identities are safe in facts shared across calls.
fn immutable_classes(project: &CheckedProject) -> HashMap<&str, &StructDef> {
    let mut classes = HashMap::new();
    if project.interfaces.is_empty() {
        return classes;
    }
    for global in project.globals_in_initialization_order() {
        if global.mutable || global.hot || !matches!(global.ty, Type::Struct(_)) {
            continue;
        }
        let Some(init) = &global.init else { continue };
        let class = match &init.kind {
            ExprKind::StructLit { .. } => ConstructorPlan::lower(project, init)
                .ok()
                .map(|plan| plan.definition)
                .filter(|def| !def.is_value),
            // Only earlier proven global bindings are in the table.
            _ => resolved_global(project, init)
                .and_then(|source| classes.get(source.key.as_str()).copied()),
        };
        if let Some(class) = class {
            classes.insert(global.key.as_str(), class);
        }
    }
    classes
}

struct Scan<'a, 'm> {
    project: &'a CheckedProject,
    classes: &'m HashMap<&'a str, &'a StructDef>,
    callback_lets: HashMap<ExprId, &'a str>,
    // The innermost binding wins. Even an unknown function masks its outer namesake.
    callbacks: Vec<(&'a str, Option<&'a FnDef>)>,
    facts: Facts<'a>,
}

impl<'a, 'm> Scan<'a, 'm> {
    fn new(project: &'a CheckedProject, classes: &'m HashMap<&'a str, &'a StructDef>) -> Self {
        Self {
            project,
            classes,
            callback_lets: HashMap::new(),
            callbacks: Vec::new(),
            facts: Facts::default(),
        }
    }

    // Lowering preserves each binding's name and initializer ID, but not
    // mutability. Index only declarations; the IR still decides reachability.
    fn index_callback_lets(&mut self, block: &'a Block) {
        for stmt in &block.stmts {
            match stmt {
                Stmt::Let {
                    name,
                    mutable: false,
                    init,
                    ..
                } if self.is_function(init) => {
                    self.callback_lets.insert(init.id, name.as_str());
                }
                Stmt::If {
                    then_block,
                    else_block,
                    ..
                } => {
                    self.index_callback_lets(then_block);
                    if let Some(block) = else_block {
                        self.index_callback_lets(block);
                    }
                }
                Stmt::While { body, .. } | Stmt::For { body, .. } | Stmt::Block(body) => {
                    self.index_callback_lets(body);
                }
                _ => {}
            }
        }
    }

    fn is_function(&self, expr: &Expr) -> bool {
        matches!(self.project.types.get(expr.id as usize), Some(Type::Fn(..)))
    }

    /// Return whether this lexical body may fall through.
    fn body(&mut self, body: &'a Body) -> bool {
        let mark = self.callbacks.len();
        let falls_through = self.scan_body(body);
        self.callbacks.truncate(mark);
        falls_through
    }

    fn scan_body(&mut self, body: &'a Body) -> bool {
        for instruction in &body.instructions {
            match &instruction.op {
                Statement::Bind { name, init } => {
                    self.expr(init);
                    if self.is_function(init) {
                        // The RHS sees the previous scope. Snapshot the function,
                        // not the source name, before installing a shadow.
                        let immutable = self.callback_lets.get(&init.id).copied() == Some(name.as_str());
                        let target = if immutable {
                            self.callback_target(init)
                        } else {
                            None
                        };
                        self.callbacks.push((name.as_str(), target));
                    }
                }
                Statement::Evaluate(init) => self.expr(init),
                Statement::PropagateResult { success, operand, .. } => {
                    self.expr(operand);
                    if success.returns() { return false; }
                }
                Statement::Assign(store) => {
                    for expr in store.operands() {
                        self.expr(expr);
                    }
                }
                Statement::Spawn(call) => self.call(call, false),
                Statement::Scope(body) => {
                    if !self.body(body) {
                        return false;
                    }
                }
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    self.expr(condition);
                    let truth = known_bool(condition);
                    let true_next = truth != Some(false) && self.body(if_true);
                    let false_next =
                        truth != Some(true) && if_false.as_ref().is_none_or(|body| self.body(body));
                    if !true_next && !false_next {
                        return false;
                    }
                }
                Statement::While {
                    condition, body, ..
                } => {
                    self.expr(condition);
                    if known_bool(condition) != Some(false) {
                        self.body(body);
                    }
                }
                Statement::Range { bounds, body, .. } => {
                    self.expr(&bounds.start);
                    self.expr(&bounds.end);
                    let empty = matches!(
                        (&bounds.start.kind, &bounds.end.kind),
                        (ExprKind::Int(start), ExprKind::Int(end))
                            if !bounds.less_than(*start, *end)
                    );
                    if !empty {
                        self.body(body);
                    }
                }
                Statement::Return(value) => {
                    if let Some(expr) = value {
                        self.expr(expr);
                    }
                    return false;
                }
                Statement::Jump(_) => return false,
            }
        }
        true
    }

    fn call(&mut self, expr: &Expr, enter_body: bool) {
        let Some(plan) = self
            .project
            .resolutions
            .get(expr.id as usize)
            .and_then(|resolution| Call::lower(expr, resolution))
        else {
            return;
        };
        for operand in plan.operands() {
            self.expr(operand);
        }
        if !enter_body {
            return;
        }
        let callee = match plan.target {
            CallTarget::Function {
                module,
                name,
                is_extern: false,
            }
            | CallTarget::Extension { module, name, .. } => {
                self.project.functions.get(&format!("m{module}::{name}"))
            }
            CallTarget::UserMethod { key, .. } => self.project.functions.get(key),
            CallTarget::InterfaceMethod {
                interface,
                method,
                receiver,
            } => self.interface_method(receiver, interface, method),
            // A query invokes its named callback synchronously. Merely
            // evaluating a function reference elsewhere is not a call.
            CallTarget::BuiltinMethod {
                name: "Where" | "Map" | "Any" | "All" | "Count" | "First",
                receiver,
            } => self.query_callback(receiver, plan.arguments()),
            _ => None,
        };
        if let Some(function) = callee.filter(|f| !f.is_async && f.body.is_some()) {
            self.facts.calls.push((function, expr.span));
        }
    }

    fn interface_method(&self, receiver: &Expr, interface: &str, method: &str) -> Option<&'a FnDef> {
        let global = resolved_global(self.project, receiver)?;
        if !matches!(&global.ty, Type::Struct(key) if key == interface) {
            return None;
        }
        let class = self.classes.get(global.key.as_str())?;
        if !class.implements.iter().any(|key| key == interface) {
            return None;
        }
        self.project
            .functions
            .get(&format!("{}::{method}", class.key))
    }

    fn query_callback(&self, receiver: &Expr, args: &[Expr]) -> Option<&'a FnDef> {
        let [callback] = args else { return None };
        if !matches!(
            self.project.types.get(receiver.id as usize)?,
            Type::Array(_) | Type::List(_) | Type::ReadOnlyList(_)
        ) {
            return None;
        }
        // Only an immediately constructed empty sequence is known empty;
        // a stored sequence can have changed through another alias.
        if matches!(&receiver.kind, ExprKind::Array(items) if items.is_empty())
            || matches!(
                self.project.resolutions.get(receiver.id as usize),
                Some(Res::Builtin { name }) if name == "List.New"
            )
        {
            return None;
        }
        self.callback_target(callback)
    }

    fn callback_target(&self, callback: &Expr) -> Option<&'a FnDef> {
        match self.project.resolutions.get(callback.id as usize)? {
            Res::FnRef { module, name } => self.project.functions.get(&format!("m{module}::{name}")),
            Res::None if self.is_function(callback) => {
                let ExprKind::Ident(name) = &callback.kind else {
                    return None;
                };
                self.callbacks
                    .iter()
                    .rev()
                    .find(|(bound, _)| *bound == name.as_str())
                    .and_then(|(_, target)| *target)
            }
            _ => None,
        }
    }

    fn expr(&mut self, expr: &Expr) {
        if let Some(global) = resolved_global(self.project, expr) {
            if requires_initializer(&global.ty) {
                self.facts.reads.push(Read {
                    global,
                    span: expr.span,
                });
            }
            return;
        }
        match &expr.kind {
            ExprKind::Int(_)
            | ExprKind::WideInt(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::BytesLit(_)
            | ExprKind::Ident(_)
            | ExprKind::EnumVariant { .. } => {}
            ExprKind::Str(parts) => {
                for part in parts {
                    if let StrSeg::Expr(expr) = part {
                        self.expr(expr);
                    }
                }
            }
            ExprKind::Unary { expr, .. } | ExprKind::Await(expr) | ExprKind::Cast { expr, .. } => {
                self.expr(expr);
            }
            ExprKind::Binary { op, left, right } => {
                self.expr(left);
                if !matches!(
                    (op, known_bool(left)),
                    (BinOp::And, Some(false)) | (BinOp::Or, Some(true))
                ) {
                    self.expr(right);
                }
            }
            ExprKind::Range {
                start: left,
                end: right,
            }
            | ExprKind::Index {
                base: left,
                index: right,
            } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Call { .. } => self.call(expr, true),
            ExprKind::Field { base, .. } => self.expr(base),
            ExprKind::Match { subject, arms } => {
                self.expr(subject);
                // This is runtime reachability, not exhaustiveness: check_match
                // has already checked every pattern, guard and result.
                let ty = self.project.types.get(subject.id as usize);
                let mut remaining = (ty == Some(&Type::Bool)).then(|| {
                    let truth = known_bool(subject);
                    [truth != Some(true), truth != Some(false)]
                });
                for arm in arms {
                    if remaining == Some([false, false]) {
                        break;
                    }
                    let paths = boolean_paths(&mut remaining, &arm.pattern);
                    if paths.as_deref().is_some_and(|p| !p.contains(&true)) {
                        continue;
                    }
                    arm.pattern.visit(&mut |expr| self.expr(expr));
                    let guard = if let Some(guard) = &arm.guard {
                        self.expr(guard);
                        known_bool(guard)
                    } else {
                        Some(true)
                    };
                    if guard == Some(false) {
                        continue;
                    }
                    self.expr(&arm.result);
                    // An unknown guard can fall through to the next arm.
                    if let (Some(true), Some(paths)) = (guard, paths) {
                        paths.fill(false);
                    }
                }
            }
            ExprKind::Array(items) => {
                for item in items {
                    self.expr(item);
                }
            }
            ExprKind::StructLit { fields, .. } => {
                for (_, expr) in fields {
                    self.expr(expr);
                }
            }
        }
    }
}

/// Select the still-possible subject values (false, true) tested by
/// this arm. None means no proof: scan normally and consume nothing.
fn boolean_paths<'a>(
    remaining: &'a mut Option<[bool; 2]>,
    pattern: &MatchPattern,
) -> Option<&'a mut [bool]> {
    let values = remaining.as_mut()?;
    match pattern {
        MatchPattern::Any => Some(&mut values[..]),
        MatchPattern::Constant(Expr {
            kind: ExprKind::Bool(value),
            ..
        }) => Some(std::slice::from_mut(&mut values[*value as usize])),
        _ => None,
    }
}

fn known_bool(expr: &Expr) -> Option<bool> {
    match &expr.kind {
        ExprKind::Bool(value) => Some(*value),
        ExprKind::Unary {
            op: UnOp::Not,
            expr,
        } => known_bool(expr).map(|value| !value),
        ExprKind::Binary {
            op: BinOp::And,
            left,
            right,
        } => match known_bool(left)? {
            false => Some(false),
            true => known_bool(right),
        },
        ExprKind::Binary {
            op: BinOp::Or,
            left,
            right,
        } => match known_bool(left)? {
            true => Some(true),
            false => known_bool(right),
        },
        _ => None,
    }
}
