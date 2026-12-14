//! Checked reads using field syntax. Static members have no receiver operand;
//! instance members are tied to the definition in the current checked project.
use crate::ast::{Expr, ExprKind};
use crate::checker::{CheckedProject, Res, StructDef};
use crate::types::{FloatTy, IntTy, Type};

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
}

#[derive(Clone, Copy)]
pub struct FieldSlot<'project> {
    pub index: usize,
    pub ty: &'project Type,
}

#[derive(Clone, Copy)]
pub enum ValueFieldKind {
    Int32,
    Float32,
}

impl<'expr, 'project> FieldPlan<'expr, 'project> {
    pub fn lower(project: &'project CheckedProject, expr: &'expr Expr) -> Result<Self, String> {
        let ExprKind::Field { base, name } = &expr.kind else {
            return Err("expected a checked field read".into());
        };
        match project.resolutions.get(expr.id as usize) {
            Some(Res::EnumVariant { module, value }) => {
                return Ok(Self::EnumConstant { module: *module, value: *value });
            }
            Some(Res::Global { module, name }) => {
                return Ok(Self::Global { module: *module, name });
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
        Ok(Self::Instance(CheckedMember {
            receiver: base,
            name,
            definition,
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

    pub(crate) fn record_slot(self) -> Option<(usize, ValueFieldKind)> {
        if !self.definition.is_value {
            return None;
        }
        let slot = self.slot()?;
        Some((slot.index, slot.value_kind()?))
    }
}

impl FieldSlot<'_> {
    pub fn value_kind(self) -> Option<ValueFieldKind> {
        match self.ty {
            Type::Int(IntTy::I32) => Some(ValueFieldKind::Int32),
            Type::Float(FloatTy::F32) => Some(ValueFieldKind::Float32),
            _ => None,
        }
    }
}
