//! Never put a strong pointer in a raw record. A read of a scalar member is
//! non-owning; a record copy or constructor obtains the new strong count here.
use super::*;
use crate::ir::{OwnedInput, OwnedProjection, Store};
use crate::value::OwnedRecord;

fn bound<'a>(
    scopes: &'a [HashMap<String, Value>],
    operand: &Expr,
    expected: ExprId,
) -> Option<&'a OwnedRecord> {
    let ExprKind::Ident(name) = &operand.kind else { return None };
    let Value::OwnedRecord(record) = scopes.iter().rev().find_map(|s| s.get(name))? else {
        return None;
    };
    (record.binding == expected).then_some(record)
}

pub(super) fn project(
    scopes: &[HashMap<String, Value>],
    base: &Expr,
    proof: OwnedProjection,
) -> Option<Value> {
    match proof {
        OwnedProjection::Tag(id) => Some(Value::UInt(u64::from(bound(scopes, base, id)?.tag))),
        OwnedProjection::BorrowArc(id) => Some(Value::Arc(bound(scopes, base, id)?.owner.clone())),
    }
}

impl<H: Host> Vm<H> {
    pub(super) fn local_value(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        rhs: &Expr,
        store: Option<&Store>,
    ) -> Result<Value, RuntimeError> {
        let Some(project) = self.project.as_ref().filter(|p| p.owned_records.has_transfer(rhs.id))
        else { return self.eval(module, scopes, rhs) };
        let project = Arc::clone(project);
        let invalid = || RuntimeError::new(module, rhs.span, "invalid owning record transfer");
        let plan = crate::ir::owned_transfer(&project, rhs, store)
            .map_err(|e| RuntimeError::new(module, rhs.span, e))?
            .ok_or_else(invalid)?;
        if let Some(s) = store {
            bound(scopes, &s.target, plan.destination).ok_or_else(invalid)?;
        }
        let (tag, owner) = match plan.input {
            OwnedInput::Copy { source } => {
                let other = bound(scopes, rhs, source).ok_or_else(invalid)?;
                (other.tag, other.owner.clone())
            }
            OwnedInput::New { tag, owner, .. } => {
                // Evaluate the tag first. No member is live on a failing edge.
                let Value::UInt(number) = self.eval(module, scopes, tag)? else {
                    return Err(invalid());
                };
                let number = u32::try_from(number).map_err(|_| invalid())?;
                // A lexical read clones the Arc; a producer yields an owned Arc.
                let Value::Arc(strong) = self.eval(module, scopes, owner)? else {
                    return Err(invalid());
                };
                (number, strong)
            }
        };
        Ok(Value::OwnedRecord(OwnedRecord { binding: plan.destination, tag, owner }))
    }
}
