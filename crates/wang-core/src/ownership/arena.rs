//! Direct lexical Arena.Begin/Alloc bindings in the shared ownership flow.
use super::State;
use crate::ast::{Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::ir::{Call, CallTarget};
use crate::Type;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Origin {
    frame: Option<ExprId>,
    may_be_ended: bool,
}

impl Origin {
    pub(super) fn merge(&mut self, other: Self) {
        if self.frame != other.frame {
            self.frame = None;
        }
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
    let Some(call) = project
        .resolutions
        .get(init.id as usize)
        .and_then(|r| Call::lower(init, r))
    else {
        return Origin::default();
    };
    match call.target {
        CallTarget::Builtin("Arena.Begin") => Origin {
            frame: Some(init.id),
            may_be_ended: false,
        },
        CallTarget::BuiltinMethod {
            name: "Alloc",
            receiver,
        } if project.types.get(receiver.id as usize) == Some(&Type::Arena) => {
            direct_owner(state, receiver)
        }
        // Do not propagate an identity through aliases, heap stores, or
        // reassignments: a repeated Begin site may produce another frame.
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
