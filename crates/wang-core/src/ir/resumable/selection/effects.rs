//! Checked effects of each lexical step, including the predicate that
//! executes after PC1's statements but before any spill is committed.
mod accumulator;
mod nested;
mod parity;
mod range;
mod serial;
use super::*;
use crate::ast::UnOp;
use crate::ir::typed_scope::{local_name, method};

const INT: Type = Type::Int(IntTy::I64);
fn owner() -> Type {
    Type::Arc(Box::new(INT))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Trace {
    pub(super) ids: Vec<ExprId>,
    pub(super) marker: Option<ExprId>,
    calls: Vec<(String, Vec<ExprId>)>,
}

#[derive(Clone, Copy)]
enum Role {
    Predicate,
    OwnedPredicate,
    SerialPredicate,
    OuterOrInner,
    MarkPhase,
    InnerGuard,
    Flag,
    CheckOwner,
    Notify,
}

impl Trace {
    pub(super) fn helpers_proved(&self, p: &CheckedProject) -> bool {
        self.calls
            .iter()
            .all(|(key, _)| p.may_unwind_fallible_task(key))
    }

    pub(super) fn local(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        ty: &Type,
        name: &str,
    ) -> Option<()> {
        if local_name(p, e, ty)? != name {
            return None;
        }
        self.ids.push(e.id);
        Some(())
    }

    pub(super) fn notify(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        output: &str,
        n: i64,
    ) -> Option<()> {
        let (sink, [value]) = method(p, e, "TrySend")? else {
            return None;
        };
        if !matches!(value.kind,ExprKind::Int(k) if k == n)
            || !matches!(p.resolutions.get(value.id as usize), Some(Res::None))
            || p.types.get(value.id as usize) != Some(&INT)
            || p.types.get(e.id as usize) != Some(&Type::Bool)
        {
            return None;
        }
        self.marker = Some(e.id);
        self.ids.extend([e.id, value.id]);
        self.local(p, sink, &Type::Channel(Box::new(INT)), output)
    }

    pub(super) fn notify_arm(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        flag: &str,
        output: &str,
        truth: bool,
        key: &mut Option<String>,
    ) -> Option<()> {
        let ([ready, sink, n], target) = self.call(p, e, Role::Notify)? else {
            return None;
        };
        if key.as_deref().is_some_and(|k| k != target) {
            return None;
        }
        *key = Some(target.to_owned());
        self.local(p, ready, &Type::Bool, flag)?;
        self.local(p, sink, &Type::Channel(Box::new(INT)), output)?;
        let two = if truth {
            n
        } else {
            let Res::Compute { op } = p.resolutions.get(n.id as usize)? else {
                return None;
            };
            let Inputs::Unary(UnOp::Neg, value) = op.bind(n).ok()? else {
                return None;
            };
            if !matches!(n.kind, ExprKind::Unary { op: UnOp::Neg, .. }) {
                return None;
            }
            self.ids.push(n.id);
            value
        };
        if !matches!(two.kind, ExprKind::Int(2))
            || !matches!(p.resolutions.get(two.id as usize), Some(Res::None))
            || p.types.get(two.id as usize) != Some(&INT)
        {
            return None;
        }
        self.ids.push(two.id);
        Some(())
    }

    pub(super) fn arc(&mut self, p: &CheckedProject, e: &Expr, op: &str, name: &str) -> Option<()> {
        let (base, []) = method(p, e, op)? else {
            return None;
        };
        if p.types.get(e.id as usize)? != &(if op == "Clone" { owner() } else { INT }) {
            return None;
        }
        self.ids.push(e.id);
        self.local(p, base, &owner(), name)
    }

    pub(super) fn print(&mut self, p: &CheckedProject, e: &Expr) -> Option<()> {
        self.ids.extend(literal(p, e, "Io.Println")?);
        Some(())
    }

    pub(super) fn predicate(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        flag: &str,
        saved: Option<&str>,
    ) -> Option<()> {
        let role = if saved.is_some() {
            Role::OwnedPredicate
        } else {
            Role::Predicate
        };
        let (args, _) = self.call(p, e, role)?;
        match (args, saved) {
            ([value, x], Some(n)) => {
                self.local(p, value, &Type::Bool, flag)?;
                self.local(p, x, &INT, n)
            }
            ([value], None) => self.local(p, value, &Type::Bool, flag),
            _ => None,
        }
    }

    pub(super) fn check_owner(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        lexical: &str,
    ) -> Option<()> {
        let ([get], _) = self.call(p, e, Role::CheckOwner)? else {
            return None;
        };
        self.arc(p, get, "Get", lexical)
    }

    /// The same verified helper protects all Boolean uses, including
    /// convergence. No variable-bearing expression is treated as a literal.
    pub(super) fn check<'e>(
        &mut self,
        p: &CheckedProject,
        e: &'e Expr,
        key: &mut Option<String>,
    ) -> Option<&'e Expr> {
        let ([arg], target) = self.call(p, e, Role::Flag)? else {
            return None;
        };
        if key.as_deref().is_some_and(|k| k != target) {
            return None;
        }
        if key.is_none() {
            *key = Some(target.to_owned());
        }
        Some(arg)
    }

    pub(super) fn check_flag(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        name: &str,
        key: &mut Option<String>,
    ) -> Option<()> {
        let arg = self.check(p, e, key)?;
        self.local(p, arg, &Type::Bool, name)
    }
    pub(super) fn check_same(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        now: &str,
        earlier: &str,
        key: &mut Option<String>,
    ) -> Option<()> {
        let arg = self.check(p, e, key)?;
        let (left, right) = binary(p, arg, BinOp::Eq)?;
        self.ids.push(arg.id);
        self.local(p, left, &Type::Bool, now)?;
        self.local(p, right, &Type::Bool, earlier)
    }
    pub(super) fn check_saved(
        &mut self,
        p: &CheckedProject,
        e: &Expr,
        held: &str,
        outer: &str,
        key: &mut Option<String>,
    ) -> Option<()> {
        let arg = self.check(p, e, key)?;
        let (left, right) = binary(p, arg, BinOp::Eq)?;
        self.ids.push(arg.id);
        self.arc(p, left, "Get", held)?;
        self.local(p, right, &INT, outer)
    }

    fn call<'e, 'p>(
        &mut self,
        p: &'p CheckedProject,
        e: &'e Expr,
        role: Role,
    ) -> Option<(&'e [Expr], &'p str)> {
        let inputs = [Type::Bool, INT];
        let notify = [Type::Bool, Type::Channel(Box::new(INT)), INT];
        let serial = [Type::Bool, INT, INT];
        let (params, ret): (&[Type], Type) = match role {
            Role::Predicate => (&inputs[..1], Type::Bool),
            Role::OwnedPredicate => (&inputs[..], Type::Bool),
            Role::Flag => (&inputs[..1], Type::Void),
            Role::CheckOwner | Role::InnerGuard => (&inputs[1..], Type::Void),
            Role::MarkPhase => (&inputs, Type::Bool),
            Role::Notify => (&notify, Type::Void),
            Role::SerialPredicate | Role::OuterOrInner => (&serial, Type::Bool),
        };
        let (args, key, ()) = self.checked_call(p, e, params, ret, |f, body| {
            Some((helper(p, f, body, role)?, ()))
        })?;
        Some((args, key))
    }

    // Both the expression and the callee must have a checked direct
    // signature. Extra effect evidence must also agree with fresh lowering.
    fn checked_call<'e, 'p, T: PartialEq>(
        &mut self,
        p: &'p CheckedProject,
        e: &'e Expr,
        params: &[Type],
        ret: Type,
        inspect: impl Fn(&FnDef, &Body) -> Option<(Vec<ExprId>, T)>,
    ) -> Option<(&'e [Expr], &'p str, T)> {
        let ExprKind::Call { callee, args } = &e.kind else {
            return None;
        };
        let Res::Fn {
            module,
            name,
            is_extern: false,
            dll: None,
            take_params,
            mutable_params,
        } = p.resolutions.get(e.id as usize)?
        else {
            return None;
        };
        let f = p.functions.get(&format!("m{module}::{name}"))?;
        if *module != p.entry
            || f.module != *module
            || &f.name != name
            || f.key != format!("m{module}::{name}")
            || f.is_pub
            || f.is_async
            || f.is_extern
            || f.generic_instance.is_some()
            || !f.annotations.is_empty()
            || !f.type_params.is_empty()
            || !f.mutable_params.is_empty()
            || !f.take_params.is_empty()
            || !mutable_params.is_empty()
            || !take_params.is_empty()
            || !matches!(&callee.kind,ExprKind::Ident(n) if n==name)
            || f.ret != ret
            || p.types.get(e.id as usize) != Some(&ret)
            || !f.params.iter().map(|(_, t)| t).eq(params.iter())
            || args.len() != params.len()
            || args
                .iter()
                .zip(params)
                .any(|(arg, ty)| p.types.get(arg.id as usize) != Some(ty))
        {
            return None;
        }
        let source = f.body.as_ref()?;
        let cached = executable_body(p, f).ok()??;
        let fresh = Body::lower(p, source).ok()?;
        let body = inspect(f, cached)?;
        if inspect(f, &fresh)? != body {
            return None;
        }
        self.ids.extend([e.id, callee.id]);
        self.calls.push((f.key.clone(), body.0));
        Some((args.as_slice(), &f.key, body.1))
    }
}

fn binary<'a>(p: &CheckedProject, e: &'a Expr, expected: BinOp) -> Option<(&'a Expr, &'a Expr)> {
    let Res::Compute { op } = p.resolutions.get(e.id as usize)? else {
        return None;
    };
    let Inputs::Binary(actual, a, b) = op.bind(e).ok()? else {
        return None;
    };
    (expected == actual
        && matches!(e.kind,ExprKind::Binary{op,..} if op==expected)
        && p.types.get(e.id as usize) == Some(&Type::Bool))
    .then_some((a, b))
}

fn literal(p: &CheckedProject, e: &Expr, expected: &str) -> Option<[ExprId; 2]> {
    let call = Call::lower(e, p.resolutions.get(e.id as usize)?)?;
    let [text] = call.arguments() else {
        return None;
    };
    if !matches!(call.target,CallTarget::Builtin(name) if name==expected)
        || !matches!(&text.kind,ExprKind::Str(parts) if parts.iter().all(|s|matches!(s,StrSeg::Text(_))))
    {
        return None;
    }
    Some([e.id, text.id])
}

fn helper(p: &CheckedProject, f: &FnDef, body: &Body, role: Role) -> Option<Vec<ExprId>> {
    let mut ids = Vec::new();
    let flag = &f.params.first()?.0;
    let (guard, expected) = match role {
        Role::SerialPredicate => return serial::predicate(p, f, body, 7),
        Role::OuterOrInner => return serial::predicate(p, f, body, 5),
        Role::MarkPhase => return nested::phase(p, f, body),
        Role::InnerGuard => return nested::inner_guard(p, f, body),
        Role::Predicate | Role::OwnedPredicate => {
            let [print, mid @ .., last] = &body.instructions[..] else {
                return None;
            };
            ids.extend(literal(p, eval(print)?, "Io.Println")?);
            let Statement::Return(Some(value)) = &last.op else {
                return None;
            };
            if local_name(p, value, &Type::Bool)? != flag {
                return None;
            }
            ids.push(value.id);
            match (role, mid) {
                (Role::Predicate, []) => return Some(ids),
                (Role::OwnedPredicate, [guard]) => (guard, Some((BinOp::Eq, &f.params.get(1)?.0))),
                _ => return None,
            }
        }
        Role::Notify => {
            let [guard, publish] = &body.instructions[..] else {
                return None;
            };
            let e = eval(publish)?;
            let (sink, [marker]) = method(p, e, "TrySend")? else {
                return None;
            };
            if local_name(p, sink, &Type::Channel(Box::new(INT)))? != f.params[1].0.as_str()
                || local_name(p, marker, &INT)? != f.params[2].0.as_str()
                || p.types.get(e.id as usize) != Some(&Type::Bool)
            {
                return None;
            }
            ids.extend([e.id, sink.id, marker.id]);
            (guard, None)
        }
        Role::Flag | Role::CheckOwner => {
            let [guard] = &body.instructions[..] else {
                return None;
            };
            (
                guard,
                matches!(role, Role::CheckOwner).then_some((BinOp::Lt, flag)),
            )
        }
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
    ids.push(condition.id);
    if let Some((operator, parameter)) = expected {
        let (value, zero) = binary(p, condition, operator)?;
        if local_name(p, value, &INT)? != parameter
            || !matches!(zero.kind, ExprKind::Int(0))
            || !matches!(p.resolutions.get(zero.id as usize), Some(Res::None))
        {
            return None;
        }
        ids.extend([value.id, zero.id]);
    } else {
        let Res::Compute { op } = p.resolutions.get(condition.id as usize)? else {
            return None;
        };
        let Inputs::Unary(UnOp::Not, value) = op.bind(condition).ok()? else {
            return None;
        };
        if !matches!(condition.kind, ExprKind::Unary { op: UnOp::Not, .. })
            || local_name(p, value, &Type::Bool)? != flag
        {
            return None;
        }
        ids.push(value.id);
    }
    ids.extend(literal(p, eval(panic)?, "Panic")?);
    Some(ids)
}
