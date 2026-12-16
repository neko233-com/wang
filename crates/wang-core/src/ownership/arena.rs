//! Direct lexical Arena.Begin/Alloc bindings and their local copies.
use super::State;
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::ir::{Call, CallTarget};
use crate::Type;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Origin {
    frame: Option<ExprId>,
    // The slot's checked type is not the frame's type. Keep its initializer
    // as a type witness without cloning Type into every flow snapshot.
    typed_at: Option<ExprId>,
    may_be_ended: bool,
    may_have_external_owner: bool,
}

impl Origin {
    pub(super) fn merge(&mut self, other: Self) {
        if self.frame != other.frame {
            self.frame = None;
        }
        // A join combines paths for the same declaration. Assignment may
        // forget its origin on one path but cannot change the declared type.
        self.typed_at = self.typed_at.or(other.typed_at);
        self.may_be_ended |= other.may_be_ended;
        self.may_have_external_owner |= other.may_have_external_owner;
    }
}

pub(super) fn begins_frame(resolution: &Res) -> bool {
    matches!(resolution, Res::Builtin { name } if name == "Arena.Begin")
}

fn direct_owner(state: &State, receiver: &Expr) -> Origin {
    let ExprKind::Ident(name) = &receiver.kind else {
        return Origin::default();
    };
    state
        .binding(name)
        .map_or_else(Origin::default, |binding| binding.arena)
}

pub(super) fn binding(project: &CheckedProject, state: &State, init: &Expr) -> Origin {
    let id = init.id as usize;
    let Some(ty @ (Type::Arena | Type::ArenaRef(_))) = project.types.get(id) else {
        return Origin::default();
    };
    if matches!(init.kind, ExprKind::Ident(_))
        && matches!(project.resolutions.get(id), Some(Res::None))
    {
        // The initializer is already coerced. Do not infer a same-type copy
        // from the destination alone (e.g. ArenaRef widening).
        let origin = direct_owner(state, init);
        return match origin.typed_at {
            Some(at) if project.types.get(at as usize) == Some(ty) => origin,
            _ => Origin::default(),
        };
    }
    let Some(call) = project
        .resolutions
        .get(id)
        .and_then(|r| Call::lower(init, r))
    else {
        return Origin::default();
    };
    match call.target {
        CallTarget::Builtin("Arena.Begin") => Origin {
            frame: Some(init.id),
            typed_at: Some(init.id),
            may_be_ended: false,
            may_have_external_owner: false,
        },
        CallTarget::BuiltinMethod {
            name: "Alloc",
            receiver,
        } if project.types.get(receiver.id as usize) == Some(&Type::Arena) => Origin {
            typed_at: Some(init.id),
            ..direct_owner(state, receiver)
        },
        // No provenance from an opaque operation or heap store.
        _ => Origin::default(),
    }
}

/// A resolved same-type local weak copy can carry its existing frame fact.
/// This creates no origin for calls, erased values or owner assignments.
pub(super) fn assigned_weak_copy(
    project: &CheckedProject,
    state: &State,
    rhs: &Expr,
    destination: &Type,
) -> Origin {
    if !matches!(destination, Type::ArenaRef(_))
        || !matches!(rhs.kind, ExprKind::Ident(_))
        || project.types.get(rhs.id as usize) != Some(destination)
    {
        return Origin::default();
    }
    let origin = binding(project, state, rhs);
    if origin.frame.is_some() { origin } else { Origin::default() }
}

fn witnessed_type<'a>(project: &'a CheckedProject, origin: Origin) -> Option<&'a Type> {
    project.types.get(origin.typed_at? as usize)
}

fn local_owner(project: &CheckedProject, state: &State, expr: &Expr) -> Origin {
    if !matches!(project.resolutions.get(expr.id as usize), Some(Res::None)) {
        return Origin::default();
    }
    let origin = direct_owner(state, expr);
    if witnessed_type(project, origin) == Some(&Type::Arena) { origin } else { Origin::default() }
}

/// Only a lexical binding copied at the same concrete owner type is known
/// not to publish the strong handle. An erased copy loses the local proof.
pub(super) fn copies_local_owner(project: &CheckedProject, state: &State, expr: &Expr) -> bool {
    project.types.get(expr.id as usize) == Some(&Type::Arena)
        && local_owner(project, state, expr).frame.is_some()
}

pub(super) fn is_owner_receiver(project: &CheckedProject, call: &Call<'_>, operand: &Expr) -> bool {
    matches!(call.target, CallTarget::BuiltinMethod { name: "Alloc" | "Len" | "End", receiver }
        if receiver.id == operand.id && project.types.get(receiver.id as usize) == Some(&Type::Arena))
}

/// Outside exact local copies and intrinsic receiver reads, a strong owner
/// might be stored or retained. Forfeit the proof for every alias of that
/// frame, including slots already allocated from it. Do not infer a drop
/// merely because an opaque call or expression returned no owner value.
pub(super) fn expose_owner(project: &CheckedProject, state: &mut State, expr: &Expr) {
    let Some(frame) = local_owner(project, state, expr).frame else { return };
    for binding in state.scopes.iter_mut().flat_map(|scope| scope.values_mut()) {
        if binding.arena.frame == Some(frame) {
            binding.arena.may_have_external_owner = true;
        }
    }
}

/// ArenaRef holds a weak reference. Returning one with only lexical strong
/// owners leaves it expired. Limit this rule to direct slot aliases and
/// resolved Alloc returns; no lifetime inference through heap or callees.
pub(super) fn returns_local_slot(project: &CheckedProject, state: &State, expr: &Expr) -> bool {
    if matches!(&expr.kind, ExprKind::Ident(_))
        && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
    {
        let slot = direct_owner(state, expr);
        return matches!(witnessed_type(project, slot), Some(Type::ArenaRef(_)))
            && slot.frame.is_some() && !slot.may_have_external_owner;
    }
    let Some(call) = project.resolutions.get(expr.id as usize).and_then(|res| Call::lower(expr, res))
        else { return false };
    let CallTarget::BuiltinMethod { name: "Alloc", receiver } = call.target else { return false };
    if project.types.get(receiver.id as usize) != Some(&Type::Arena) {
        return false;
    }
    let owner = local_owner(project, state, receiver);
    (owner.frame.is_some() && !owner.may_have_external_owner)
        || project.resolutions.get(receiver.id as usize).and_then(|res| Call::lower(receiver, res))
            .is_some_and(|call| matches!(call.target, CallTarget::Builtin("Arena.Begin")))
}

/// Apply the checked operation in actual operand order, after evaluating args.
pub(super) fn observe<'a>(
    project: &CheckedProject,
    state: &mut State,
    call: Call<'a>,
) -> Option<(&'a Expr, &'static str)> {
    let CallTarget::BuiltinMethod { name, receiver } = call.target else {
        return None;
    };
    let origin = direct_owner(state, receiver);
    match (project.types.get(receiver.id as usize), name) {
        (Some(Type::Arena), "End") => {
            if let Some(frame) = origin.frame {
                for binding in state.scopes.iter_mut().flat_map(|scope| scope.values_mut()) {
                    if binding.arena.frame == Some(frame) {
                        binding.arena.may_be_ended = true;
                    }
                }
            }
        }
        (Some(Type::Arena), "Alloc") if origin.may_be_ended => {
            return Some((
                receiver,
                "arena frame may already be ended; allocate before End or use a fresh frame",
            ));
        }
        (Some(Type::ArenaRef(_)), "Get") if origin.may_be_ended => {
            return Some((
                receiver,
                "arena slot's frame may already be ended; read the slot before End",
            ));
        }
        _ => {}
    }
    None
}
