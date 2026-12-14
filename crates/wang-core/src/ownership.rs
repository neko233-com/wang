//! Opt-in ownership analysis ("owned" memory mode).
//!
//! The default runtime is reference counted with cycle collection. Games and
//! other latency-sensitive programs can opt into a single-owner model with
//! `wang check --ownership`, which statically rejects the two mistakes that
//! make GC-free code unsafe:
//!
//! 1. using a value after it was moved (`E_MOVE_USE`);
//! 2. returning a borrow of a local (`E_BORROW_ESCAPE`, reserved).
//!
//! Design goals (see `docs/ownership-model.md`):
//!
//! * no lifetime annotations — regions are irrelevant to the programmer;
//! * moves are visible at the statement that performs them (`let b = a`);
//! * parameters are borrowed read-only by default, so passing a value never
//!   silently invalidates the caller's binding;
//! * owned values never outlive their frame unless returned or stored into an
//!   arena that the caller owns.
//!
//! The analysis is deliberately conservative: a move inside one branch of an
//! `if` marks the value moved after the `if`, because the compiler cannot know
//! which branch ran. False positives are always reported as errors, never
//! silently ignored.

use std::collections::HashSet;
use std::sync::Arc;

use crate::ast::{Block, Expr, ExprKind, Stmt, StrSeg};
use crate::checker::{CheckedProject, StructDef};
use crate::source::{Diagnostic, SourceFile};
use crate::types::Type;

/// Stable diagnostic code for "value used after it was moved".
pub const E_MOVE_USE: &str = "E_MOVE_USE";
/// Reserved for borrows that outlive their owner (not emitted yet).
pub const E_BORROW_ESCAPE: &str = "E_BORROW_ESCAPE";

#[derive(Clone, Default)]
struct FnState {
    owning: HashSet<String>,
    moved: HashSet<String>,
}

impl FnState {
    fn is_owning(&self, name: &str) -> bool {
        self.owning.contains(name)
    }

    fn mark_moved(&mut self, name: &str) {
        if self.is_owning(name) {
            self.moved.insert(name.to_string());
        }
    }

    fn redefine(&mut self, name: &str, owning: bool) {
        self.moved.remove(name);
        if owning {
            self.owning.insert(name.to_string());
        } else {
            self.owning.remove(name);
        }
    }

    fn merge(&mut self, other: &FnState) {
        // Conservative: any branch that moved a value marks it moved after the
        // join, so a use-after-move can never slip through unnoticed.
        self.moved.extend(other.moved.iter().cloned());
        self.owning.extend(other.owning.iter().cloned());
    }
}

/// Run the owned-mode analysis over an already checked project.
///
/// Returns one diagnostic per violation. An empty vector means the program is
/// safe under the single-owner model as understood by this analysis version.
pub fn check(project: &CheckedProject) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let mut keys: Vec<&String> = project.functions.keys().collect();
    keys.sort();
    for key in keys {
        let Some(def) = project.functions.get(key) else {
            continue;
        };
        let Some(body) = &def.body else {
            continue;
        };
        let Some(module) = project.modules.get(def.module) else {
            continue;
        };
        let mut state = FnState::default();
        for (name, _ty) in &def.params {
            // Parameters are borrowed read-only by default, so they are not
            // owning bindings and cannot be moved.
            state.owning.remove(name);
        }
        check_block(project, body, &mut state, &module.source, &mut diagnostics);
    }
    diagnostics
}

fn check_block(
    project: &CheckedProject,
    block: &Block,
    state: &mut FnState,
    file: &Arc<SourceFile>,
    out: &mut Vec<Diagnostic>,
) {
    for stmt in &block.stmts {
        check_stmt(project, stmt, state, file, out);
    }
}

fn check_stmt(
    project: &CheckedProject,
    stmt: &Stmt,
    state: &mut FnState,
    file: &Arc<SourceFile>,
    out: &mut Vec<Diagnostic>,
) {
    match stmt {
        Stmt::Let { name, init, .. } => {
            let owning = is_owning_expr(project, init);
            check_transfer(project, init, state, file, out);
            state.redefine(name, owning);
        }
        Stmt::Assign { target, value, .. } => {
            // The target is a write, not a read: `x = y` does not use `x`.
            if let ExprKind::Field { base, .. } = &target.kind {
                check_expr(project, base, state, file, out);
            } else if let ExprKind::Index { base, index } = &target.kind {
                check_expr(project, base, state, file, out);
                check_expr(project, index, state, file, out);
            }
            let owning = is_owning_expr(project, value);
            check_transfer(project, value, state, file, out);
            if let ExprKind::Ident(name) = &target.kind {
                state.redefine(name, owning);
            }
        }
        Stmt::Expr(expr) => check_expr(project, expr, state, file, out),
        Stmt::If {
            cond,
            then_block,
            else_block,
            ..
        } => {
            check_expr(project, cond, state, file, out);
            let mut then_state = FnState {
                owning: state.owning.clone(),
                moved: state.moved.clone(),
            };
            check_block(project, then_block, &mut then_state, file, out);
            let mut merged = then_state;
            if let Some(else_block) = else_block {
                let mut else_state = FnState {
                    owning: state.owning.clone(),
                    moved: state.moved.clone(),
                };
                check_block(project, else_block, &mut else_state, file, out);
                merged.merge(&else_state);
            }
            state.moved = merged.moved;
        }
        Stmt::While { cond, body, .. } => {
            check_expr(project, cond, state, file, out);
            let mut body_state = FnState {
                owning: state.owning.clone(),
                moved: state.moved.clone(),
            };
            check_block(project, body, &mut body_state, file, out);
            state.merge(&body_state);
        }
        Stmt::For {
            var,
            start,
            end,
            body,
            ..
        } => {
            check_expr(project, start, state, file, out);
            check_expr(project, end, state, file, out);
            let mut body_state = FnState {
                owning: state.owning.clone(),
                moved: state.moved.clone(),
            };
            body_state.redefine(var, false);
            check_block(project, body, &mut body_state, file, out);
            state.merge(&body_state);
        }
        Stmt::Return { value, .. } => {
            if let Some(value) = value {
                // Returning an owned local hands ownership to the caller.
                if moved_ident(value).is_none() {
                    check_expr(project, value, state, file, out);
                }
            }
        }
        Stmt::Spawn { call, .. } => check_expr(project, call, state, file, out),
        Stmt::Block(block) => {
            let mut inner = FnState {
                owning: state.owning.clone(),
                moved: state.moved.clone(),
            };
            check_block(project, block, &mut inner, file, out);
            state.merge(&inner);
        }
        Stmt::Break(_) | Stmt::Continue(_) => {}
    }
}

// Only the selected result transfers ownership. Check possible transfers
// independently and merge after the match, not between sibling arms.
fn check_transfer(
    project: &CheckedProject,
    expr: &Expr,
    state: &mut FnState,
    file: &Arc<SourceFile>,
    out: &mut Vec<Diagnostic>,
) {
    if let ExprKind::Match { subject, arms } = &expr.kind {
        check_expr(project, subject, state, file, out);
        let mut merged = state.clone();
        for arm in arms {
            let mut branch = state.clone();
            if let Some(guard) = &arm.guard { check_expr(project, guard, &mut branch, file, out); }
            check_transfer(project, &arm.result, &mut branch, file, out);
            merged.merge(&branch);
        }
        *state = merged;
    } else if let Some(name) = moved_ident(expr) {
        use_value(project, name, expr, state, file, out);
        state.mark_moved(name);
    } else {
        check_expr(project, expr, state, file, out);
    }
}

fn check_expr(
    project: &CheckedProject,
    expr: &Expr,
    state: &mut FnState,
    file: &Arc<SourceFile>,
    out: &mut Vec<Diagnostic>,
) {
    match &expr.kind {
        ExprKind::Ident(name) => use_value(project, name, expr, state, file, out),
        ExprKind::Match { subject, arms } => {
            check_expr(project, subject, state, file, out);
            for arm in arms {
                if let Some(guard) = &arm.guard { check_expr(project, guard, state, file, out); }
                check_expr(project, &arm.result, state, file, out);
            }
        }
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::BytesLit(_)
        | ExprKind::EnumVariant { .. } => {}
        ExprKind::Str(segments) => {
            for seg in segments {
                if let StrSeg::Expr(inner) = seg {
                    check_expr(project, inner, state, file, out);
                }
            }
        }
        ExprKind::Unary { expr, .. } | ExprKind::Await(expr) | ExprKind::Cast { expr, .. } => {
            check_expr(project, expr, state, file, out);
        }
        ExprKind::Binary { left, right, .. } | ExprKind::Range { start: left, end: right } => {
            check_expr(project, left, state, file, out);
            check_expr(project, right, state, file, out);
        }
        ExprKind::Call { callee, args } => {
            check_expr(project, callee, state, file, out);
            for arg in args {
                // Parameters are borrowed by default, so passing a value does
                // not move it. Escaping a local into a container is caught by
                // the dedicated arena rules (planned).
                check_expr(project, arg, state, file, out);
            }
        }
        ExprKind::Field { base, .. } => check_expr(project, base, state, file, out),
        ExprKind::Index { base, index } => {
            check_expr(project, base, state, file, out);
            check_expr(project, index, state, file, out);
        }
        ExprKind::Array(items) => {
            for item in items {
                check_expr(project, item, state, file, out);
            }
        }
        ExprKind::StructLit { fields, .. } => {
            for (_, value) in fields {
                check_expr(project, value, state, file, out);
            }
        }
    }
}

/// Report `E_MOVE_USE` when `name` has already been moved in this function.
fn use_value(
    _project: &CheckedProject,
    name: &str,
    expr: &Expr,
    state: &FnState,
    file: &Arc<SourceFile>,
    out: &mut Vec<Diagnostic>,
) {
    if state.moved.contains(name) {
        let mut diag = Diagnostic::error_code(
            Some(file.clone()),
            expr.span,
            E_MOVE_USE,
            format!(
                "use of moved value `{name}`: owned mode gives every object a single owner"
            ),
        );
        diag.notes.push(
            "fix: keep one binding per object, or return it to the caller instead of keeping a copy"
                .to_string(),
        );
        out.push(diag);
    }
}

fn moved_ident(expr: &Expr) -> Option<&str> {
    if let ExprKind::Ident(name) = &expr.kind {
        Some(name.as_str())
    } else {
        None
    }
}

fn is_owning_expr(project: &CheckedProject, expr: &Expr) -> bool {
    match project.types.get(expr.id as usize) {
        Some(Type::Struct(key)) => !project.structs.get(key).is_some_and(|def| def.is_value),
        Some(Type::List(_))
        | Some(Type::Map(_, _))
        | Some(Type::Set(_))
        | Some(Type::Queue(_))
        | Some(Type::Json) => true,
        _ => false,
    }
}

/// Classes are owning handles, even without methods. Value structs copy.
pub fn is_owning_struct(project: &CheckedProject, name: &str) -> bool {
    project
        .structs
        .values()
        .any(|def: &StructDef| !def.is_value && (def.name == name || def.key == name))
}
