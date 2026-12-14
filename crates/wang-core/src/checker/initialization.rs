//! A cold initializer must not read a required-initializer global before its
//! own initializer has finished. Follow resolved synchronous Wang calls only;
//! indirect/host effects and detached bodies are not inferred here.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet, VecDeque};

use crate::ast::{BinOp, Expr, ExprKind, StrSeg, UnOp};
use crate::ir::{executable_body, Body, Call, CallTarget, Statement};
use crate::source::{Diagnostic, Span};
use crate::types::Type;

use super::{CheckedProject, FnDef, GlobalDef, Res};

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

// Mirrors today's VM and native initializer schedule. Module discovery IDs
// are not stable source identities or a language-level import-order promise.
fn schedule_key(global: &GlobalDef) -> (Reverse<usize>, u32) {
    (Reverse(global.module), global.span.start)
}

pub(super) fn check(project: &CheckedProject) -> Vec<Diagnostic> {
    if !project
        .globals
        .values()
        .any(|g| requires_initializer(&g.ty))
    {
        return vec![];
    }
    let mut globals: Vec<_> = project.globals.values().collect();
    globals.sort_by(|a, b| {
        schedule_key(a)
            .cmp(&schedule_key(b))
            .then_with(|| a.key.cmp(&b.key))
    });
    let mut diagnostics = Vec::new();
    let mut functions = HashMap::new();
    for global in globals {
        let Some(init) = &global.init else { continue };
        let mut scan = Scan::new(project);
        scan.expr(init);
        let blocked = |read: &&Read<'_>| schedule_key(read.global) >= schedule_key(global);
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
                    let mut scan = Scan::new(project);
                    if let Ok(Some(body)) = executable_body(project, function) {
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

struct Scan<'a> {
    project: &'a CheckedProject,
    facts: Facts<'a>,
}

impl<'a> Scan<'a> {
    fn new(project: &'a CheckedProject) -> Self {
        Self {
            project,
            facts: Facts::default(),
        }
    }

    /// Return whether this lexical body may fall through.
    fn body(&mut self, body: &Body) -> bool {
        for instruction in &body.instructions {
            match &instruction.op {
                Statement::Bind { init, .. } | Statement::Evaluate(init) => self.expr(init),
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
            _ => None,
        };
        if let Some(function) = callee.filter(|f| !f.is_async && f.body.is_some()) {
            self.facts.calls.push((function, expr.span));
        }
    }

    fn expr(&mut self, expr: &Expr) {
        if let Some(Res::Global { module, name }) = self.project.resolutions.get(expr.id as usize) {
            if let Some(global) = self.project.globals.get(&format!("m{module}::{name}")) {
                if requires_initializer(&global.ty) {
                    self.facts.reads.push(Read {
                        global,
                        span: expr.span,
                    });
                }
            }
            return;
        }
        match &expr.kind {
            ExprKind::Int(_)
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
                for arm in arms {
                    arm.pattern.visit(&mut |expr| self.expr(expr));
                    if let Some(guard) = &arm.guard {
                        self.expr(guard);
                        if known_bool(guard) == Some(false) {
                            continue;
                        }
                    }
                    self.expr(&arm.result);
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
