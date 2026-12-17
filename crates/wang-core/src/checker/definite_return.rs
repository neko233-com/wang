//! Supplemental return proof, after normal checking of the entire function.
//! No folding, reachability facts or branch omissions are exported to lowering.

use super::{initialization::{enters_literal_range, known_bool}, Res};
use crate::{ast::{Block, ExprKind, Stmt}, ir::{Integer, RangeBounds}, types::Type};

// Paths that still need a return. A break bypasses the rest of this block
// and is consumed only by its own loop. None means the proof must stop,
// not that there are no remaining paths.
struct Exits {
    next: bool,
    breaks: bool,
}

const NEXT: Exits = Exits { next: true, breaks: false };
const RETURNED: Exits = Exits { next: false, breaks: false };

pub(super) fn proven(body: &Block, types: &[Type], resolutions: &[Res]) -> bool {
    exits(body, types, resolutions).is_some_and(|out| !out.next && !out.breaks)
}

fn exits(block: &Block, types: &[Type], resolutions: &[Res]) -> Option<Exits> {
    let mut out = NEXT;
    for stmt in &block.stmts {
        if !out.next {
            break;
        }
        let paths = match stmt {
            Stmt::Return { value: Some(_), .. } => RETURNED,
            Stmt::Block(inner) => exits(inner, types, resolutions)?,
            Stmt::If { cond, then_block, else_block, .. } => {
                let otherwise = || else_block.as_ref().map_or(Some(NEXT), |b| exits(b, types, resolutions));
                match known_bool(cond) {
                    Some(true) => exits(then_block, types, resolutions)?,
                    Some(false) => otherwise()?,
                    None => {
                        let yes = exits(then_block, types, resolutions)?;
                        let no = otherwise()?;
                        Exits { next: yes.next || no.next, breaks: yes.breaks || no.breaks }
                    }
                }
            }
            Stmt::While { cond, body, .. } => {
                if known_bool(cond)? {
                    let inner = exits(body, types, resolutions)?;
                    if inner.next {
                        return None; // A second iteration would need a separate proof.
                    }
                    Exits { next: inner.breaks, breaks: false }
                } else {
                    NEXT
                }
            }
            Stmt::For { start, end, body, .. } => {
                // The existing checked range contract requires the exact same
                // normalized integer representation at both endpoints. Only
                // cloned literal leaves are allowed into this proof.
                if !matches!((&start.kind, &end.kind), (ExprKind::Int(_), ExprKind::Int(_))) {
                    return None;
                }
                let integer = types.get(start.id as usize).and_then(Integer::of)
                    .filter(|ty| types.get(end.id as usize) == Some(&ty.ty()))?;
                let bounds = RangeBounds { start: start.clone(), end: end.clone(), integer };
                if !enters_literal_range(types, resolutions, &bounds) {
                    return None;
                }
                let first = exits(body, types, resolutions)?;
                if first.next || first.breaks {
                    return None;
                }
                RETURNED
            }
            Stmt::Break(_) => Exits { next: false, breaks: true },
            Stmt::Continue(_) | Stmt::Return { value: None, .. } => {
                return None;
            }
            Stmt::Let { .. } | Stmt::Assign { .. } | Stmt::Expr(_) | Stmt::Spawn { .. } => NEXT,
        };
        out.next = paths.next;
        out.breaks |= paths.breaks;
    }
    Some(out)
}
