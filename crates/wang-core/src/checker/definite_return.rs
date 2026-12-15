//! Supplemental return proof, after normal checking of the entire function.
//! No folding, reachability facts or branch omissions are exported to lowering.

use super::initialization::known_bool;
use crate::ast::{Block, Stmt};

// Paths that still need a return. A break bypasses the rest of this block
// and is consumed only by its own loop. None means the proof must stop,
// not that there are no remaining paths.
struct Exits {
    next: bool,
    breaks: bool,
}

const NEXT: Exits = Exits { next: true, breaks: false };
const RETURNED: Exits = Exits { next: false, breaks: false };

pub(super) fn proven(body: &Block) -> bool {
    exits(body).is_some_and(|out| !out.next && !out.breaks)
}

fn exits(block: &Block) -> Option<Exits> {
    let mut out = NEXT;
    for stmt in &block.stmts {
        if !out.next {
            break;
        }
        let paths = match stmt {
            Stmt::Return { value: Some(_), .. } => RETURNED,
            Stmt::Block(inner) => exits(inner)?,
            Stmt::If { cond, then_block, else_block, .. } => {
                let otherwise = || else_block.as_ref().map_or(Some(NEXT), exits);
                match known_bool(cond) {
                    Some(true) => exits(then_block)?,
                    Some(false) => otherwise()?,
                    None => {
                        let yes = exits(then_block)?;
                        let no = otherwise()?;
                        Exits { next: yes.next || no.next, breaks: yes.breaks || no.breaks }
                    }
                }
            }
            Stmt::While { cond, body, .. } => {
                if known_bool(cond)? {
                    let inner = exits(body)?;
                    if inner.next {
                        return None; // A second iteration would need a separate proof.
                    }
                    Exits { next: inner.breaks, breaks: false }
                } else {
                    NEXT
                }
            }
            Stmt::Break(_) => Exits { next: false, breaks: true },
            Stmt::For { .. } | Stmt::Continue(_) | Stmt::Return { value: None, .. } => {
                return None;
            }
            Stmt::Let { .. } | Stmt::Assign { .. } | Stmt::Expr(_) | Stmt::Spawn { .. } => NEXT,
        };
        out.next = paths.next;
        out.breaks |= paths.breaks;
    }
    Some(out)
}
