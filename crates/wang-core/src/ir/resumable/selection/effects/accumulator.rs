//! Closed effects for the two single-accumulator kernels. Validate each
//! helper's executable and freshly lowered bodies at its actual call.
use super::serial::{printed, short};
use super::*;
use crate::types::UIntTy;

const BYTE: Type = Type::UInt(UIntTy::U8);
const INDEX: Type = Type::Int(IntTy::I32);

fn returned(op: &Instruction) -> Option<&Expr> {
    let Statement::Return(Some(value)) = &op.op else {
        return None;
    };
    Some(value)
}

fn natural(p: &CheckedProject, e: &Expr, ty: &Type) -> Option<i64> {
    let ExprKind::Int(value) = e.kind else {
        return None;
    };
    (value >= 0
        && Integer::of(ty).is_some_and(|width| match width {
            Integer::Signed(t) => value <= t.max(),
            Integer::Unsigned(t) => (value as u64) <= t.max(),
        })
        && p.types.get(e.id as usize) == Some(ty)
        && matches!(p.resolutions.get(e.id as usize), Some(Res::None)))
    .then_some(value)
}

// Coercion of a helper's return expression is not evidence for the
// actual operator width. Check the bound arithmetic instruction as well.
fn increment<'a>(
    p: &CheckedProject,
    e: &'a Expr,
    name: &str,
    ty: &Type,
) -> Option<(&'a Expr, &'a Expr, i64)> {
    let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
        return None;
    };
    let Inputs::Binary(BinOp::Add, read, amount) = op.bind(e).ok()? else {
        return None;
    };
    if !matches!(e.kind, ExprKind::Binary { op: BinOp::Add, .. })
        || op.integer != Integer::of(ty)
        || p.types.get(e.id as usize) != Some(ty)
        || local_name(p, read, ty)? != name
    {
        return None;
    }
    Some((read, amount, natural(p, amount, ty)?))
}

fn divisor(p: &CheckedProject, f: &FnDef, body: &Body) -> Option<(Vec<ExprId>, i64)> {
    let [test, last] = &body.instructions[..] else {
        return None;
    };
    let Statement::Branch {
        condition,
        if_true,
        if_false: None,
    } = &test.op
    else {
        return None;
    };
    let [fault] = &if_true.instructions[..] else {
        return None;
    };
    let zero = returned(fault)?;
    let one = returned(last)?;
    let (negative, epoch) = short(p, condition)?;
    let (payload, threshold) = binary(p, negative, BinOp::Lt)?;
    let (index, tick) = binary(p, epoch, BinOp::Eq)?;
    let at = natural(p, tick, &INT)?;
    if at >= MAX_RESUME_TRIPS
        || natural(p, threshold, &INT)? != 0
        || natural(p, zero, &BYTE)? != 0
        || natural(p, one, &BYTE)? != 1
        || local_name(p, payload, &INT)? != f.params[0].0.as_str()
        || local_name(p, index, &INT)? != f.params[1].0.as_str()
    {
        return None;
    }
    Some((
        vec![
            condition.id,
            negative.id,
            payload.id,
            threshold.id,
            epoch.id,
            index.id,
            tick.id,
            zero.id,
            one.id,
        ],
        at,
    ))
}

fn stopping(p: &CheckedProject, f: &FnDef, body: &Body) -> Option<(Vec<ExprId>, ())> {
    let [log, exit] = &body.instructions[..] else {
        return None;
    };
    let print = eval(log)?;
    let arg = printed(p, print)?;
    let test = returned(exit)?;
    let (index, limit) = binary(p, test, BinOp::Eq)?;
    if local_name(p, arg, &INT)? != f.params[0].0.as_str()
        || local_name(p, index, &INT)? != f.params[0].0.as_str()
        || local_name(p, limit, &INT)? != f.params[1].0.as_str()
    {
        return None;
    }
    Some((vec![print.id, arg.id, test.id, index.id, limit.id], ()))
}

impl Trace {
    pub(in super::super) fn byte_constant<'a>(
        &mut self,
        p: &'a CheckedProject,
        e: &Expr,
    ) -> Option<(u8, &'a str)> {
        let (_, key, n) = self.checked_call(p, e, &[], BYTE, |_, body| {
            let [ret] = &body.instructions[..] else {
                return None;
            };
            let value = returned(ret)?;
            Some((
                vec![value.id],
                u8::try_from(natural(p, value, &BYTE)?).ok()?,
            ))
        })?;
        Some((n, key))
    }

    pub(in super::super) fn byte_advance(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        sum: &str,
    ) -> Option<u8> {
        let ([arg], _, amount) = self.checked_call(p, e, &[BYTE], BYTE, |f, body| {
            let [ret] = &body.instructions[..] else {
                return None;
            };
            let value = returned(ret)?;
            let (read, add, n) = increment(p, value, &f.params[0].0, &BYTE)?;
            Some((vec![value.id, read.id, add.id], u8::try_from(n).ok()?))
        })?
        else {
            return None;
        };
        self.local(p, arg, &BYTE, sum)?;
        Some(amount)
    }

    pub(in super::super) fn byte_divisor(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        local: &str,
        index: &str,
    ) -> Option<i64> {
        let ([read, cursor], _, at) =
            self.checked_call(p, e, &[INT, INT], BYTE, |f, b| divisor(p, f, b))?
        else {
            return None;
        };
        self.arc(p, read, "Get", local)?;
        self.local(p, cursor, &INT, index)?;
        Some(at)
    }

    pub(in super::super) fn byte_stop(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        index: &str,
        local: &str,
    ) -> Option<ExprId> {
        let ([cursor, read], _, ()) =
            self.checked_call(p, e, &[INT, INT], Type::Bool, |f, b| stopping(p, f, b))?
        else {
            return None;
        };
        self.local(p, cursor, &INT, index)?;
        self.arc(p, read, "Get", local)?;
        Some(cursor.id)
    }

    pub(in super::super) fn print_number(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        ty: &Type,
        name: &str,
    ) -> Option<()> {
        let arg = printed(p, e)?;
        self.ids.push(e.id);
        self.local(p, arg, ty, name)
    }

    pub(in super::super) fn check_booleans(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        first: &str,
        last: &str,
        key: &mut Option<String>,
    ) -> Option<()> {
        let expr = self.check(p, e, key)?;
        let (a, b) = short(p, expr)?;
        self.ids.push(expr.id);
        self.local(p, a, &Type::Bool, first)?;
        self.local(p, b, &Type::Bool, last)
    }

    pub(in super::super) fn signed_add(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        index: &str,
    ) -> Option<i64> {
        let (cursor, amount, n) = increment(p, e, index, &INDEX)?;
        self.ids.extend([e.id, cursor.id, amount.id]);
        Some(n)
    }

    pub(in super::super) fn signed_condition(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        name: &str,
    ) -> Option<(ExprId, i64)> {
        let (read, value) = binary(p, e, BinOp::Eq)?;
        self.ids.extend([e.id, value.id]);
        self.local(p, read, &INDEX, name)?;
        Some((read.id, natural(p, value, &INDEX)?))
    }

    pub(in super::super) fn check_signed_sum(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        done: &str,
        sum: &str,
        key: &mut Option<String>,
    ) -> Option<i64> {
        let test = self.check(p, e, key)?;
        let (flag, compare) = short(p, test)?;
        self.ids.push(test.id);
        self.local(p, flag, &Type::Bool, done)?;
        self.signed_condition(p, compare, sum)
            .map(|(_, value)| value)
    }
}
