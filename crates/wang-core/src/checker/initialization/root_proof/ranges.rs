//! Follow a small checked Range in the cold proof, never in the runtime.
//!
//! Only direct, checked signed i32/i64 bounds have exact values here.
//! The induction binding stays abstract. A transfer must target this
//! exact checked range, not a different enclosing scope or function.

use super::{Body, Expr, ExprKind, Flow, Frame, Proof, Res, Stores, Unproven, Value, Walker};
use crate::ir::{Integer, Jump, LoopId, RangeBounds};
use crate::types::IntTy;

pub(super) const MAX_RANGE_ITERATIONS_PER_ROOT: u8 = 8;

impl<'a> Walker<'a, '_> {
    pub(super) fn range(
        &mut self,
        id: LoopId,
        binding: &'a str,
        bounds: &'a RangeBounds,
        body: &'a Body,
        frame: &mut Frame<'a>,
    ) -> Proof<'a, Flow<'a>> {
        let width = bounds.integer;
        if !matches!(width, Integer::Signed(IntTy::I32 | IntTy::I64)) {
            return Err(Unproven);
        }
        // Establish both shapes first. In particular, do not attempt to
        // interpret a call or a different integer width as a range fact.
        let first = self.literal_range_bound(&bounds.start, width).ok_or(Unproven)?;
        let end = self.literal_range_bound(&bounds.end, width).ok_or(Unproven)?;
        // Discharge the existing expression proof in the VM's operand order.
        let Value::Integer = self.expr(&bounds.start, frame)? else { return Err(Unproven) };
        let Value::Integer = self.expr(&bounds.end, frame)? else { return Err(Unproven) };
        if !bounds.less_than(first, end) {
            return Ok(Flow::Next);
        }
        let trips = end.checked_sub(first).ok_or(Unproven)?;
        if trips > i64::from(self.range_iterations) {
            return Err(Unproven);
        }

        let mut cursor = first;
        while bounds.less_than(cursor, end) {
            // Share the per-root cap across nested and sequential ranges,
            // and charge even an empty body to the ordinary step budget.
            self.range_iterations = self.range_iterations.checked_sub(1).ok_or(Unproven)?;
            self.step()?;
            frame.lexical.push(Stores::from([(binding, Value::Integer)]));
            let result = self.body(body, frame);
            frame.lexical.pop();
            match result? {
                Flow::Next => {}
                Flow::Jump(Jump::Continue(target)) if target == id => {}
                Flow::Jump(Jump::Break(target)) if target == id => return Ok(Flow::Next),
                flow @ Flow::Return(_) => return Ok(flow),
                Flow::Jump(_) => return Err(Unproven),
            }
            // The exclusive end is canonical at the checked signed width;
            // when cursor < end the single step is representable there too.
            cursor = cursor.checked_add(1).ok_or(Unproven)?;
        }
        Ok(Flow::Next)
    }

    fn literal_range_bound(&self, expr: &Expr, width: Integer) -> Option<i64> {
        if self.project.types.get(expr.id as usize) != Some(&width.ty())
            || !matches!(self.project.resolutions.get(expr.id as usize), Some(Res::None))
        {
            return None;
        }
        match &expr.kind {
            ExprKind::Int(value) if width.wrap(*value) == *value => Some(*value),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
