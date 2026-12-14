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
        },
        CallTarget::BuiltinMethod {
            name: "Alloc",
            receiver,
        } if project.types.get(receiver.id as usize) == Some(&Type::Arena) => Origin {
            typed_at: Some(init.id),
            ..direct_owner(state, receiver)
        },
        // No propagation via heap stores or reassignments: a repeated Begin
        // site may produce another frame.
        _ => Origin::default(),
    }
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
