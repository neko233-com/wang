//! Checked reads using field syntax. Static members have no receiver operand;
//! instance members are tied to the definition in the current checked project.
use crate::ast::{Expr, ExprKind};
use crate::checker::{CheckedProject, Res, StructDef};
use crate::layout::{ValueLayout, ValueSlot};
use crate::Type;

pub enum FieldPlan<'expr, 'project> {
    EnumConstant { module: usize, value: i64 },
    Global { module: usize, name: &'project str },
    Instance(CheckedMember<'expr, 'project>),
}

#[derive(Clone, Copy)]
pub struct CheckedMember<'expr, 'project> {
    pub receiver: &'expr Expr,
    pub name: &'expr str,
    pub definition: &'project StructDef,
    layout: Option<&'project ValueLayout>,
}

#[derive(Clone, Copy)]
pub struct FieldSlot<'project> {
    pub index: usize,
    pub ty: &'project Type,
}

impl<'expr, 'project> FieldPlan<'expr, 'project> {
    pub fn lower(project: &'project CheckedProject, expr: &'expr Expr) -> Result<Self, String> {
        let ExprKind::Field { base, name } = &expr.kind else {
            return Err("expected a checked field read".into());
        };
        match project.resolutions.get(expr.id as usize) {
            Some(Res::EnumVariant { module, value }) => {
                return Ok(Self::EnumConstant {
                    module: *module,
                    value: *value,
                });
            }
            Some(Res::Global { module, name }) => {
                return Ok(Self::Global {
                    module: *module,
                    name,
                });
            }
            _ => {}
        }
        let ty = project
            .types
            .get(base.id as usize)
            .ok_or("missing checked field receiver type")?;
        let Type::Struct(key) = ty else {
            return Err(format!("field access on non-struct `{ty}`"));
        };
        let definition = project
            .structs
            .get(key)
            .ok_or_else(|| format!("cannot find struct `{key}`"))?;
        let layout = if definition.is_value {
            Some(
                project
                    .value_layout(key)
                    .ok_or("missing checked record layout")?,
            )
        } else {
            None
        };
        Ok(Self::Instance(CheckedMember {
            receiver: base,
            name,
            definition,
            layout,
        }))
    }
}

impl<'project> CheckedMember<'_, 'project> {
    /// Resolve the declaration slot and type together. The VM's name-based
    /// class objects do not need this search; native classes and value access do.
    pub fn slot(self) -> Option<FieldSlot<'project>> {
        self.definition
            .fields
            .iter()
            .enumerate()
            .find(|(_, (name, _, _))| name == self.name)
            .map(|(index, (_, ty, _))| FieldSlot { index, ty })
    }

    pub fn record_slot(self) -> Option<ValueSlot> {
        self.layout?
            .fields
            .iter()
            .find(|field| field.name == self.name)
            .map(|field| field.register)
    }
}

/// Checked scalar projection from an inline array in an immutable record.
pub struct FixedFieldIndex<'a> {
    pub receiver: &'a Expr,
    pub slot: ValueSlot,
}

impl<'a> FixedFieldIndex<'a> {
    pub fn lower(project: &CheckedProject, expr: &'a Expr) -> Result<Option<Self>, String> {
        let Some(Res::FixedFieldIndex { lane }) = project.resolutions.get(expr.id as usize) else {
            return Ok(None);
        };
        let ExprKind::Index { base, .. } = &expr.kind else {
            return Err("expected checked inline field indexing".into());
        };
        let FieldPlan::Instance(member) = FieldPlan::lower(project, base)? else {
            return Err("inline array must belong to a checked value record".into());
        };
        let slot = member
            .record_slot()
            .and_then(|slot| slot.fixed_element(usize::from(*lane)))
            .ok_or("checked inline index is outside the field layout")?;
        Ok(Some(Self {
            receiver: member.receiver,
            slot,
        }))
    }
}
