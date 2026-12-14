//! Prove which launch evaluates, not merely that a FnRef exists. A validated
//! site describes one legal invocation; it is not the runtime admission ticket.
use super::*;
use crate::ast::{AssignOp, BinOp};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeLaunch {
    pub(super) id: ExprId,
    pub(super) worker_ref: ExprId,
    pub(super) arguments: Vec<ExprId>,
    assignment: Option<ExprId>,
    token: Option<ExprId>,
}

impl ScopeLaunch {
    pub fn worker_ref(&self) -> ExprId {
        self.worker_ref
    }

    /// The actual cancellation-token operand of LaunchWith. Its parent is
    /// unlinked. The callback's later child still belongs to that callback.
    pub fn token(&self) -> Option<ExprId> {
        self.token
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub(super) launches: Vec<ScopeLaunch>,
    pub(super) driver: Option<String>,
    pub(super) create: ExprId,
    pub(super) receive: ExprId,
    pub(super) destination: ExprId,
    sources: Vec<ExprId>,
    choice: Option<Choice>,
    widened_literal: Option<(ExprId, i64)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Choice {
    source: ExprId,
    condition: ExprId,
    parameter: ExprId,
    constant: ExprId,
    token: ExprId,
}

fn references(p: &CheckedProject, parent: &FnDef) -> Option<BTreeSet<ExprId>> {
    let mut refs = BTreeSet::new();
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
        if name == &parent.name {
            if !matches!(res, Res::FnRef { .. }) {
                return None;
            }
            refs.insert(index as ExprId);
        }
    }
    Some(refs)
}

/// Pair each argument with the *actual* immutable definition. In particular
/// LaunchWith's more permissive ordinary signature is not type evidence.
struct Site<'a> {
    proof: ScopeLaunch,
    names: Vec<&'a str>,
}

fn site<'a>(
    p: &CheckedProject,
    parent: &FnDef,
    refs: &BTreeSet<ExprId>,
    call: &'a Expr,
    assignment: Option<ExprId>,
    token: Option<&str>,
) -> Option<Site<'a>> {
    let (args, token) = if let Some(expected) = token {
        let [actual, rest @ ..] = builtin(p, call, "Task.LaunchWith")? else {
            return None;
        };
        if local_name(p, actual, &Type::Cancellation)? != expected {
            return None;
        }
        (rest, Some(actual.id))
    } else {
        (builtin(p, call, "Task.LaunchScoped")?, None)
    };
    let [reference, args @ ..] = args else {
        return None;
    };
    if !refs.contains(&reference.id)
        || !matches!(&reference.kind,ExprKind::Ident(n) if n==&parent.name)
        || p.types.get(call.id as usize) != Some(&Type::Task)
        || args.len() != parent.params.len()
    {
        return None;
    }
    let names = args
        .iter()
        .zip(&parent.params)
        .map(|(arg, (_, ty))| {
            local_name(p, arg, ty).or_else(|| {
                // LaunchWith has no contextual argument projection. Defer
                // just this owner to the shared lexical initializer proof.
                if token.is_some() && matches!(ty, Type::Arc(t) if **t == Type::Int(IntTy::I64)) {
                    local_name(p, arg, &Type::Arc(Box::new(Type::Int(IntTy::I32))))
                } else {
                    None
                }
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(Site {
        names,
        proof: ScopeLaunch {
            id: call.id,
            worker_ref: reference.id,
            arguments: args.iter().map(|e| e.id).collect(),
            assignment,
            token,
        },
    })
}

fn arm<'a>(
    p: &CheckedProject,
    parent: &FnDef,
    refs: &BTreeSet<ExprId>,
    branch: &'a Block,
    scope: &str,
    token: Option<&str>,
) -> Option<Site<'a>> {
    let [Stmt::Assign {
        op: AssignOp::Set,
        target,
        value,
        ..
    }] = branch.stmts.as_slice()
    else {
        return None;
    };
    if local_name(p, target, &Type::Task)? != scope {
        return None;
    }
    site(p, parent, refs, value, Some(target.id), token)
}

impl Entry {
    pub(super) fn prove(
        p: &CheckedProject,
        parent: &FnDef,
        slots: [usize; 3],
        owner: Option<usize>,
    ) -> Option<Self> {
        let refs = references(p, parent)?;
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
        match (refs.len(), owner) {
            (1, None) => {
                let root = main.body.as_ref()?;
                let ranges = root.stmts.iter().filter_map(|stmt| match stmt {
                    Stmt::For { body, .. } => Some(body),
                    _ => None,
                });
                std::iter::once(root).chain(ranges).find_map(|block| {
                    block.stmts.iter().enumerate().find_map(|(index, stmt)| {
                        let Stmt::Let {
                            mutable: false,
                            ty: None,
                            init,
                            ..
                        } = stmt
                        else {
                            return None;
                        };
                        let single = site(p, parent, &refs, init, None, None)?;
                        Self::handoff(p, block, index, slots, vec![single], None)
                    })
                })
            }
            (2, Some(owner)) => p
                .functions
                .values()
                .filter(|f| f.module == p.entry && f.name != "main")
                .find_map(|f| {
                    let [(param, Type::Int(IntTy::I64))] = f.params.as_slice() else {
                        return None;
                    };
                    let block = f.body.as_ref()?;
                    block.stmts.windows(3).enumerate().find_map(|(index, _)| {
                        let mut entry =
                            Self::choice(p, parent, &refs, slots, owner, (param, block), index)?;
                        entry.driver = Some(f.key.clone());
                        Some(entry)
                    })
                }),
            _ => None,
        }
    }

    // The helper still needs all incoming references certified by the
    // ordinary direct-driver pass. No code can run between token creation,
    // initialization of the handle, the two exclusive arms and Receive.
    fn choice(
        p: &CheckedProject,
        parent: &FnDef,
        refs: &BTreeSet<ExprId>,
        slots: [usize; 3],
        owner: usize,
        driver: (&str, &Block),
        index: usize,
    ) -> Option<Self> {
        let (param, block) = driver;
        let window = block.stmts.get(index..index + 3)?;
        let [Stmt::Let {
            name: token,
            mutable: false,
            ty: None,
            init: mint,
            ..
        }, Stmt::Let {
            name: scope,
            mutable: true,
            ty: None,
            init: external,
            ..
        }, Stmt::If {
            cond,
            then_block,
            else_block: Some(other),
            ..
        }] = window
        else {
            return None;
        };
        if !builtin(p, mint, "Cancel.Token")?.is_empty()
            || p.types.get(mint.id as usize) != Some(&Type::Cancellation)
        {
            return None;
        }
        let ExprKind::Binary {
            op: BinOp::Eq,
            left,
            right,
        } = &cond.kind
        else {
            return None;
        };
        if !matches!(right.kind, ExprKind::Int(_))
            || local_name(p, left, &Type::Int(IntTy::I64))? != param
            || p.types.get(cond.id as usize) != Some(&Type::Bool)
        {
            return None;
        }
        let with = arm(p, parent, refs, then_block, scope, Some(token))?;
        let linked = arm(p, parent, refs, other, scope, None)?;
        if with.names != linked.names
            || with.proof.worker_ref == linked.proof.worker_ref
            || with.proof.id == linked.proof.id
            || with.proof.assignment == linked.proof.assignment
            || with.names[slots[0]] != local_name(p, external, &Type::Task)?
        {
            return None;
        }
        let mut entry = Self::handoff(p, block, index + 2, slots, vec![with, linked], Some(owner))?;
        entry.choice = Some(Choice {
            source: external.id,
            condition: cond.id,
            parameter: left.id,
            constant: right.id,
            token: mint.id,
        });
        Some(entry)
    }

    fn handoff(
        p: &CheckedProject,
        block: &Block,
        index: usize,
        slots: [usize; 3],
        sites: Vec<Site<'_>>,
        owner: Option<usize>,
    ) -> Option<Self> {
        let before = &block.stmts[..index];
        let args = &sites.first()?.names;
        let [origin, name, sink] = slots.map(|i| args[i]);
        let target = initializer(before, origin)?;
        // An ordinary Task created earlier cannot be this new parent or a
        // descendant. Cycle is not a terminal Unit outcome.
        builtin(p, target, "Task.Launch")?;
        let create = initializer(before, name)?;
        let [capacity] = builtin(p, create, "Channel.Create")? else {
            return None;
        };
        let effects = initializer(before, sink)?;
        let transport = Type::Channel(Box::new(Type::Task));
        let output = Type::Channel(Box::new(Type::Int(IntTy::I64)));
        if !matches!(capacity.kind, ExprKind::Int(1))
            || p.types.get(target.id as usize) != Some(&Type::Task)
            || p.types.get(create.id as usize) != Some(&transport)
            || p.types.get(effects.id as usize) != Some(&output)
        {
            return None;
        }
        let mut sources = vec![target.id, effects.id];
        let mut widened_literal = None;
        if let Some(index) = owner {
            let [with, linked] = sites.as_slice() else {
                return None;
            };
            // Both alternatives must forward this checked channel creation,
            // not a same-typed alias or a stale initializer resolution.
            if builtin(p, effects, "Channel.Create")?.len() != 1 {
                return None;
            }
            let arc = initializer(before, args[index])?;
            let [payload] = builtin(p, arc, "Arc.New")? else {
                return None;
            };
            let initialized = p.types.get(arc.id as usize)?;
            let projected = Type::Arc(Box::new(Type::Int(IntTy::I64)));
            // The arms already name the same immutable local. The token arm
            // must still see its actual type, the linked arm its formal type.
            if p.types.get(with.proof.arguments[index] as usize) != Some(initialized)
                || p.types.get(linked.proof.arguments[index] as usize) != Some(&projected)
            {
                return None;
            }
            if initialized != &projected {
                // Both runtimes store signed Arc payloads as i64. This is
                // the original handle, not an allocation or a numeric cast.
                let ExprKind::Int(value) = payload.kind else {
                    return None;
                };
                if i32::try_from(value).is_err()
                    || p.types.get(payload.id as usize) != Some(&Type::LitInt(value))
                    || !matches!(p.resolutions.get(payload.id as usize), Some(Res::None))
                    || initialized != &Type::Arc(Box::new(Type::Int(IntTy::I32)))
                {
                    return None;
                }
                widened_literal = Some((payload.id, value));
            }
            sources.push(arc.id);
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
        let mut allowed: Vec<_> = sites.iter().map(|s| s.proof.arguments[slots[1]]).collect();
        allowed.push(destination.id);
        if local_name(p, destination, &transport)? != name
            || p.types.get(receive.id as usize) != Some(&Type::Task)
            || !(Exclusive {
                name,
                allowed: &allowed,
                assigned: match sites.as_slice() {
                    [a, b] => {
                        let Stmt::Let { name, .. } = &block.stmts[index - 1] else {
                            return None;
                        };
                        Some((name.as_str(), [a.proof.assignment?, b.proof.assignment?]))
                    }
                    _ => None,
                },
            })
            .block(block)
        {
            return None;
        }
        Some(Self {
            launches: sites.into_iter().map(|s| s.proof).collect(),
            driver: None,
            choice: None,
            create: create.id,
            receive: receive.id,
            destination: destination.id,
            sources,
            widened_literal,
        })
    }
}
