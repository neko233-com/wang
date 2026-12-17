//! A statically known class and field spelling for reflected writes.
use crate::ast::Expr;
use crate::checker::{CheckedProject, StructDef};
use crate::{Type, Value};

#[derive(Clone, Copy)]
pub enum FieldWriteSlot<'a> {
    Missing,
    Readonly(&'a str),
    /// Excluded from reflected writes even when a dynamic name later
    /// identifies this exact checked class and physical slot.
    ExplicitOnly(&'a str),
    Writable {
        index: usize,
        name: &'a str,
        ty: &'a Type,
    },
}

#[derive(Clone, Copy)]
pub struct FieldWrite<'a> {
    definition: &'a StructDef,
    pub slot: FieldWriteSlot<'a>,
}

impl<'a> FieldWrite<'a> {
    pub fn explicit_only_error(field: &str) -> String {
        format!("Reflect.FieldSet cannot write explicit Option field `{field}`; use a typed field assignment")
    }

    pub fn resolve(definition: &'a StructDef, name: &str) -> Option<Self> {
        if definition.is_value || definition.generic_instance.is_some() {
            return None;
        }
        let slot = match definition
            .fields
            .iter()
            .enumerate()
            .find(|(_, (field, _, _))| field == name)
        {
            Some((_, (field, _, _))) if definition.readonly_fields.contains(field) => {
                FieldWriteSlot::Readonly(field)
            }
            Some((_, (field, ty, _))) if ty.direct_inline_sum().is_some() => {
                FieldWriteSlot::ExplicitOnly(field)
            }
            Some((index, (field, ty, _))) => FieldWriteSlot::Writable {
                index,
                name: field,
                ty,
            },
            None => FieldWriteSlot::Missing,
        };
        Some(Self { definition, slot })
    }

    pub fn bind(project: &'a CheckedProject, args: &[Expr]) -> Option<Self> {
        let [receiver, field, _] = args else {
            return None;
        };
        let Some(Type::Struct(key)) = project.types.get(receiver.id as usize) else {
            return None;
        };
        Self::resolve(project.structs.get(key)?, &super::literal(field)?)
    }

    pub(crate) fn apply(self, values: Vec<Value>) -> Result<Value, String> {
        let Ok([Value::Obj(handle), Value::Str(_), value]) = <[Value; 3]>::try_from(values) else {
            return Err("invalid checked Reflect.FieldSet operands".into());
        };
        let mut object = handle.borrow_mut();
        if object.key != self.definition.key {
            return Err("Reflect.FieldSet receiver has a different nominal class".into());
        }
        let (index, name) = match self.slot {
            FieldWriteSlot::Missing => return Ok(Value::Bool(false)),
            FieldWriteSlot::Readonly(name) => return Err(format!("field `{name}` is readonly")),
            FieldWriteSlot::ExplicitOnly(name) => return Err(Self::explicit_only_error(name)),
            FieldWriteSlot::Writable { index, name, .. } => (index, name),
        };
        let Some((actual, slot)) = object.fields.get_mut(index) else {
            return Err(format!(
                "the checked field `{name}` is not initialized on this object"
            ));
        };
        if actual != name {
            return Err(format!(
                "the checked field `{name}` does not match the object layout"
            ));
        }
        *slot = value;
        Ok(Value::Bool(true))
    }
}
