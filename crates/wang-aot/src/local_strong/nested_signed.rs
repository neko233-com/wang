//! Pair exactly two direct signed checked ranges with one inner Result site.
use super::*;
use wang_core::ir::RangeBounds;

#[derive(Clone, Copy)]
struct Site {
    id: LoopId,
    endpoints: [ExprId; 2],
}

impl Site {
    fn matches(self, id: LoopId, bounds: &RangeBounds) -> bool {
        self.id == id && bounds.integer == Integer::Signed(IntTy::I64)
            && self.endpoints == [bounds.start.id, bounds.end.id]
    }
}

#[derive(Clone, Copy)]
pub(super) struct NestedSigned {
    outer: Site,
    inner: Site,
    source: ExprId,
    operand: ExprId,
}

fn direct_range<'a>(p: &CheckedProject, source: &'a SourceBlock, code: &'a Body)
    -> Option<(Site, &'a str, &'a SourceBlock, &'a Body)>
{
    if source.stmts.len() != code.instructions.len() { return None; }
    let mut ranges = source.stmts.iter().zip(code.instructions.iter())
        .filter(|(_, inst)| matches!(inst.op, Statement::Range { .. }));
    let (Stmt::For { var, start, end, body, .. }, inst) = ranges.next()? else { return None };
    if ranges.next().is_some() { return None; }
    let Statement::Range { id, binding, bounds, body: checked } = &inst.op else { return None };
    let site = Site { id: *id, endpoints: [start.id, end.id] };
    (var == binding && site.matches(*id, bounds)
        && site.endpoints.iter().all(|&expr| p.types.get(expr as usize) == Some(&Type::Int(IntTy::I64))))
        .then_some((site, var.as_str(), body, checked))
}

impl NestedSigned {
    pub(super) fn checked(p: &CheckedProject, source: &SourceBlock, code: &Body) -> Option<Self> {
        let (outer, outer_name, outer_source, outer_code) = direct_range(p, source, code)?;
        let (inner, inner_name, inner_source, inner_code) = direct_range(p, outer_source, outer_code)?;
        if outer.id == inner.id || outer_name == inner_name
            || inner_source.stmts.len() != inner_code.instructions.len()
        {
            return None;
        }
        let mut sites = inner_source.stmts.iter().zip(inner_code.instructions.iter())
            .filter(|(_, inst)| matches!(inst.op, Statement::PropagateResult { .. }));
        let (Stmt::Let { init, mutable: false, .. }, inst) = sites.next()? else { return None };
        if sites.next().is_some() { return None; }
        let Statement::PropagateResult { operand, .. } = &inst.op else { return None };
        let proof = Self { outer, inner, source: init.id, operand: operand.id };
        proof.closed(code).then_some(proof)
    }

    // No indirect loops or third level can enter the newly certified frame.
    // The unchanged Scan still proves every instruction and each owner.
    fn closed(self, code: &Body) -> bool {
        code.instructions.iter().all(|inst| match &inst.op {
            Statement::Range { id, bounds, body, .. } =>
                (self.outer.matches(*id, bounds) || self.inner.matches(*id, bounds)) && self.closed(body),
            Statement::While { .. } => false,
            Statement::Scope(body) => self.closed(body),
            Statement::Branch { if_true, if_false, .. } =>
                self.closed(if_true) && if_false.as_ref().is_none_or(|body| self.closed(body)),
            Statement::PropagateResult { operand, .. } => operand.id == self.operand,
            _ => true,
        })
    }

    pub(super) fn enter(self, parent: RangeContext, id: LoopId, bounds: &RangeBounds)
        -> Option<RangeContext>
    {
        match parent {
            RangeContext::Outside if self.outer.matches(id, bounds) => Some(RangeContext::NestedOuter(id)),
            RangeContext::NestedOuter(outer) if outer == self.outer.id && self.inner.matches(id, bounds) =>
                Some(RangeContext::NestedInner(id)),
            _ => None,
        }
    }

    pub(super) fn propagates(self, inner: LoopId, source: &Expr, operand: &Expr) -> bool {
        self.inner.id == inner && self.source == source.id && self.operand == operand.id
    }
}

#[cfg(test)]
#[path = "nested_signed_tests.rs"]
mod tests;
