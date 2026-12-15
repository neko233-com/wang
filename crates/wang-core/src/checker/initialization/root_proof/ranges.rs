//! Follow a small checked Range in the cold proof, never in the runtime.
//!
//! Only direct, checked i64 start/end literals have exact values here.
//! The induction binding uses the existing abstract Integer fact; this
//! does not add arithmetic folding, branch inference or jump semantics.

use super::{Body, Expr, ExprKind, Frame, Proof, Res, Stores, Unproven, Value, Walker};
use crate::ir::{Integer, RangeBounds};
use crate::types::IntTy;

pub(super) const MAX_RANGE_ITERATIONS_PER_ROOT: u8 = 8;

impl<'a> Walker<'a, '_> {
    pub(super) fn range(
        &mut self,
        binding: &'a str,
        bounds: &'a RangeBounds,
        body: &'a Body,
        frame: &mut Frame<'a>,
    ) -> Proof<'a, Option<Value<'a>>> {
        if bounds.integer != Integer::Signed(IntTy::I64) {
            return Err(Unproven);
        }
        // Establish both shapes first. In particular, do not attempt to
        // interpret a call or a different integer width as a range fact.
        let first = self.literal_i64(&bounds.start).ok_or(Unproven)?;
        let end = self.literal_i64(&bounds.end).ok_or(Unproven)?;
        // Discharge the existing expression proof in the VM's operand order.
        let Value::Integer = self.expr(&bounds.start, frame)? else { return Err(Unproven) };
        let Value::Integer = self.expr(&bounds.end, frame)? else { return Err(Unproven) };
        if !bounds.less_than(first, end) {
            return Ok(None);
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
            if let Some(value) = result? {
                return Ok(Some(value));
            }
            // The exclusive signed bound proves this step cannot wrap.
            cursor = cursor.checked_add(1).ok_or(Unproven)?;
        }
        Ok(None)
    }

    fn literal_i64(&self, expr: &Expr) -> Option<i64> {
        if self.project.types.get(expr.id as usize) != Some(&Integer::Signed(IntTy::I64).ty())
            || !matches!(self.project.resolutions.get(expr.id as usize), Some(Res::None))
        {
            return None;
        }
        match &expr.kind {
            ExprKind::Int(value) => Some(*value),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
