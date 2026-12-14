//! Closed loop effects. A guard returns an actual Boolean and may fail;
//! it is not an unconditional edge inferred from a repetition count.
use super::serial::{printed, short, unary};
use super::*;

fn guard(op: &Instruction) -> Option<(&Expr, &Expr)> {
    let Statement::Branch {
        condition,
        if_true,
        if_false: None,
    } = &op.op
    else {
        return None;
    };
    let [panic] = &if_true.instructions[..] else {
        return None;
    };
    Some((condition, eval(panic)?))
}

fn magnitude(p: &CheckedProject, e: &Expr) -> Option<i64> {
    let ExprKind::Int(n) = e.kind else {
        return None;
    };
    (n >= 0 && matches!(p.resolutions.get(e.id as usize), Some(Res::None))).then_some(n)
}

// Both helpers have an ordered fault check. The constants are part of
// the proof, not names or fixed payloads from an individual program.
fn iteration_helper(
    p: &CheckedProject,
    f: &FnDef,
    body: &Body,
    guarded: bool,
) -> Option<(Vec<ExprId>, (i64, i64))> {
    let [a, b, c] = &body.instructions[..] else {
        return None;
    };
    let [x, y, z] = f.params.as_slice() else {
        return None;
    };
    let (flag, index, payload, log, check) = if guarded {
        (&x.0, &y.0, &z.0, a, b)
    } else {
        (&z.0, &x.0, &y.0, b, c)
    };
    let mut ids = Vec::new();
    if !guarded {
        let (test, panic) = guard(a)?;
        let ready = unary(p, test, UnOp::Not)?;
        if local_name(p, ready, &Type::Bool)? != flag.as_str() {
            return None;
        }
        ids.extend([test.id, ready.id]);
        ids.extend(literal(p, panic, "Panic")?);
    }
    let print = eval(log)?;
    let arg = printed(p, print)?;
    if local_name(p, arg, &INT)? != index.as_str() {
        return None;
    }
    ids.extend([print.id, arg.id]);
    let (test, panic) = guard(check)?;
    let (when, epoch) = short(p, test)?;
    let (value, threshold) = binary(p, when, if guarded { BinOp::Eq } else { BinOp::Lt })?;
    let (cursor, tick) = binary(p, epoch, BinOp::Eq)?;
    if local_name(p, value, &INT)? != payload.as_str()
        || local_name(p, cursor, &INT)? != index.as_str()
    {
        return None;
    }
    let at = magnitude(p, tick)?;
    if at >= MAX_RESUME_TRIPS {
        return None;
    }
    ids.extend([
        test.id,
        when.id,
        value.id,
        threshold.id,
        epoch.id,
        cursor.id,
        tick.id,
    ]);
    let threshold = if guarded {
        let n = unary(p, threshold, UnOp::Neg)?;
        ids.push(n.id);
        magnitude(p, n)?.checked_neg()?
    } else {
        magnitude(p, threshold)?
    };
    ids.extend(literal(p, panic, "Panic")?);
    if guarded {
        let Statement::Return(Some(result)) = &c.op else {
            return None;
        };
        let Res::Compute { op } = p.resolutions.get(result.id as usize)? else {
            return None;
        };
        let Inputs::StopOn(true, negated, equal) = op.bind(result).ok()? else {
            return None;
        };
        let ready = unary(p, negated, UnOp::Not)?;
        let (i, limit) = binary(p, equal, BinOp::Eq)?;
        if !matches!(result.kind, ExprKind::Binary { op: BinOp::Or, .. })
            || local_name(p, ready, &Type::Bool)? != flag.as_str()
            || local_name(p, i, &INT)? != index.as_str()
            || local_name(p, limit, &INT)? != payload.as_str()
        {
            return None;
        }
        ids.extend([result.id, negated.id, ready.id, equal.id, i.id, limit.id]);
    }
    Some((ids, (threshold, at)))
}

impl Trace {
    pub(in super::super) fn range_effect(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        index: &str,
        owner: &str,
        flag: &str,
        guarded: bool,
    ) -> Option<(ExprId, (i64, i64))> {
        let (params, ret) = if guarded {
            ([Type::Bool, INT, INT], Type::Bool)
        } else {
            ([INT, INT, Type::Bool], Type::Void)
        };
        let ([a, b, c], _, fault) = self.checked_call(p, e, &params, ret, |f, body| {
            iteration_helper(p, f, body, guarded)
        })?
        else {
            return None;
        };
        let (ready, cursor, get) = if guarded { (a, b, c) } else { (c, a, b) };
        // The counter is an I32 spill. Contextual argument checking has
        // already widened this direct read to the helper's int parameter.
        self.local(p, cursor, &INT, index)?;
        self.local(p, ready, &Type::Bool, flag)?;
        self.arc(p, get, "Get", owner)?;
        Some((cursor.id, fault))
    }

    pub(in super::super) fn range_offset(
        &mut self,
        p: &CheckedProject,
        print: &Expr,
        index: &str,
        width: IntTy,
    ) -> Option<i64> {
        let add = printed(p, print)?;
        let Res::Compute { op } = p.resolutions.get(add.id as usize)? else {
            return None;
        };
        let Inputs::Binary(BinOp::Add, offset, operand) = op.bind(add).ok()? else {
            return None;
        };
        let n = magnitude(p, offset)?;
        if !matches!(add.kind, ExprKind::Binary { op: BinOp::Add, .. })
            || op.integer != Some(Integer::Signed(width))
            || p.types.get(add.id as usize) != Some(&Type::Int(width))
            || p.types.get(offset.id as usize) != Some(&Type::Int(width))
        {
            return None;
        }
        self.ids.extend([print.id, add.id, offset.id]);
        self.local(p, operand, &Type::Int(width), index)?;
        Some(n)
    }

    pub(in super::super) fn range_converge(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        initial: &str,
        done: &str,
        saved: &str,
        held: &str,
    ) -> Option<()> {
        let arg = self.check(p, e, &mut None)?;
        let (both, compare) = short(p, arg)?;
        let (first, last) = short(p, both)?;
        let (value, read) = binary(p, compare, BinOp::Eq)?;
        self.ids.extend([arg.id, both.id, compare.id]);
        self.local(p, first, &Type::Bool, initial)?;
        self.local(p, last, &Type::Bool, done)?;
        self.local(p, value, &INT, saved)?;
        self.arc(p, read, "Get", held)
    }
}
