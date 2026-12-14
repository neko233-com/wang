//! Verify the ordered projection-dependent score and two progress effects.
//! These execute only in an admitted step, never in target selection.
use super::serial::{number, unary};
use super::*;

fn score(p: &CheckedProject, f: &FnDef, body: &Body) -> Option<(Vec<ExprId>, i64)> {
    let [choose, otherwise] = &body.instructions[..] else {
        return None;
    };
    let Statement::Branch {
        condition,
        if_true,
        if_false: None,
    } = &choose.op
    else {
        return None;
    };
    let [yes] = &if_true.instructions[..] else {
        return None;
    };
    if local_name(p, condition, &Type::Bool)? != f.params[0].0.as_str() {
        return None;
    }
    let mut ids = vec![condition.id];
    let mut magnitude = None;
    for (arm, operator) in [(yes, BinOp::Add), (otherwise, BinOp::Sub)] {
        let Statement::Return(Some(value)) = &arm.op else {
            return None;
        };
        let Res::Compute { op } = p.resolutions.get(value.id as usize)? else {
            return None;
        };
        let Inputs::Binary(actual, left, cursor) = op.bind(value).ok()? else {
            return None;
        };
        if actual != operator
            || !matches!(value.kind,ExprKind::Binary{op,..} if op==operator)
            || op.integer != Some(Integer::Signed(IntTy::I64))
            || p.types.get(value.id as usize) != Some(&INT)
            || p.types.get(left.id as usize) != Some(&INT)
            || local_name(p, cursor, &INT)? != f.params[1].0.as_str()
        {
            return None;
        }
        ids.extend([value.id, left.id, cursor.id]);
        let absolute = if operator == BinOp::Sub {
            let n = unary(p, left, UnOp::Neg)?;
            ids.push(n.id);
            n
        } else {
            left
        };
        let ExprKind::Int(n) = absolute.kind else {
            return None;
        };
        // The largest cursor is three. Validate the two signed branches
        // symmetrically without fixing the source's choice of magnitude.
        if !(0..=i64::from(i32::MAX) - 3).contains(&n)
            || !number(p, absolute, n)
            || p.types.get(absolute.id as usize) != Some(&INT)
            || magnitude.is_some_and(|prior| prior != n)
        {
            return None;
        }
        magnitude = Some(n);
    }
    Some((ids, magnitude?))
}

fn progress(p: &CheckedProject, f: &FnDef, body: &Body, first: i64) -> Option<(Vec<ExprId>, ())> {
    let [after_first, after_last] = &body.instructions[..] else {
        return None;
    };
    let mut ids = Vec::new();
    for (step, tick) in [(after_first, first), (after_last, 3)] {
        let Statement::Branch {
            condition,
            if_true,
            if_false: None,
        } = &step.op
        else {
            return None;
        };
        let [message] = &if_true.instructions[..] else {
            return None;
        };
        let (cursor, epoch) = binary(p, condition, BinOp::Eq)?;
        if local_name(p, cursor, &INT)? != f.params[0].0.as_str()
            || !number(p, epoch, tick)
            || p.types.get(epoch.id as usize) != Some(&INT)
        {
            return None;
        }
        ids.extend([condition.id, cursor.id, epoch.id]);
        ids.extend(literal(p, eval(message)?, "Io.Println")?);
    }
    Some((ids, ()))
}

impl Trace {
    pub(in super::super) fn parity_score(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        flag: &str,
        counter: &str,
    ) -> Option<i64> {
        let ([ready, index], _, magnitude) =
            self.checked_call(p, e, &[Type::Bool, INT], INT, |f, b| score(p, f, b))?
        else {
            return None;
        };
        self.local(p, ready, &Type::Bool, flag)?;
        self.local(p, index, &INT, counter)?;
        Some(magnitude)
    }

    pub(in super::super) fn parity_mark(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        counter: &str,
        first: i64,
    ) -> Option<()> {
        let ([index], _, ()) =
            self.checked_call(p, e, &[INT], Type::Void, |f, b| progress(p, f, b, first))?
        else {
            return None;
        };
        self.local(p, index, &INT, counter)
    }
}
