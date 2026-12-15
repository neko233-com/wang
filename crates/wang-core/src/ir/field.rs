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
        let layout = self.layout?;
        let slot = self.slot()?;
        let field = layout.fields.get(slot.index)?;
        (field.name == self.name).then_some(())?;
        field.checked_slot(slot.ty)
    }
}

/// Checked projection of one complete inline element from an immutable record.
pub struct FixedFieldIndex<'a> {
    pub receiver: &'a Expr,
    pub slot: ValueSlot,
}

impl<'a> FixedFieldIndex<'a> {
    pub fn lower(project: &CheckedProject, expr: &'a Expr) -> Result<Option<Self>, String> {
        let resolution = project.resolutions.get(expr.id as usize);
        let Some(Res::FixedFieldIndex { lane }) = resolution else {
            if matches!(&expr.kind, ExprKind::Index { base, .. }
                if matches!(project.types.get(base.id as usize), Some(Type::FixedFieldArray(_))))
            {
                return Err("missing checked inline field index".into());
            }
            return Ok(None);
        };
        let ExprKind::Index { base, index } = &expr.kind else {
            return Err("expected checked inline field indexing".into());
        };
        if !matches!(index.kind, ExprKind::Int(n) if n == i64::from(*lane))
            || project.types.get(index.id as usize) != Some(&Type::Int(crate::types::IntTy::I32))
        {
            return Err("inline lane does not match its checked literal".into());
        }
        let (member, _, array_slot) = fixed_field(project, base, expr)?;
        let slot = array_slot.fixed_element(usize::from(*lane))
            .ok_or("checked inline index is outside the field layout")?;
        Ok(Some(Self {
            receiver: member.receiver,
            slot,
        }))
    }
}

// Constant and runtime lanes use the same declaration/layout proof. The
// whole fixed array field is never materialized as an expression value.
fn fixed_field<'a, 'p>(
    project: &'p CheckedProject, base: &'a Expr, projection: &Expr,
) -> Result<(CheckedMember<'a, 'p>, &'p crate::types::FixedFieldArray, ValueSlot), String> {
    let FieldPlan::Instance(member) = FieldPlan::lower(project, base)? else {
        return Err("inline array must belong to a checked value record".into());
    };
    let Some(Type::FixedFieldArray(declared)) = member.slot().map(|f| f.ty) else {
        return Err("missing fixed field declaration".into());
    };
    if !matches!(project.types.get(base.id as usize), Some(Type::FixedFieldArray(shape))
        if shape == declared)
    {
        return Err("inline field does not match its declaration".into());
    }
    // Coercion may widen a scalar use, never change a nominal record element.
    if let crate::types::FixedArrayElement::Record(key) = &declared.element {
        if !matches!(project.types.get(projection.id as usize), Some(Type::Struct(k)) if k == key) {
            return Err("inline record does not match its element type".into());
        }
    }
    let slot = member.record_slot().ok_or("missing checked inline field layout")?;
    Ok((member, declared, slot))
}

/// A finite set of verified, by-value projections inside one record carrier.
/// Exactly the proven field extent is exposed to either backend.
pub struct DynamicFixedFieldIndex<'a> {
    pub receiver: &'a Expr,
    pub index: &'a Expr,
    slots: [ValueSlot; 4],
    len: usize,
}

impl<'a> DynamicFixedFieldIndex<'a> {
    pub fn lower(project: &CheckedProject, expr: &'a Expr) -> Result<Option<Self>, String> {
        let Some(Res::DynamicFixedFieldIndex { field, receiver, index: operand, owner, slot })
            = project.resolutions.get(expr.id as usize)
        else { return Ok(None) };
        let ExprKind::Index { base, index } = &expr.kind else {
            return Err("expected checked runtime inline field indexing".into());
        };
        if base.id != *field || index.id != *operand
            || project.types.get(index.id as usize) != Some(&Type::Int(crate::types::IntTy::I32))
        {
            return Err("runtime inline index does not match its checked operands".into());
        }
        let (member, declared, array_slot) = fixed_field(project, base, expr)?;
        if member.receiver.id != *receiver || &member.definition.key != owner
            || member.slot().map(|field| field.index) != Some(*slot)
        {
            return Err("runtime inline index does not match its checked owner field".into());
        }
        let len = declared.count();
        if !(1..=4).contains(&len) {
            return Err("invalid checked runtime inline field extent".into());
        }
        let first = array_slot.fixed_element(0).ok_or("missing checked inline element zero")?;
        let mut slots = [first; 4];
        for (i, dst) in slots[..len].iter_mut().enumerate().skip(1) {
            *dst = array_slot.fixed_element(i).ok_or("missing checked inline element layout")?;
        }
        Ok(Some(Self { receiver: member.receiver, index, slots, len }))
    }

    pub fn legal_slots(&self) -> &[ValueSlot] {
        &self.slots[..self.len]
    }

    pub fn checked_slot(&self, index: i64) -> Option<ValueSlot> {
        self.legal_slots().get(usize::try_from(index).ok()?).copied()
    }
}
