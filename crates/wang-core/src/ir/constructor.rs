//! Constructor operands are matched to the checked definition, not to the
//! order in which fields were spelled in a particular literal.
use crate::ast::{Expr, ExprKind};
use crate::checker::{CheckedProject, Res, StructDef};
use crate::layout::{ValueFieldKind, ValueLayout, ValueSlot};
use crate::types::{FixedArrayElement, IntTy, Type, UIntTy};

pub struct ConstructorPlan<'a> {
    pub definition: &'a StructDef,
    layout: Option<&'a ValueLayout>,
    source_fields: &'a [(String, Expr)],
    checked_types: &'a [Type],
}

#[derive(Clone, Copy)]
pub struct FieldInitializer<'a> {
    pub index: usize,
    pub name: &'a str,
    pub ty: &'a Type,
    pub expression: &'a Expr,
    pub register: Option<ValueSlot>,
}

impl<'a> FieldInitializer<'a> {
    /// Fixed fields consume their checked element expressions directly, never
    /// an intermediate heap array. Declaration order is the caller's plan.
    pub fn fixed_elements(
        self,
    ) -> Result<Option<impl Iterator<Item = (ValueSlot, &'a Expr)>>, String> {
        let Some(slot) = self.register else {
            return Ok(None);
        };
        let ValueFieldKind::FixedArray(shape) = slot.kind else {
            return Ok(None);
        };
        let ExprKind::Array(items) = &self.expression.kind else {
            return Err("fixed inline field requires a checked literal".into());
        };
        if !slot.matches_type(self.ty) || items.len() != shape.count() {
            return Err("invalid checked inline field shape".into());
        }
        Ok(Some(items.iter().enumerate().map(move |(index, expr)| {
            (
                slot.fixed_element(index).expect("checked inline lane"),
                expr,
            )
        })))
    }
}

impl<'a> ConstructorPlan<'a> {
    pub fn lower(project: &'a CheckedProject, literal: &'a Expr) -> Result<Self, String> {
        let ExprKind::StructLit { fields, .. } = &literal.kind else {
            return Err("expected a checked constructor".into());
        };
        let Some(Res::StructCtor { key }) = project.resolutions.get(literal.id as usize) else {
            return Err("unresolved struct literal".into());
        };
        let definition = project
            .structs
            .get(key)
            .ok_or_else(|| format!("unknown struct `{key}`"))?;
        if fields.len() != definition.fields.len() {
            return Err(format!(
                "constructor `{key}` requires all fields exactly once"
            ));
        }
        let layout = if definition.is_value {
            Some(
                project
                    .value_layout(key)
                    .ok_or("missing checked constructor layout")?,
            )
        } else {
            None
        };
        Ok(Self {
            definition,
            layout,
            source_fields: fields,
            checked_types: &project.types,
        })
    }

    pub fn initializers(&self) -> impl Iterator<Item = Result<FieldInitializer<'a>, String>> {
        let source_fields = self.source_fields;
        let layout = self.layout;
        let types = self.checked_types;
        self.definition
            .fields
            .iter()
            .enumerate()
            .map(move |(index, (name, ty, _))| {
                // Common declaration-order literals need no search or heap map.
                let expression = source_fields
                    .get(index)
                    .filter(|(field, _)| field == name)
                    .or_else(|| source_fields.iter().find(|(field, _)| field == name))
                    .map(|(_, value)| value)
                    .ok_or_else(|| format!("missing field `{name}`"))?;
                let register = layout
                    .map(|layout| {
                        layout
                            .fields
                            .get(index)
                            .filter(|field| &field.name == name)
                            .and_then(|field| field.checked_slot(ty))
                            .ok_or("incompatible checked constructor layout")
                    })
                    .transpose()?;
                // Both integer kinds arrive as I64 on the native backend.
                // Authorize the operand by its checked type, not that carrier.
                if let Some(slot) = register {
                    let unsigned = |dest, expr: &Expr| {
                        types.get(expr.id as usize)
                            .is_some_and(|ty| crate::layout::unsigned_operand(dest, ty))
                    };
                    let valid = match slot.kind {
                        ValueFieldKind::Int64 => {
                            types.get(expression.id as usize) == Some(&Type::Int(IntTy::I64))
                        }
                        ValueFieldKind::UInt32 => unsigned(UIntTy::U32, expression),
                        ValueFieldKind::UInt64 => unsigned(UIntTy::U64, expression),
                        ValueFieldKind::Record | ValueFieldKind::OwnedArcI64 => {
                            types.get(expression.id as usize) == Some(ty)
                        }
                        ValueFieldKind::FixedArray(shape) => {
                            let (Type::FixedFieldArray(decl), ExprKind::Array(items)) =
                                (ty, &expression.kind)
                            else {
                                return Err("invalid checked inline field literal".into());
                            };
                            types.get(expression.id as usize) == Some(ty)
                                && items.len() == shape.count()
                                && items.iter().enumerate().all(|(index, item)| {
                                    let Some(part) = slot.fixed_element(index) else {
                                        return false;
                                    };
                                    let Some(actual) = types.get(item.id as usize) else {
                                        return false;
                                    };
                                    match &decl.element {
                                        FixedArrayElement::UInt32 => unsigned(UIntTy::U32, item),
                                        FixedArrayElement::UInt64 => unsigned(UIntTy::U64, item),
                                        FixedArrayElement::Record(key) => {
                                            matches!(actual, Type::Struct(k) if k == key)
                                        }
                                        _ => part.matches_type(actual),
                                    }
                                })
                        }
                        _ => true,
                    };
                    if !valid {
                        return Err("unverified record initializer".into());
                    }
                }
                Ok(FieldInitializer {
                    index,
                    name,
                    ty,
                    expression,
                    register,
                })
            })
    }
}
