//! Pure signature admission for library-bound declarations only. No symbol
//! lookup, host callback policy, or raw Ptr.Call* behavior lives here.
use super::{FnDef, Type, MAX_ARGS, MAX_FLOAT_ARGS};
use crate::ast::FnDecl;
use crate::source::Span;
use crate::types::{FloatTy, IntTy, UIntTy};

#[derive(Clone, Copy)]
pub(super) enum Slot {
    Signed(IntTy),
    Unsigned(UIntTy),
    Float(FloatTy),
    Pointer,
}

// No fallback class. In particular, the zero-copy buffer rule applies to a
// *value* bound to a declared ptr, never to a by-value buffer declaration.
fn scalar(ty: &Type) -> Option<Slot> {
    match ty {
        Type::Int(width) => Some(Slot::Signed(*width)),
        Type::UInt(width) => Some(Slot::Unsigned(*width)),
        Type::Float(width) => Some(Slot::Float(*width)),
        Type::Ptr => Some(Slot::Pointer),
        _ => None,
    }
}

enum Location {
    Declaration,
    Parameter(usize),
    Result,
}

pub(crate) const LIBRARY_NAME_CODE: &str = "E_FFI_LIBRARY";

/// Validate the exact decoded library name before it becomes an OS C string.
/// This intentionally applies only to typed, library-bound extern declarations.
pub(crate) fn library_name_error(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some("extern DLL library name must not be empty")
    } else if name.contains('\0') {
        Some("extern DLL library name must not contain NUL")
    } else {
        None
    }
}

pub(super) struct Signature {
    pub(super) params: Vec<Slot>,
    pub(super) result: Option<Slot>,
}

fn classify(
    params: &[(String, Type)],
    result: &Type,
    generic: bool,
) -> Result<Signature, (Location, String)> {
    if generic {
        return Err((
            Location::Declaration,
            "requires a concrete non-generic signature".into(),
        ));
    }
    if params.len() > MAX_ARGS {
        return Err((
            Location::Parameter(MAX_ARGS),
            format!("allows at most {MAX_ARGS} parameters"),
        ));
    }
    let mut floats = 0;
    let mut slots = Vec::with_capacity(params.len());
    for (index, (name, ty)) in params.iter().enumerate() {
        let slot = scalar(ty).ok_or_else(|| {
            (
                Location::Parameter(index),
                format!("cannot pass parameter `{name}` of type `{ty}` by value"),
            )
        })?;
        if matches!(slot, Slot::Float(_)) {
            floats += 1;
            if floats > MAX_FLOAT_ARGS {
                return Err((
                    Location::Parameter(index),
                    format!("allows at most {MAX_FLOAT_ARGS} floating-point parameters"),
                ));
            }
        }
        slots.push(slot);
    }
    let result = match result {
        Type::Void => None,
        ty => Some(scalar(ty).ok_or_else(|| {
            (Location::Result, format!("cannot return `{ty}` by value"))
        })?),
    };
    Ok(Signature { params: slots, result })
}

// The checker has the original type spans. Other consumers recheck the same
// resolved slots, rather than relying on display names or a previous build.
pub(crate) fn declaration_error(
    decl: &FnDecl,
    params: &[(String, Type)],
    result: &Type,
) -> Option<(Span, String)> {
    decl.dll.as_ref()?;
    let (location, reason) = classify(params, result, !decl.type_params.is_empty()).err()?;
    let span = match location {
        Location::Declaration => decl.span,
        Location::Parameter(index) => decl.params[index].ty.span,
        Location::Result => decl.ret.as_ref().map_or(decl.span, |ty| ty.span),
    };
    Some((span, format!("extern DLL function `{}` {reason}", decl.name)))
}

pub(super) fn binding(f: &FnDef) -> Result<Signature, String> {
    classify(&f.params, &f.ret, !f.type_params.is_empty())
        .map_err(|(_, reason)| format!("extern DLL function `{}` {reason}", f.name))
}
