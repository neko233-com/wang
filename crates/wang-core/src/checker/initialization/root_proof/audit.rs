//! Private, test-only audit of one correlated cold initializer.
//!
//! The N7 walker still governs operands, normal scope exits, calls and stores.
//! A total checked comparison can split a row. Replays start at the same
//! untouched prefix and spend one permit at that exact checked site. No
//! independently merged receiver/argument values and no assumption at a
//! second or repeated abstract predicate. Neither Ready nor Read commits
//! anything to the prefix, and an incomplete audit discards all its rows.

use super::*;
use crate::ast::ExprId;
use crate::types::IntTy;

const MAX_PREFIX_ROOTS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct BranchSite<'a> {
    id: ExprId,
    span: Span,
    function: &'a str,
}

#[derive(Clone, Copy)]
struct Decision<'a> {
    site: BranchSite<'a>,
    taken: bool,
}

struct CallStep<'a> {
    id: ExprId,
    function: &'a str,
    receiver: &'a str,
    bool_args: Vec<(usize, bool)>,
}

pub(super) struct Choice<'a> {
    replay: Option<Decision<'a>>,
    spent: bool,
    calls: Vec<CallStep<'a>>,
}

impl<'a> Choice<'a> {
    pub(super) fn record_call(
        &mut self,
        function: &'a FnDef,
        receiver: &'a StructDef,
        lexical: &Stores<'a>,
        id: ExprId,
    ) {
        self.calls.push(CallStep {
            id,
            function: &function.key,
            receiver: &receiver.key,
            bool_args: function.params.iter().enumerate().filter_map(|(index, (name, _))| {
                match lexical.get(name.as_str()) {
                    Some(Value::Bool(value)) => Some((index, *value)),
                    _ => None,
                }
            }).collect(),
        });
    }
}

impl<'a> Walker<'a, '_> {
    pub(super) fn audit_condition(
        &mut self, expr: &'a Expr, frame: &Frame<'a>,
    ) -> Proof<'a, Value<'a>> {
        // A default checker build and the ordinary test Prefix never fork.
        if self.choice.is_none() {
            return self.expr(expr, frame);
        }
        let Some((left, right)) = self.total_order(expr) else {
            return self.expr(expr, frame);
        };
        self.step()?;
        let Value::Integer = self.expr(left, frame)? else { return Err(Unproven) };
        let Value::Integer = self.expr(right, frame)? else { return Err(Unproven) };
        let f = frame.function.ok_or(Unproven)?;
        let site = BranchSite { id: expr.id, span: expr.span, function: &f.key };
        let choice = self.choice.as_mut().ok_or(Unproven)?;
        if let Some(decision) = choice.replay {
            if choice.spent || decision.site != site {
                return Err(Unproven);
            }
            choice.spent = true;
            Ok(Value::Bool(decision.taken))
        } else {
            Err(Failure::Split(site))
        }
    }

    fn total_order(&self, guard: &'a Expr) -> Option<(&'a Expr, &'a Expr)> {
        let types = &self.project.types;
        let resolutions = &self.project.resolutions;
        if types.get(guard.id as usize) != Some(&Type::Bool) {
            return None;
        }
        let Res::Compute { op } = resolutions.get(guard.id as usize)? else { return None };
        let Inputs::Binary(BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, left, right) =
            op.bind(guard).ok()? else { return None };
        // Only a direct I32 lexical read and a representable literal,
        // in original operand order. No call, cast, field, global or trap.
        let local = |e: &Expr| matches!(e.kind, ExprKind::Ident(_))
            && matches!(resolutions.get(e.id as usize), Some(Res::None))
            && types.get(e.id as usize) == Some(&Type::Int(IntTy::I32));
        let literal = |e: &Expr| {
            let ExprKind::Int(value) = &e.kind else { return false };
            // Both outcomes are possible for some I32 input. No special
            // truth rule for endpoint comparisons or literal/literal pairs.
            let typed = match types.get(e.id as usize) {
                Some(Type::Int(IntTy::I32)) => true,
                Some(Type::LitInt(settled)) => settled == value,
                _ => false,
            };
            *value > i64::from(i32::MIN) && *value < i64::from(i32::MAX) && typed
        };
        (local(left) && literal(right) || literal(left) && local(right)).then_some((left, right))
    }
}

enum End<'a> {
    Normal { result: Value<'a>, stores: Stores<'a> },
    Read(Blocked<'a>),
}

struct Row<'a> {
    choice: Option<Decision<'a>>,
    calls: Vec<CallStep<'a>>,
    end: End<'a>,
}

enum Attempt<'a> {
    Done(Row<'a>),
    Split(BranchSite<'a>),
    Unknown,
}

enum Audit<'a> {
    Ready(Vec<Row<'a>>),
    // A row with a choice is a may-read, not an observed concrete read.
    Read(Vec<Row<'a>>),
    Unknown,
}

fn attempt<'a>(
    prefix: &Prefix<'a, '_>, slot: &'a GlobalDef, rank: usize, replay: Option<Decision<'a>>,
) -> Attempt<'a> {
    let Some(init) = &slot.init else { return Attempt::Unknown };
    let mut visits = Vec::new();
    let mut walker = Walker {
        project: prefix.project,
        ranks: prefix.ranks,
        rank,
        committed: &prefix.committed,
        staged: Stores::new(),
        stack: Vec::new(),
        remaining: STEPS_PER_ROOT,
        visits: &mut visits,
        choice: Some(Choice { replay, spent: false, calls: Vec::new() }),
    };
    let result = walker.expr(init, &Frame::default());
    let Some(choice) = walker.choice else { return Attempt::Unknown };
    if replay.is_some() && !choice.spent {
        return Attempt::Unknown;
    }
    let end = match result {
        Ok(result) if result.fits(&slot.ty) => End::Normal { result, stores: walker.staged },
        Err(Failure::Blocked(read)) => End::Read(read),
        Err(Failure::Split(site)) if replay.is_none() => return Attempt::Split(site),
        _ => return Attempt::Unknown,
    };
    Attempt::Done(Row { choice: replay, calls: choice.calls, end })
}

fn inspect<'a>(prefix: &Prefix<'a, '_>, slot: &'a GlobalDef, rank: usize) -> Audit<'a> {
    if !prefix.closed || slot.hot || prefix.ranks.get(slot.key.as_str()) != Some(&rank) {
        return Audit::Unknown;
    }
    let rows = match attempt(prefix, slot, rank, None) {
        Attempt::Done(row) => vec![row],
        Attempt::Split(site) => {
            let mut rows = Vec::new();
            for taken in [true, false] {
                let replay = Some(Decision { site, taken });
                let Attempt::Done(row) = attempt(prefix, slot, rank, replay) else {
                    return Audit::Unknown;
                };
                rows.push(row);
            }
            rows
        }
        Attempt::Unknown => return Audit::Unknown,
    };
    if rows.iter().any(|row| matches!(&row.end, End::Read(_))) {
        Audit::Read(rows)
    } else {
        Audit::Ready(rows)
    }
}

// Freshly checked project, not replay data from an archive. Every earlier
// root must be processed in that project's actual ordered rank before audit.
// The observer receives only a shared borrow: branch stores cannot escape.
fn at_root<'a, T>(
    project: &'a CheckedProject,
    key: &str,
    check: impl for<'s, 'r> FnOnce(&'s Prefix<'a, 'r>, &'a GlobalDef, usize) -> T,
) -> Option<T> {
    if project.modules.iter().any(|module| module.ambiguous_link_target) {
        return None;
    }
    let ranks: HashMap<_, _> = project.globals_in_initialization_order().enumerate()
        .map(|(rank, slot)| (slot.key.as_str(), rank)).collect();
    let target = *ranks.get(key)?;
    if target >= MAX_PREFIX_ROOTS {
        return None;
    }
    let mut prefix = Prefix::new(project, &ranks);
    for (rank, slot) in project.globals_in_initialization_order().enumerate().take(target + 1) {
        if rank == target {
            return Some(check(&prefix, slot, rank));
        }
        if slot.hot || prefix.advance(slot, rank).is_some() || !prefix.closed {
            return None;
        }
    }
    None
}

mod tests;
