//! Checked ownership through identity casts of the one local optional reference.
use crate::ast::{Expr, ExprKind};
use crate::checker::{CheckedProject, Res};
use crate::types::{InlineSum, InlineVariant, IntTy, Type};

use super::{Call, CallTarget, Inputs};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionReferenceOrigin {
    Borrowed,
    Owned,
}

/// Authenticate the complete chain. Other casts, including erasure or
/// casts of a different sum, do not inherit a native ownership receipt.
pub fn checked_option_reference_cast_origin(
    project: &CheckedProject,
    mut expression: &Expr,
) -> Option<OptionReferenceOrigin> {
    let ty = InlineSum::RcOptionI64.ty();
    let mut cast = false;
    loop {
        if project.types.get(expression.id as usize)? != &ty {
            return None;
        }
        let resolution = project.resolutions.get(expression.id as usize)?;
        if matches!(expression.kind, ExprKind::Cast { .. }) {
            let Res::Compute { op } = resolution else { return None; };
            let Inputs::Cast(inner) = op.bind(expression).ok()? else { return None; };
            expression = inner;
            cast = true;
            continue;
        }
        if !cast {
            return None;
        }
        return match (&expression.kind, resolution) {
            (ExprKind::Ident(_), Res::None) => Some(OptionReferenceOrigin::Borrowed),
            (ExprKind::Match { .. }, Res::None) => Some(OptionReferenceOrigin::Owned),
            (ExprKind::Call { .. }, _) => {
                let call = Call::lower(expression, resolution)?;
                match call.target {
                    CallTarget::BuiltinMethod { name: "Upgrade", receiver }
                        if call.arguments().is_empty()
                            && matches!(project.types.get(receiver.id as usize),
                                Some(Type::Weak(inner)) if **inner == Type::Int(IntTy::I64)) =>
                        Some(OptionReferenceOrigin::Owned),
                    CallTarget::Function { module, name, is_extern: false, .. }
                        if project.functions.get(&format!("m{module}::{name}"))?.ret == ty =>
                        Some(OptionReferenceOrigin::Owned),
                    CallTarget::InlineSum { variant: InlineVariant::None, layout: InlineSum::RcOptionI64 } =>
                        Some(OptionReferenceOrigin::Owned),
                    _ => None,
                }
            }
            _ => None,
        };
    }
}
