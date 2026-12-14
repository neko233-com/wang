//! Constructor operands are matched to the checked definition, not to the
//! order in which fields were spelled in a particular literal.
use crate::ast::{Expr, ExprKind};
use crate::checker::{CheckedProject, Res, StructDef};
use crate::Type;

pub struct ConstructorPlan<'a> {
    pub definition: &'a StructDef,
    source_fields: &'a [(String, Expr)],
}

#[derive(Clone, Copy)]
pub struct FieldInitializer<'a> {
    pub index: usize,
    pub name: &'a str,
    pub ty: &'a Type,
    pub expression: &'a Expr,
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
            return Err(format!("constructor `{key}` requires all fields exactly once"));
        }
        Ok(Self {
            definition,
            source_fields: fields,
        })
    }

    pub fn initializers(&self) -> impl Iterator<Item = Result<FieldInitializer<'a>, String>> {
        self.definition.fields.iter().enumerate().map(|(index, (name, ty, _))| {
            // Common declaration-order literals need no search or heap map.
            let expression = self.source_fields
                .get(index)
                .filter(|(field, _)| field == name)
                .or_else(|| self.source_fields.iter().find(|(field, _)| field == name))
                .map(|(_, value)| value)
                .ok_or_else(|| format!("missing field `{name}`"))?;
            Ok(FieldInitializer { index, name, ty, expression })
        })
    }
}
