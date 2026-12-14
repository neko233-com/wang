//! One verified Task.LaunchScoped edge hands out an observer, never the
//! child's ownership. All IDs are local to this checked program. No callback
//! or host invocation inherits authority from a matching function name.
use super::{AsyncOutput, Call, CallTarget, ResumeSlot, TYPED_ASYNC_ENABLED};
use crate::ast::{Block, Expr, ExprId, ExprKind, Stmt, StrSeg};
use crate::checker::{CheckedProject, FnDef, Res};
use crate::types::{IntTy, Type};
use crate::{Diagnostic, Span};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsyncScope {
    parent: String,
    child: String,
    // Parent argument indexes in semantic order: target, transport, effects.
    slots: [usize; 3],
    launch: ExprId,
    worker_ref: ExprId,
    arguments: [ExprId; 3],
    create: ExprId,
    receive: ExprId,
    destination: ExprId,
    send: ExprId,
    receiver: ExprId,
    start: ExprId,
    captures: [ExprId; 2],
}

impl CheckedProject {
    pub fn async_scope_parent(&self, key: &str) -> Option<&AsyncScope> {
        self.async_scopes.get(key)
    }

    pub fn async_scope_for_launch(&self, id: ExprId) -> Option<&AsyncScope> {
        self.async_scopes.values().find(|scope| scope.launch == id)
    }

    pub fn async_scope_for_receive(&self, id: ExprId) -> Option<&AsyncScope> {
        self.async_scopes.values().find(|scope| scope.receive == id)
    }

    pub fn async_scope_for_start(&self, id: ExprId) -> Option<&AsyncScope> {
        self.async_scopes.values().find(|scope| scope.start == id)
    }
}

impl AsyncScope {
    pub fn parent_key(&self) -> &str {
        &self.parent
    }
    pub fn child_key(&self) -> &str {
        &self.child
    }
    pub fn parent_slots(&self) -> [usize; 3] {
        self.slots
    }

    pub fn matches_launch(&self, launch: ExprId, worker_ref: ExprId) -> bool {
        self.launch == launch && self.worker_ref == worker_ref
    }

    pub fn matches_send(&self, send: ExprId, receiver: ExprId, start: ExprId) -> bool {
        self.send == send && self.receiver == receiver && self.start == start
    }

    pub fn matches_handoff(&self, create: ExprId, launch: ExprId, receive: ExprId) -> bool {
        self.create == create && self.launch == launch && self.receive == receive
    }

    /// Certify the entire edge before submitting the parent, not just the
    /// FnRef. A changed builtin or capture cannot strand the next Receive.
    pub fn matches(&self, project: &CheckedProject) -> bool {
        TYPED_ASYNC_ENABLED
            && project.async_scope_parent(&self.parent) == Some(self)
            && project
                .functions
                .get(&self.parent)
                .and_then(|f| Self::bind(project, f))
                .as_ref()
                == Some(self)
    }

    fn bind(p: &CheckedProject, f: &FnDef) -> Option<Self> {
        if f.module != p.entry
            || f.is_pub
            || f.is_extern
            || f.is_async
            || f.ret != Type::Void
            || f.name == "main"
            || f.key != format!("m{}::{}", f.module, f.name)
            || !f.type_params.is_empty()
            || f.generic_instance.is_some()
            || !f.annotations.is_empty()
            || !f.mutable_params.is_empty()
            || !f.take_params.is_empty()
            || f.params.len() != 3
            || p.is_async_driver(&f.key)
        {
            return None;
        }
        let [Stmt::Expr(send)] = f.body.as_ref()?.stmts.as_slice() else {
            return None;
        };
        let (receiver, [start]) = method(p, send, "Send")? else {
            return None;
        };
        let offered = p.async_start(start.id)?;
        let child = p.functions.get(&offered.target)?;
        let call = checked_call(p, start)?;
        let CallTarget::Function {
            module,
            name,
            is_extern: false,
        } = call.target
        else {
            return None;
        };
        let [target, effects] = call.arguments() else {
            return None;
        };
        let plan = p.continuation(&child.key)?;
        let transport = Type::Channel(Box::new(Type::Task));
        let output = Type::Channel(Box::new(Type::Int(IntTy::I64)));
        if offered.result != AsyncOutput::Unit
            || module != p.entry
            || child.module != module
            || child.name != name
            || child.key != offered.target
            || plan.sites.len() != 1
            || !plan.spills.is_empty()
            || plan.slots != [ResumeSlot::Task, ResumeSlot::Channel]
            || child.params.get(1)?.1 != output
            || !plan.unit_await.as_ref()?.matches(p, child, plan)
            || p.types.get(start.id as usize) != Some(&Type::Task)
            || p.types.get(send.id as usize) != Some(&Type::Void)
            || !matches!(&start.kind,ExprKind::Call{callee,..} if matches!(&callee.kind,ExprKind::Ident(n) if n==name))
        {
            return None;
        }
        // Match roles by checked local identity; parameter order is not ABI.
        let parameter = |e: &Expr, ty: &Type| {
            let local = local_name(p, e, ty)?;
            f.params
                .iter()
                .position(|(name, t)| name == local && t == ty)
        };
        let slots = [
            parameter(target, &Type::Task)?,
            parameter(receiver, &transport)?,
            parameter(effects, &output)?,
        ];
        let worker_ref = sole_reference(p, f)?;
        let (block, index) = launch_block(p, worker_ref)?;
        let Stmt::Let {
            mutable: false,
            ty: None,
            init: launch,
            ..
        } = &block.stmts[index]
        else {
            return None;
        };
        let [reference, args @ ..] = builtin(p, launch, "Task.LaunchScoped")? else {
            return None;
        };
        if reference.id != worker_ref
            || !matches!(&reference.kind,ExprKind::Ident(name) if name==&f.name)
            || args.len() != slots.len()
            || p.types.get(launch.id as usize) != Some(&Type::Task)
        {
            return None;
        }
        let [external, channel, observed] = slots.map(|slot| &args[slot]);
        let origin = local_name(p, external, &Type::Task)?;
        let name = local_name(p, channel, &transport)?;
        let sink = local_name(p, observed, &output)?;
        let before = &block.stmts[..index];
        // A prior ordinary local Task cannot be this new parent or its
        // descendant. This is not authority to interpret Cycle as a result.
        builtin(p, initializer(before, origin)?, "Task.Launch")?;
        let create = initializer(before, name)?;
        let [capacity] = builtin(p, create, "Channel.Create")? else {
            return None;
        };
        if !matches!(capacity.kind, ExprKind::Int(1))
            || p.types.get(create.id as usize) != Some(&transport)
            || p.types.get(initializer(before, sink)?.id as usize) != Some(&output)
        {
            return None;
        }
        let Stmt::Let {
            mutable: false,
            ty: None,
            init: receive,
            ..
        } = block.stmts.get(index + 1)?
        else {
            return None;
        };
        let (destination, []) = method(p, receive, "Receive")? else {
            return None;
        };
        if local_name(p, destination, &transport)? != name
            || p.types.get(receive.id as usize) != Some(&Type::Task)
            || !(Exclusive {
                name,
                allowed: [channel.id, destination.id],
            })
            .block(block)
        {
            return None;
        }
        Some(Self {
            parent: f.key.clone(),
            child: child.key.clone(),
            slots,
            launch: launch.id,
            worker_ref,
            arguments: [external.id, channel.id, observed.id],
            create: create.id,
            receive: receive.id,
            destination: destination.id,
            send: send.id,
            receiver: receiver.id,
            start: start.id,
            captures: [target.id, effects.id],
        })
    }
}

fn checked_call<'a>(p: &'a CheckedProject, e: &'a Expr) -> Option<Call<'a>> {
    Call::lower(e, p.resolutions.get(e.id as usize)?)
}

fn builtin<'a>(p: &'a CheckedProject, e: &'a Expr, expected: &str) -> Option<&'a [Expr]> {
    let call = checked_call(p, e)?;
    let ExprKind::Call { callee, .. } = &e.kind else {
        return None;
    };
    let ExprKind::Field { base, name } = &callee.kind else {
        return None;
    };
    let (module, method) = expected.split_once('.')?;
    (name == method
        && matches!(&base.kind,ExprKind::Ident(n) if n==module)
        && matches!(call.target, CallTarget::Builtin(n) if n==expected))
    .then(|| call.arguments())
}

fn method<'a>(
    p: &'a CheckedProject,
    e: &'a Expr,
    expected: &str,
) -> Option<(&'a Expr, &'a [Expr])> {
    let call = checked_call(p, e)?;
    let CallTarget::BuiltinMethod { name, receiver } = call.target else {
        return None;
    };
    (name == expected
        && matches!(&e.kind,ExprKind::Call{callee,..}
        if matches!(&callee.kind,ExprKind::Field{name,..} if name==expected)))
    .then(|| (receiver, call.arguments()))
}

fn local_name<'a>(p: &CheckedProject, e: &'a Expr, ty: &Type) -> Option<&'a str> {
    let ExprKind::Ident(name) = &e.kind else {
        return None;
    };
    (matches!(p.resolutions.get(e.id as usize), Some(Res::None))
        && p.types.get(e.id as usize) == Some(ty))
    .then_some(name.as_str())
}

fn initializer<'a>(stmts: &'a [Stmt], local: &str) -> Option<&'a Expr> {
    stmts.iter().find_map(|stmt| match stmt {
        Stmt::Let {
            name,
            init,
            mutable: false,
            ..
        } if name == local => Some(init),
        _ => None,
    })
}

// A scoped callback may have exactly one resolved use. Never allow a call
// or reference to main to recreate that permission from another scope.
fn sole_reference(p: &CheckedProject, f: &FnDef) -> Option<ExprId> {
    let mut site = None;
    for (index, res) in p.resolutions.iter().enumerate() {
        let (module, name) = match res {
            Res::Fn { module, name, .. }
            | Res::FnRef { module, name }
            | Res::Extension { module, name }
            | Res::ReadWindow {
                module,
                reader: name,
            } => (*module, name),
            _ => continue,
        };
        if module != p.entry {
            continue;
        }
        if name == "main" {
            return None;
        }
        if name == &f.name
            && (!matches!(res, Res::FnRef { .. }) || site.replace(index as ExprId).is_some())
        {
            return None;
        }
    }
    site
}

fn launch_block(p: &CheckedProject, reference: ExprId) -> Option<(&Block, usize)> {
    let main = p.functions.get(&p.main_key()?)?;
    if main.is_async
        || main.is_extern
        || !main.annotations.is_empty()
        || !main.params.is_empty()
        || !main.type_params.is_empty()
        || main.generic_instance.is_some()
    {
        return None;
    }
    let root = main.body.as_ref()?;
    let ranges = root.stmts.iter().filter_map(|stmt| match stmt {
        Stmt::For { body, .. } => Some(body),
        _ => None,
    });
    std::iter::once(root).chain(ranges).find_map(|block| {
        let index=block.stmts.iter().position(|stmt|matches!(stmt,Stmt::Let{init,..}
            if matches!(&init.kind,ExprKind::Call{args,..} if args.first().is_some_and(|e|e.id==reference))))?;
        Some((block,index))
    })
}

// Check the entire lexical region, not just the executable prefix. The
// transport is single-producer/single-consumer by proof, not by convention:
// reject aliases, closures, hidden expressions, extra sends and closes.
struct Exclusive<'a> {
    name: &'a str,
    allowed: [ExprId; 2],
}

impl Exclusive<'_> {
    fn block(&self, block: &Block) -> bool {
        block.stmts.iter().all(|stmt| match stmt {
            Stmt::Let { init, .. } | Stmt::Expr(init) | Stmt::Spawn { call: init, .. } => {
                self.expr(init)
            }
            Stmt::Assign { target, value, .. } => self.expr(target) && self.expr(value),
            Stmt::Block(body) => self.block(body),
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                self.expr(cond)
                    && self.block(then_block)
                    && else_block.as_ref().is_none_or(|body| self.block(body))
            }
            Stmt::While { cond, body, .. } => self.expr(cond) && self.block(body),
            Stmt::For {
                start, end, body, ..
            } => self.expr(start) && self.expr(end) && self.block(body),
            Stmt::Return { value, .. } => value.as_ref().is_none_or(|e| self.expr(e)),
            Stmt::Break(_) | Stmt::Continue(_) => true,
        })
    }

    fn expr(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Ident(name) => name != self.name || self.allowed.contains(&e.id),
            ExprKind::Call { callee, args } => {
                self.expr(callee) && args.iter().all(|arg| self.expr(arg))
            }
            ExprKind::Index { base, index }
            | ExprKind::Binary {
                left: base,
                right: index,
                ..
            }
            | ExprKind::Range {
                start: base,
                end: index,
            } => self.expr(base) && self.expr(index),
            ExprKind::Unary { expr, .. }
            | ExprKind::Await(expr)
            | ExprKind::Field { base: expr, .. }
            | ExprKind::Cast { expr, .. } => self.expr(expr),
            ExprKind::Array(values) => values.iter().all(|v| self.expr(v)),
            ExprKind::StructLit { fields, .. } => fields.iter().all(|(_, v)| self.expr(v)),
            ExprKind::Str(parts) => parts
                .iter()
                .all(|part| !matches!(part,StrSeg::Expr(e) if !self.expr(e))),
            ExprKind::Match { subject, arms } => {
                self.expr(subject)
                    && arms.iter().all(|arm| {
                        let mut safe = true;
                        arm.pattern.visit(&mut |v| safe &= self.expr(v));
                        safe && arm.guard.as_ref().is_none_or(|g| self.expr(g))
                            && self.expr(&arm.result)
                    })
            }
            ExprKind::Int(_)
            | ExprKind::WideInt(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::BytesLit(_)
            | ExprKind::EnumVariant { .. } => true,
        }
    }
}

pub(crate) fn check_typed_scopes(
    p: &mut CheckedProject,
    mut starts: BTreeMap<ExprId, Span>,
) -> Result<(), Vec<Diagnostic>> {
    if starts.is_empty() {
        return Ok(());
    }
    let mut scopes = BTreeMap::new();
    for f in p.functions.values() {
        let Some(body) = &f.body else { continue };
        let [Stmt::Expr(send)] = body.stmts.as_slice() else {
            continue;
        };
        let Some((_, [start])) = method(p, send, "Send") else {
            continue;
        };
        if !starts.contains_key(&start.id) {
            continue;
        }
        if let Some(scope) = AsyncScope::bind(p, f) {
            starts.remove(&start.id);
            scopes.insert(f.key.clone(), scope);
        }
    }
    if let Some((_, span)) = starts.first_key_value() {
        return Err(vec![Diagnostic::error_code(
            Some(p.modules[p.entry].source.clone()),*span,"E_ASYNC_UNPROVEN",
            "an async Send needs one checked Task.LaunchScoped callback, a fresh Channel<Task>(1) and its immediate exclusive Receive in main",
        )]);
    }
    p.async_scopes = scopes;
    Ok(())
}

#[cfg(test)]
#[test]
fn unit_scope_refuses_mismatched_generations_and_tampered_resolutions() {
    if !TYPED_ASYNC_ENABLED {
        return;
    }
    let source = include_str!("../../tests/support/typed_unit_scope_race.wang.txt");
    let p =
        crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let key = format!("m{}::parent", p.entry);
    let s = p.async_scope_parent(&key).unwrap();
    assert!(s.matches(&p));
    assert!(s.matches_launch(s.launch, s.worker_ref));
    assert!(!s.matches_launch(s.start, s.worker_ref));
    assert!(!s.matches_launch(s.launch, s.arguments[0]));
    assert!(s.matches_send(s.send, s.receiver, s.start));
    assert!(!s.matches_send(s.receive, s.receiver, s.start));
    assert!(!s.matches_send(s.send, s.destination, s.start));
    assert!(!s.matches_send(s.send, s.receiver, s.launch));
    assert!(s.matches_handoff(s.create, s.launch, s.receive));
    assert!(!s.matches_handoff(s.create, s.launch, s.send));

    for (id, res) in [
        (
            s.launch,
            Res::Builtin {
                name: "Task.Launch".into(),
            },
        ),
        (
            s.worker_ref,
            Res::FnRef {
                module: p.entry,
                name: "release".into(),
            },
        ),
        (
            s.send,
            Res::Method {
                name: "TrySend".into(),
            },
        ),
        (s.start, Res::None),
        (
            s.receive,
            Res::Method {
                name: "Recv".into(),
            },
        ),
        (
            s.create,
            Res::Builtin {
                name: "Channel.Buffered".into(),
            },
        ),
        (
            s.receiver,
            Res::Global {
                module: p.entry,
                name: "channel".into(),
            },
        ),
        (
            s.captures[0],
            Res::Global {
                module: p.entry,
                name: "target".into(),
            },
        ),
    ] {
        let mut changed = (*p).clone();
        changed.resolutions[id as usize] = res;
        assert!(!s.matches(&changed), "accepted wrong resolution for {id}");
    }
    let mut changed = (*p).clone();
    changed
        .resumable_tasks
        .get_mut(s.child_key())
        .unwrap()
        .sites[0]
        .task_slot = 1;
    assert!(!s.matches(&changed));
    let mut changed = (*p).clone();
    changed.async_scopes.get_mut(&key).unwrap().slots.swap(0, 1);
    assert!(!changed.async_scope_parent(&key).unwrap().matches(&changed));
}
