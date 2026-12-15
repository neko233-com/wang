//! Authorization only for the unsigned bound reads and one Bool operand of
//! an otherwise independently checked local-strong Result site.
use super::*;
use wang_core::ir::RangeBounds;
use wang_core::types::UIntTy;

#[derive(Clone, Copy)]
pub(super) struct UnsignedRange {
    id: LoopId,
    width: UIntTy,
    start: ExprId,
    end: ExprId,
    site: ExprId,
    helper: ExprId,
    predicate: ExprId,
    arg: usize,
    operands: [ExprId; 2],
}

fn local_read<'a>(p: &CheckedProject, root: &'a Expr, ty: &Type) -> Option<&'a str> {
    let ExprKind::Ident(name) = &root.kind else { return None };
    (p.types.get(root.id as usize) == Some(ty)
        && matches!(p.resolutions.get(root.id as usize), Some(Res::None)))
        .then_some(name.as_str())
}

fn formal(p: &CheckedProject, f: &FnDef, read: &Expr, ty: &Type) -> Option<usize> {
    let name = local_read(p, read, ty)?;
    f.params.iter().position(|(parameter, formal)| parameter.as_str() == name && formal == ty)
}

fn compare<'a>(p: &CheckedProject, expr: &'a Expr) -> Option<[&'a Expr; 2]> {
    if p.types.get(expr.id as usize) != Some(&Type::Bool) { return None; }
    let Res::Compute { op } = p.resolutions.get(expr.id as usize)? else { return None };
    let Inputs::Binary(BinOp::Eq | BinOp::Ne, lhs, rhs) = op.bind(expr).ok()? else { return None };
    Some([lhs, rhs])
}

// The small unsigned subcase has no intermediate lexical scopes. Check every
// potential binder and assignment in its two blocks; Res::None alone would
// not distinguish a formal or cursor from a shadowing local.
fn flat_clear(source: &Stmt, protected: &impl Fn(&str) -> bool) -> bool {
    match source {
        Stmt::Let { name, .. } => !protected(name),
        Stmt::Assign { target, .. } =>
            !matches!(&target.kind, ExprKind::Ident(name) if protected(name)),
        Stmt::Expr(_) | Stmt::Return { .. } | Stmt::Break(_) | Stmt::Continue(_) => true,
        _ => false,
    }
}

impl UnsignedRange {
    pub(super) fn checked(p: &CheckedProject, f: &FnDef, source: &SourceBlock, body: &Body)
        -> Option<Self>
    {
        if source.stmts.len() != body.instructions.len() { return None; }
        let mut ranges = source.stmts.iter().zip(body.instructions.iter()).enumerate()
            .filter(|(_, (_, inst))| matches!(inst.op, Statement::Range { .. }));
        let (range_index, (outer, range)) = ranges.next()?;
        if ranges.next().is_some() { return None; }
        let Stmt::For { var, start, end, body: inner, .. } = outer else { return None };
        let Statement::Range { id, binding, bounds, body: checked_inner } = &range.op
            else { return None };
        let Integer::Unsigned(width @ (UIntTy::U32 | UIntTy::U64)) = bounds.integer
            else { return None };
        let ty = Type::UInt(width);
        if var != binding || start.id != bounds.start.id || end.id != bounds.end.id
            || inner.stmts.len() != checked_inner.instructions.len()
            || f.params.iter().any(|(name, t)| name == var || (!scalar(t) && *t != ty))
        {
            return None;
        }
        let protected = |name: &str| name == var.as_str() ||
            f.params.iter().any(|(param, t)| param.as_str() == name && *t == ty);
        if !source.stmts.iter().enumerate().all(|(i, stmt)| i == range_index || flat_clear(stmt, &protected))
            || !inner.stmts.iter().all(|stmt| flat_clear(stmt, &protected))
        {
            return None;
        }
        let start_formal = formal(p, f, &bounds.start, &ty)?;
        let end_formal = formal(p, f, &bounds.end, &ty)?;
        let mut sites = inner.stmts.iter().zip(checked_inner.instructions.iter())
            .filter(|(_, inst)| matches!(inst.op, Statement::PropagateResult { .. }));
        let (Stmt::Let { init, mutable: false, .. }, inst) = sites.next()? else { return None };
        if sites.next().is_some() { return None; }
        let Statement::PropagateResult { operand, .. } = &inst.op else { return None };
        let call = Call::lower(operand, p.resolutions.get(operand.id as usize)?)?;
        if !matches!(call.target, CallTarget::Function { is_extern: false, .. }) { return None; }
        let mut comparisons = call.arguments().iter().enumerate().filter_map(|(ordinal, arg)| {
            let [lhs, rhs] = compare(p, arg)?;
            let peer = match (local_read(p, lhs, &ty)? == var.as_str(), local_read(p, rhs, &ty)? == var.as_str()) {
                (true, false) => formal(p, f, rhs, &ty)?,
                (false, true) => formal(p, f, lhs, &ty)?,
                _ => return None,
            };
            Some((ordinal, arg.id, [lhs.id, rhs.id], peer))
        });
        let (arg, predicate, operands, peer) = comparisons.next()?;
        if comparisons.next().is_some() || f.params.iter().enumerate().any(|(slot, (_, t))|
            *t == ty && ![start_formal, end_formal, peer].contains(&slot))
        {
            return None;
        }
        Some(Self {
            id: *id, width, start: start.id, end: end.id, site: init.id, helper: operand.id,
            predicate, arg, operands,
        })
    }

    pub(super) fn bounds(self, id: LoopId, bounds: &RangeBounds) -> bool {
        id == self.id && bounds.integer == Integer::Unsigned(self.width)
            && bounds.start.id == self.start && bounds.end.id == self.end
    }

    pub(super) fn predicate(self, p: &CheckedProject, id: LoopId, site: &Expr, helper: &Expr,
        index: usize, arg: &Expr) -> bool
    {
        id == self.id && site.id == self.site && helper.id == self.helper
            && index == self.arg && arg.id == self.predicate
            && compare(p, arg).is_some_and(|[lhs, rhs]| [lhs.id, rhs.id] == self.operands)
    }
}

#[cfg(test)]
#[path = "unsigned_range_tests.rs"]
mod tests;
