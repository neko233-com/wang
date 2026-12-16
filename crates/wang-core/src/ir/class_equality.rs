//! The shared operand and field plan for bounded same-nominal class equality.
use crate::ast::{BinOp, Expr, ExprId, ExprKind};
use crate::checker::{CheckedProject, Res, StructDef};
use crate::ir::{AssertionInput, Call, Inputs};
use crate::types::{IntTy, Type};
use crate::value::{values_equal, Value};
use std::rc::Rc;

pub const CLASS_EQUALITY_ERROR: &str =
    "E_NATIVE_CLASS_EQUALITY: Win64 class equality requires the same concrete class, at most eight int32/bool/regular enum fields and initialized constructors or immutable local aliases";
pub const CLASS_EQUALITY_WRITE_ERROR: &str =
    "E_NATIVE_CLASS_EQUALITY: Win64 class equality cannot prove scalar slots in a program with an unchecked reflective field write";
const MAX_FIELDS: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClassEqualityField {
    Int32,
    Bool,
    EnumI64,
}

fn field_kind(ty: &Type) -> Option<ClassEqualityField> {
    match ty {
        Type::Int(IntTy::I32) => Some(ClassEqualityField::Int32),
        Type::Bool => Some(ClassEqualityField::Bool),
        Type::Enum(_) => Some(ClassEqualityField::EnumI64),
        _ => None,
    }
}

fn supports(def: &StructDef) -> bool {
    !def.is_value
        && def.type_params.is_empty()
        && def.generic_instance.is_none()
        && def.fields.len() <= MAX_FIELDS
        && def.fields.iter().enumerate().all(|(i, (name, ty, _))| {
            field_kind(ty).is_some() && !def.fields[..i].iter().any(|(other, _, _)| other == name)
        })
}

fn regular_enums_match(project: &CheckedProject, def: &StructDef) -> bool {
    def.fields.iter().all(|(_, ty, _)| match ty {
        Type::Enum(key) => project.enums.get(key).is_some_and(|decl| {
            decl.key == *key && decl.variants.iter().all(|variant| variant.case_signature.is_none())
        }),
        _ => true,
    })
}

/// Only the explicit constructor which the checker resolved, with every
/// declared field initialized exactly once at its checked scalar type.
pub(crate) fn checked_class_constructor(
    def: &StructDef,
    expr: &Expr,
    types: &[Type],
    resolutions: &[Res],
) -> bool {
    let ExprKind::StructLit { fields, .. } = &expr.kind else {
        return false;
    };
    supports(def)
        && matches!(types.get(expr.id as usize), Some(Type::Struct(key)) if key == &def.key)
        && matches!(resolutions.get(expr.id as usize), Some(Res::StructCtor { key }) if key == &def.key)
        && fields.len() == def.fields.len()
        && def.fields.iter().all(|(name, ty, _)| {
            let mut matches = fields.iter().filter(|(field, _)| field == name);
            matches.next().is_some_and(|(_, value)| types.get(value.id as usize) == Some(ty))
                && matches.next().is_none()
        })
}

/// No type-name or raw handle alone proves an operand. An immutable local
/// read carries its checked originating constructor ID, not its variable name.
pub struct ClassEqualityPlan<'a> {
    left: &'a Expr,
    right: &'a Expr,
    constructors: [ExprId; 2],
    def: &'a StructDef,
    negate: bool,
}

impl<'a> ClassEqualityPlan<'a> {
    /// Recheck the constructor when recording the native SSA definition.
    pub fn certifies_constructor(project: &CheckedProject, expr: &Expr) -> bool {
        let Some(Res::StructCtor { key }) = project.resolutions.get(expr.id as usize) else {
            return false;
        };
        project.structs.get(key).is_some_and(|def| {
            regular_enums_match(project, def)
                && checked_class_constructor(def, expr, &project.types, &project.resolutions)
        })
    }

    /// Project only an actual checked binary or resolved core assertion site.
    /// For assertions the existing failure successor consumes plain equality.
    pub fn lower(project: &'a CheckedProject, site: &'a Expr) -> Result<Option<Self>, &'static str> {
        let resolution = project.resolutions.get(site.id as usize);
        let (left, right, negate) = match (resolution, &site.kind) {
            (Some(Res::Compute { op }), ExprKind::Binary { op: source @ (BinOp::Eq | BinOp::Ne), .. }) => {
                let Inputs::Binary(checked, left, right) = op.bind(site)? else {
                    return Err("invalid checked equality instruction");
                };
                if checked != *source {
                    return Err("invalid checked equality operator");
                }
                (left, right, checked == BinOp::Ne)
            }
            (Some(res @ Res::Builtin { .. }), ExprKind::Call { .. }) => {
                let Some(assertion) = Call::lower(site, res).ok_or("invalid checked call")?.assertion()? else {
                    return Ok(None);
                };
                let AssertionInput::Equality(left, right) = assertion.input else {
                    return Ok(None);
                };
                (left, right, false)
            }
            _ => return Ok(None),
        };

        let class_key = |expr: &Expr| match project.types.get(expr.id as usize) {
            Some(Type::Struct(key)) if project.structs.get(key).is_some_and(|def| !def.is_value) => {
                Some(key.as_str())
            }
            _ => None,
        };
        let key = match (class_key(left), class_key(right)) {
            (None, None) => return Ok(None),
            (Some(a), Some(b)) if a == b => a,
            _ => return Err(CLASS_EQUALITY_ERROR),
        };
        if project.class_equality_unchecked_write {
            return Err(CLASS_EQUALITY_WRITE_ERROR);
        }
        let def = project.structs.get(key).filter(|def| {
            def.key == key && supports(def) && regular_enums_match(project, def)
        }).ok_or(CLASS_EQUALITY_ERROR)?;
        let constructor = |expr: &Expr| {
            if checked_class_constructor(def, expr, &project.types, &project.resolutions) {
                return Some(expr.id);
            }
            if !matches!(expr.kind, ExprKind::Ident(_))
                || !matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            {
                return None;
            }
            let id = *project.class_equality_origins.get(&expr.id)?;
            matches!(project.resolutions.get(id as usize), Some(Res::StructCtor { key: origin })
                if origin == key && project.types.get(id as usize) == project.types.get(expr.id as usize))
                .then_some(id)
        };
        let constructors = [constructor(left).ok_or(CLASS_EQUALITY_ERROR)?,
            constructor(right).ok_or(CLASS_EQUALITY_ERROR)?];
        Ok(Some(Self { left, right, constructors, def, negate }))
    }

    pub fn operands(&self) -> [(&'a Expr, ExprId); 2] {
        [(self.left, self.constructors[0]), (self.right, self.constructors[1])]
    }

    pub fn fields(&self) -> impl Iterator<Item = (usize, &str, ClassEqualityField)> + '_ {
        self.def.fields.iter().enumerate().map(|(i, (name, ty, _))| {
            (i, name.as_str(), field_kind(ty).expect("validated scalar equality field"))
        })
    }

    pub const fn result(&self, equal: bool) -> bool {
        equal != self.negate
    }

    /// Consume the same field recipe in the VM. A nonmatching runtime value
    /// keeps the existing VM semantics, not a new denial at an embedding edge.
    pub(crate) fn evaluate(&self, lhs: &Value, rhs: &Value) -> bool {
        let compare = || {
            let (Value::Obj(a), Value::Obj(b)) = (lhs, rhs) else { return None };
            if Rc::ptr_eq(a, b) {
                return Some(true);
            }
            let (a, b) = (a.borrow(), b.borrow());
            if a.key != self.def.key || b.key != self.def.key
                || a.fields.len() != self.def.fields.len() || b.fields.len() != self.def.fields.len()
            {
                return None;
            }
            let mut equal = true;
            for (_, name, kind) in self.fields() {
                equal &= match (kind, a.get(name)?, b.get(name)?) {
                    (ClassEqualityField::Int32 | ClassEqualityField::EnumI64, Value::Int(a), Value::Int(b)) => a == b,
                    (ClassEqualityField::Bool, Value::Bool(a), Value::Bool(b)) => a == b,
                    _ => return None,
                };
            }
            Some(equal)
        };
        self.result(compare().unwrap_or_else(|| values_equal(lhs, rhs)))
    }
}
