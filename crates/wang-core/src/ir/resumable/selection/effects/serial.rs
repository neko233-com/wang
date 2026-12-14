//! A checked phase uses its own delivered flag. Neither swapping two
//! predicates nor changing a short-circuit into an eager expression is
//! justified by a compatible result type.
use super::*;

pub(super) fn printed<'a>(p: &CheckedProject, e: &'a Expr) -> Option<&'a Expr> {
    let ExprKind::Call { args, .. } = &e.kind else {
        return None;
    };
    let [arg] = args.as_slice() else { return None };
    let call = Call::lower(e, p.resolutions.get(e.id as usize)?)?;
    (matches!(call.target, CallTarget::Builtin("Io.Println"))
        && p.types.get(e.id as usize) == Some(&Type::Void))
    .then_some(arg)
}

pub(super) fn number(p: &CheckedProject, e: &Expr, n: i64) -> bool {
    matches!(e.kind,ExprKind::Int(v) if v==n)
        && matches!(p.resolutions.get(e.id as usize), Some(Res::None))
}

pub(super) fn short<'a>(p: &CheckedProject, e: &'a Expr) -> Option<(&'a Expr, &'a Expr)> {
    let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
        return None;
    };
    let Inputs::StopOn(false, left, right) = op.bind(e).ok()? else {
        return None;
    };
    (matches!(e.kind, ExprKind::Binary { op: BinOp::And, .. })
        && p.types.get(e.id as usize) == Some(&Type::Bool))
    .then_some((left, right))
}

pub(super) fn unary<'a>(p: &CheckedProject, e: &'a Expr, expected: UnOp) -> Option<&'a Expr> {
    let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
        return None;
    };
    let Inputs::Unary(actual, value) = op.bind(e).ok()? else {
        return None;
    };
    (actual == expected && matches!(e.kind,ExprKind::Unary{op,..} if op==expected)).then_some(value)
}

pub(super) fn predicate(
    p: &CheckedProject,
    f: &FnDef,
    body: &Body,
    magnitude: i64,
) -> Option<Vec<ExprId>> {
    let [print, guard, result] = &body.instructions[..] else {
        return None;
    };
    let print = eval(print)?;
    let tag = printed(p, print)?;
    let Statement::Branch {
        condition,
        if_true,
        if_false: None,
    } = &guard.op
    else {
        return None;
    };
    let [panic] = &if_true.instructions[..] else {
        return None;
    };
    let Statement::Return(Some(flag)) = &result.op else {
        return None;
    };
    let (phase, fault) = short(p, condition)?;
    let (marker, twenty) = binary(p, phase, BinOp::Eq)?;
    let (saved, neg) = binary(p, fault, BinOp::Eq)?;
    let fault_value = unary(p, neg, UnOp::Neg)?;
    if local_name(p, tag, &INT)? != f.params[1].0.as_str()
        || local_name(p, marker, &INT)? != f.params[1].0.as_str()
        || local_name(p, saved, &INT)? != f.params[2].0.as_str()
        || local_name(p, flag, &Type::Bool)? != f.params[0].0.as_str()
        || !number(p, twenty, 20)
        || !number(p, fault_value, magnitude)
    {
        return None;
    }
    let mut ids = vec![
        print.id,
        tag.id,
        condition.id,
        phase.id,
        marker.id,
        twenty.id,
        fault.id,
        saved.id,
        neg.id,
        fault_value.id,
    ];
    ids.extend(literal(p, eval(panic)?, "Panic")?);
    ids.push(flag.id);
    Some(ids)
}

impl Trace {
    pub(in super::super) fn helper_keys(&self) -> impl Iterator<Item = &str> {
        self.calls.iter().map(|(key, _)| key.as_str())
    }

    pub(in super::super) fn serial_choice(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        flag: &str,
        saved: Option<&str>,
        second: bool,
    ) -> Option<String> {
        let role = if saved.is_some() {
            Role::SerialPredicate
        } else {
            Role::Predicate
        };
        let (args, target) = self.call(p, e, role)?;
        let value = match (args, saved) {
            ([value, marker, cargo], Some(name)) => {
                if !number(p, marker, if second { 20 } else { 10 }) {
                    return None;
                }
                self.ids.push(marker.id);
                self.local(p, cargo, &INT, name)?;
                value
            }
            ([value], None) => value,
            _ => return None,
        };
        let operand = if second {
            self.ids.push(value.id);
            unary(p, value, UnOp::Not)?
        } else {
            value
        };
        self.local(p, operand, &Type::Bool, flag)?;
        Some(target.to_owned())
    }

    pub(in super::super) fn sum(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        first: &str,
        second: &str,
    ) -> Option<()> {
        let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
            return None;
        };
        let Inputs::Binary(BinOp::Add, left, right) = op.bind(e).ok()? else {
            return None;
        };
        if !matches!(e.kind, ExprKind::Binary { op: BinOp::Add, .. })
            || p.types.get(e.id as usize) != Some(&INT)
            || op.integer != Some(Integer::Signed(IntTy::I64))
        {
            return None;
        }
        self.ids.push(e.id);
        self.arc(p, left, "Get", first)?;
        self.arc(p, right, "Get", second)
    }

    pub(in super::super) fn check_arm_value(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        flag: &str,
        local: &str,
        saved: &str,
        key: &mut Option<String>,
    ) -> Option<()> {
        let arg = self.check(p, e, key)?;
        let (ready, comparison) = short(p, arg)?;
        let (get, value) = binary(p, comparison, BinOp::Eq)?;
        self.ids.extend([arg.id, comparison.id]);
        self.local(p, ready, &Type::Bool, flag)?;
        self.arc(p, get, "Get", local)?;
        self.local(p, value, &INT, saved)
    }

    pub(in super::super) fn check_total(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        saved: &str,
        first: &str,
        second: &str,
        key: &mut Option<String>,
    ) -> Option<()> {
        let arg = self.check(p, e, key)?;
        let (value, total) = binary(p, arg, BinOp::Eq)?;
        self.ids.push(arg.id);
        self.local(p, value, &INT, saved)?;
        self.sum(p, total, first, second)
    }

    pub(in super::super) fn check_deliveries(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        names: [&str; 4],
        key: &mut Option<String>,
    ) -> Option<()> {
        // The parser folds && to the left. Never reassociate or discard
        // a repeat observation just because it uses the same Task slot.
        let arg = self.check(p, e, key)?;
        let (both, cd) = short(p, arg)?;
        let (ab, bc) = short(p, both)?;
        self.ids.extend([arg.id, both.id]);
        for (eq, pair) in [ab, bc, cd].into_iter().zip(names.windows(2)) {
            let (left, right) = binary(p, eq, BinOp::Eq)?;
            self.ids.push(eq.id);
            self.local(p, left, &Type::Bool, pair[0])?;
            self.local(p, right, &Type::Bool, pair[1])?;
        }
        Some(())
    }

    pub(in super::super) fn print_marker(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        n: i64,
    ) -> Option<()> {
        let arg = printed(p, e)?;
        if !number(p, arg, n) {
            return None;
        }
        self.ids.extend([e.id, arg.id]);
        Some(())
    }
    pub(in super::super) fn print_local(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        name: &str,
    ) -> Option<()> {
        let arg = printed(p, e)?;
        self.ids.push(e.id);
        self.local(p, arg, &INT, name)
    }
}
