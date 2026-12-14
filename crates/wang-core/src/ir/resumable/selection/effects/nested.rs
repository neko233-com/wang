//! Ordered effects of a nested selection. No eager replacement for &&,
//! arithmetic reassociation, or generic fallible helper is admitted.
use super::serial::{number, printed, short, unary};
use super::*;
use crate::types::FloatTy;

const FLOAT: Type = Type::Float(FloatTy::F64);
const SMALL: Type = Type::Int(IntTy::I32);

pub(super) fn phase(p: &CheckedProject, f: &FnDef, body: &Body) -> Option<Vec<ExprId>> {
    let [guard, ret] = &body.instructions[..] else {
        return None;
    };
    let Statement::Branch {
        condition,
        if_true,
        if_false: Some(other),
    } = &guard.op
    else {
        return None;
    };
    let Statement::Return(Some(flag)) = &ret.op else {
        return None;
    };
    let (tag, one) = binary(p, condition, BinOp::Eq)?;
    if !number(p, one, 1)
        || local_name(p, tag, &INT)? != f.params[1].0.as_str()
        || local_name(p, flag, &Type::Bool)? != f.params[0].0.as_str()
    {
        return None;
    }
    let mut ids = vec![condition.id, tag.id, one.id];
    for path in [if_true, other] {
        let [print] = &path.instructions[..] else {
            return None;
        };
        ids.extend(literal(p, eval(print)?, "Io.Println")?);
    }
    ids.push(flag.id);
    Some(ids)
}

pub(super) fn inner_guard(p: &CheckedProject, f: &FnDef, body: &Body) -> Option<Vec<ExprId>> {
    let [guard] = &body.instructions[..] else {
        return None;
    };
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
    let (payload, neg) = binary(p, condition, BinOp::Eq)?;
    let seven = unary(p, neg, UnOp::Neg)?;
    if !number(p, seven, 7) || local_name(p, payload, &INT)? != f.params[0].0.as_str() {
        return None;
    }
    let mut ids = vec![condition.id, payload.id, neg.id, seven.id];
    ids.extend(literal(p, eval(panic)?, "Panic")?);
    Some(ids)
}

fn exact(p: &CheckedProject, e: &Expr, ty: &Type) -> bool {
    p.types
        .get(e.id as usize)
        .is_some_and(|t| settle_literal(t.clone()) == *ty)
}

fn real(p: &CheckedProject, e: &Expr, x: f64) -> bool {
    matches!(e.kind,ExprKind::Float(v) if v.to_bits()==x.to_bits())
        && exact(p, e, &FLOAT)
        && matches!(p.resolutions.get(e.id as usize), Some(Res::None))
}

impl Trace {
    pub(in super::super) fn nested_choice(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        flag: &str,
        cargo: Option<&str>,
        inner: bool,
    ) -> Option<String> {
        let role = if cargo.is_some() {
            Role::OuterOrInner
        } else {
            Role::MarkPhase
        };
        let (args, key) = self.call(p, e, role)?;
        let [bit, tag, tail @ ..] = args else {
            return None;
        };
        self.local(p, bit, &Type::Bool, flag)?;
        let marker = if inner { 2 } else { 1 };
        if !number(p, tag, if cargo.is_some() { marker * 10 } else { marker }) {
            return None;
        }
        self.ids.push(tag.id);
        match (tail, cargo) {
            ([get], Some(held)) if inner => self.arc(p, get, "Get", held)?,
            ([value], Some(root)) => self.local(p, value, &INT, root)?,
            ([], None) => (),
            _ => return None,
        }
        Some(key.into())
    }

    /// Exactly one checked I64 add and the literal on its original side.
    fn offset<'e>(
        &mut self,
        p: &CheckedProject,
        e: &'e Expr,
        n: i64,
        first: bool,
    ) -> Option<&'e Expr> {
        let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
            return None;
        };
        let Inputs::Binary(BinOp::Add, a, b) = op.bind(e).ok()? else {
            return None;
        };
        let (literal, other) = if first { (a, b) } else { (b, a) };
        if !matches!(e.kind, ExprKind::Binary { op: BinOp::Add, .. })
            || op.integer != Some(Integer::Signed(IntTy::I64))
            || !exact(p, e, &INT)
            || !number(p, literal, n)
        {
            return None;
        }
        self.ids.extend([e.id, literal.id]);
        Some(other)
    }

    pub(in super::super) fn nested_pair(
        &mut self,
        p: &CheckedProject,
        add: &Expr,
        value: &str,
        scale: &Expr,
    ) -> Option<()> {
        let outer = self.offset(p, add, 100, true)?;
        self.local(p, outer, &INT, value)?;
        if !real(p, scale, 1.5) {
            return None;
        }
        self.ids.push(scale.id);
        Some(())
    }

    fn guard_scale(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        flag: &str,
        scale: &str,
        truth: bool,
    ) -> Option<()> {
        let (ready, cmp) = short(p, e)?;
        let (name, bound) = binary(p, cmp, if truth { BinOp::Gt } else { BinOp::Lt })?;
        if !real(p, bound, if truth { 1.0 } else { 2.0 }) {
            return None;
        }
        self.ids.extend([e.id, cmp.id, bound.id]);
        self.local(p, ready, &Type::Bool, flag)?;
        self.local(p, name, &FLOAT, scale)
    }

    fn output<'a>(&mut self, p: &CheckedProject, ins: &'a Instruction) -> Option<&'a Expr> {
        let call = eval(ins)?;
        self.ids.push(call.id);
        printed(p, call)
    }

    pub(in super::super) fn nested_arm(
        &mut self,
        p: &CheckedProject,
        flag: &str,
        tail: &[Instruction],
        [held, value, scale]: [&str; 3],
        truth: bool,
        check: &mut Option<String>,
    ) -> Option<()> {
        let [copy, rest @ ..] = tail else { return None };
        let (local, clone) = binding(copy)?;
        self.arc(p, clone, "Clone", held)?;
        let last = match (truth, rest) {
            (true, [shadow, guard, use_local, print, last]) => {
                let (name, add) = binding(shadow)?;
                if name != value {
                    return None;
                }
                let old = self.offset(p, add, 1000, true)?;
                self.local(p, old, &INT, value)?;
                let arg = self.check(p, eval(guard)?, check)?;
                self.guard_scale(p, arg, flag, scale, true)?;
                let ([read], _) = self.call(p, eval(use_local)?, Role::InnerGuard)? else {
                    return None;
                };
                self.arc(p, read, "Get", local)?;
                self.print_local(p, eval(print)?, name)?;
                last
            }
            (false, [guard, print, last]) => {
                let arg = self.check(p, eval(guard)?, check)?;
                self.guard_scale(p, arg, flag, scale, false)?;
                let add = self.output(p, print)?;
                let old = self.offset(p, add, 2000, false)?;
                self.local(p, old, &INT, value)?;
                last
            }
            _ => return None,
        };
        let read = self.output(p, last)?;
        self.arc(p, read, "Get", local)
    }

    pub(in super::super) fn nested_merge(
        &mut self,
        p: &CheckedProject,
        flag: &str,
        tail: &[Instruction],
        [held, value, scale]: [&str; 3],
        check: &mut Option<String>,
    ) -> Option<()> {
        let [copy, guard, print] = tail else {
            return None;
        };
        let (local, clone) = binding(copy)?;
        self.arc(p, clone, "Clone", held)?;
        let arg = self.check(p, eval(guard)?, check)?;
        let (left, eq) = short(p, arg)?;
        self.ids.extend([arg.id, eq.id]);
        self.guard_scale(p, left, flag, scale, true)?;
        let (saved, add) = binary(p, eq, BinOp::Eq)?;
        self.local(p, saved, &INT, value)?;
        let read = self.offset(p, add, 100, true)?;
        self.arc(p, read, "Get", local)?;
        self.print_local(p, eval(print)?, value)
    }

    pub(in super::super) fn nested_fallback(
        &mut self,
        p: &CheckedProject,
        flag: &str,
        tail: &[Instruction],
        held: &str,
        check: &mut Option<String>,
    ) -> Option<()> {
        let [copy, guard, print] = tail else {
            return None;
        };
        let (local, clone) = binding(copy)?;
        self.arc(p, clone, "Clone", held)?;
        self.check_flag(p, eval(guard)?, flag, check)?;
        let add = self.output(p, print)?;
        let read = self.offset(p, add, 3, false)?;
        self.arc(p, read, "Get", local)
    }

    pub(in super::super) fn nested_final(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        [initial, joined, last]: [&str; 3],
        held: &str,
        value: &str,
        check: &mut Option<String>,
    ) -> Option<()> {
        let arg = self.check(p, e, check)?;
        let (both, eq) = short(p, arg)?;
        let (a, b) = short(p, both)?;
        self.ids.extend([arg.id, both.id, eq.id]);
        for (test, x, y) in [(a, joined, initial), (b, last, joined)] {
            let (left, right) = binary(p, test, BinOp::Eq)?;
            self.ids.push(test.id);
            self.local(p, left, &Type::Bool, x)?;
            self.local(p, right, &Type::Bool, y)?;
        }
        let (saved, get) = binary(p, eq, BinOp::Eq)?;
        self.local(p, saved, &INT, value)?;
        self.arc(p, get, "Get", held)
    }

    pub(in super::super) fn nested_panic(&mut self, p: &CheckedProject, e: &Expr) -> Option<()> {
        self.ids.extend(literal(p, e, "Panic")?);
        Some(())
    }
    pub(in super::super) fn nested_local(&mut self, p: &CheckedProject, e: &Expr) -> Option<()> {
        if !number(p, e, 23) || !exact(p, e, &SMALL) {
            return None;
        }
        self.ids.push(e.id);
        Some(())
    }
    pub(in super::super) fn check_local(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        flag: &str,
        local: &str,
        check: &mut Option<String>,
    ) -> Option<()> {
        let arg = self.check(p, e, check)?;
        let (ready, cmp) = short(p, arg)?;
        let (name, n) = binary(p, cmp, BinOp::Eq)?;
        self.ids.extend([arg.id, cmp.id]);
        self.local(p, ready, &Type::Bool, flag)?;
        self.local(p, name, &SMALL, local)?;
        self.nested_local(p, n)
    }
}
