//! Stable private owner per invocation. A lexical alias resolves to its
//! declaration ID; it cannot keep a Vec pointer, borrow or storage alive.
use super::*;
use crate::ir::{PackedBinding, PackedCall, PackedF32, PackedLoan, PackedOp, PackedReadWindow,
    PackedSpanBinding, PackedSpanCall, PACKED_CAP_ERROR, PACKED_ROW_ERROR};

#[derive(Clone, Copy)]
pub(super) struct Loan {
    identity: PackedLoan,
    range: PackedReadWindow,
}

pub(super) struct Owner {
    declaration: ExprId,
    loan: Option<Loan>,
    storage: Rc<std::cell::RefCell<Vec<u8>>>,
}

impl Owner {
    fn allocate(declaration: ExprId, cap: i64) -> Option<Self> {
        let size = PackedF32::bytes(cap)? as usize;
        let mut data = Vec::new();
        data.try_reserve_exact(size).ok()?;
        data.resize(size, 0);
        // Use the VM's usual heap accounting without publishing a byte
        // value in the Wang scope or allocating an object for each lane.
        let Value::Bytes(storage) = Value::bytes(data) else { unreachable!() };
        Some(Self { declaration, loan: None, storage })
    }
}

fn count_and_capacity(data: &[u8]) -> Option<(i64, i64)> {
    let size = i64::try_from(data.len()).ok()?;
    let capacity = (size - PackedF32::HEADER) / PackedF32::WIDTH;
    if PackedF32::bytes(capacity) != Some(size) {
        return None;
    }
    let count = i64::from(u32::from_le_bytes(data[..4].try_into().ok()?));
    (count <= capacity).then_some((count, capacity))
}

// Never publish a count before the data. The only possible refusal after
// validation is a failed reservation, which leaves the original Vec intact.
fn append(data: &mut Vec<u8>, count: i64, cap: i64, bits: u32,
          grow: fn(&mut Vec<u8>, i64) -> bool) -> bool {
    let Some(next) = PackedF32::next(count, cap) else { return false };
    let Some(total) = PackedF32::bytes(next) else { return false };
    let offset = (PackedF32::HEADER + count * PackedF32::WIDTH) as usize;
    if next != cap && !grow(data, total) {
        return false;
    }
    data[offset..offset + 4].copy_from_slice(&bits.to_le_bytes());
    data[..4].copy_from_slice(&((count + 1) as u32).to_le_bytes());
    true
}

impl<H: Host> Vm<H> {
    pub(super) fn packed_bind(
        &mut self, module: usize, scopes: &mut Vec<HashMap<String, Value>>,
        plan: PackedBinding<'_>, span: Span,
    ) -> Result<(), RuntimeError> {
        match plan {
            PackedBinding::Alias { owner } => {
                if !self.packed_list.as_ref().is_some_and(|o| o.declaration == owner) {
                    return Err(RuntimeError::new(module, span, "missing packed owner"));
                }
            }
            PackedBinding::Allocate { owner, capacity } => {
                let error = || RuntimeError::new(module, span, PACKED_CAP_ERROR);
                let Value::Int(cap) = self.eval(module, scopes, capacity)? else { return Err(error()) };
                self.packed_list = Some(Owner::allocate(owner, cap).ok_or_else(error)?);
            }
        }
        Ok(())
    }

    pub(super) fn packed_loan_state(&self) -> Option<Loan> {
        self.packed_list.as_ref().and_then(|owner| owner.loan)
    }

    pub(super) fn restore_packed_loan(&mut self, previous: Option<Loan>) {
        if let Some(owner) = self.packed_list.as_mut() {
            owner.loan = previous.filter(|loan| loan.identity.owner == owner.declaration);
        }
    }

    pub(super) fn bind_packed_span(
        &mut self, module: usize, scopes: &mut Vec<HashMap<String, Value>>,
        plan: PackedSpanBinding<'_>, span: Span,
    ) -> Result<(), RuntimeError> {
        let start = self.eval(module, scopes, plan.start)?;
        let count = self.eval(module, scopes, plan.count)?;
        let invalid = || RuntimeError::new(module, span, "missing checked packed span owner");
        let (Value::Int(start), Value::Int(count)) = (start, count) else {
            return Err(invalid());
        };
        let owner = self.packed_list.as_mut()
            .filter(|o| o.declaration == plan.loan.owner && o.loan.is_none()).ok_or_else(invalid)?;
        let len = {
            let data = owner.storage.try_borrow().map_err(|_| invalid())?;
            count_and_capacity(&data).ok_or_else(invalid)?.0
        };
        let range = PackedReadWindow::checked(len, start, count)
            .ok_or_else(|| RuntimeError::new(module, span, plan.loan.mode.bounds_error()))?;
        owner.loan = Some(Loan { identity: plan.loan, range });
        Ok(())
    }

    pub(super) fn eval_packed_span(
        &mut self, module: usize, scopes: &mut Vec<HashMap<String, Value>>,
        plan: PackedSpanCall<'_>, span: Span,
    ) -> Result<Value, RuntimeError> {
        let mut args = plan.args.iter();
        let index = args.next().map(|arg| self.eval(module, scopes, arg)).transpose()?;
        let value = args.next().map(|arg| self.eval(module, scopes, arg)).transpose()?;
        let invalid = || RuntimeError::new(module, span, "expired or invalid checked packed span");
        if args.next().is_some() || !plan.loan.mode.allows_span(plan.op) {
            return Err(invalid());
        }
        let owner = self.packed_list.as_ref().filter(|owner| owner.declaration == plan.loan.owner)
            .ok_or_else(invalid)?;
        let range = owner.loan.filter(|loan| loan.identity == plan.loan).ok_or_else(invalid)?.range;
        let index_error = || RuntimeError::new(module, span, plan.loan.mode.index_error());
        match (plan.op, index, value) {
            (PackedOp::Len, None, None) => Ok(Value::Int(range.len())),
            (PackedOp::Get, Some(Value::Int(index)), None) => {
                let absolute = range.index(index).ok_or_else(index_error)?;
                let data = owner.storage.try_borrow().map_err(|_| invalid())?;
                if absolute >= count_and_capacity(&data).ok_or_else(invalid)?.0 {
                    return Err(index_error());
                }
                let at = (PackedF32::HEADER + absolute * PackedF32::WIDTH) as usize;
                let bytes = data.get(at..at + 4).ok_or_else(invalid)?;
                let bits = u32::from_le_bytes(bytes.try_into().map_err(|_| invalid())?);
                Ok(Value::Float(crate::builtins::numeric_f32_value(bits)))
            }
            (PackedOp::Set, Some(Value::Int(index)), Some(Value::Float(value))) => {
                let absolute = range.index(index).ok_or_else(index_error)?;
                let mut data = owner.storage.try_borrow_mut().map_err(|_| invalid())?;
                if absolute >= count_and_capacity(&data).ok_or_else(invalid)?.0 {
                    return Err(index_error());
                }
                let at = (PackedF32::HEADER + absolute * PackedF32::WIDTH) as usize;
                let lane = data.get_mut(at..at + 4).ok_or_else(invalid)?;
                lane.copy_from_slice(&crate::builtins::numeric_f32_bits(value).to_le_bytes());
                Ok(Value::Void)
            }
            _ => Err(invalid()),
        }
    }

    pub(super) fn packed_method(
        &mut self, module: usize, scopes: &mut Vec<HashMap<String, Value>>,
        plan: PackedCall<'_>, span: Span,
    ) -> Result<Value, RuntimeError> {
        let invalid = || RuntimeError::new(module, span, "invalid packed list operation");
        // Complete nested argument calls before borrowing. They can read or
        // mutate this same list, or enter a different invocation of the owner.
        let mut values = [Value::Void, Value::Void];
        for (slot, arg) in values.iter_mut().zip(plan.args) {
            *slot = self.eval(module, scopes, arg)?;
        }
        let owner = self.packed_list.as_ref().filter(|o| o.declaration == plan.owner)
            .ok_or_else(invalid)?;
        if let Some(loan) = owner.loan.filter(|loan| loan.identity.conflicts_with_owner(plan.owner, plan.op)) {
            return Err(RuntimeError::new(module, span, format!("{} still live", loan.identity.mode.label())));
        }
        let mut data = owner.storage.try_borrow_mut().map_err(|_| invalid())?;
        let (count, capacity) = count_and_capacity(&data).ok_or_else(invalid)?;
        match (plan.op, values) {
            (PackedOp::Len, _) => Ok(Value::Int(count)),
            (PackedOp::Capacity, _) => Ok(Value::Int(capacity)),
            (PackedOp::TryPush, [Value::Float(v), _]) => {
                let bits = crate::builtins::numeric_f32_bits(v);
                Ok(Value::Bool(append(&mut data, count, capacity, bits, try_grow_bytes)))
            }
            (PackedOp::Get | PackedOp::Set, [Value::Int(index), value]) => {
                if !(0..count).contains(&index) {
                    return Err(RuntimeError::new(module, span, PACKED_ROW_ERROR));
                }
                let at = (PackedF32::HEADER + index * PackedF32::WIDTH) as usize;
                let lane = &mut data[at..at + 4];
                if plan.op == PackedOp::Get {
                    let bits = u32::from_le_bytes(lane.try_into().unwrap());
                    Ok(Value::Float(crate::builtins::numeric_f32_value(bits)))
                } else if let Value::Float(v) = value {
                    lane.copy_from_slice(&crate::builtins::numeric_f32_bits(v).to_le_bytes());
                    Ok(Value::Void)
                } else {
                    Err(invalid())
                }
            }
            _ => Err(invalid()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_float32_size_fence_has_no_candidate_above_the_limit() {
        let max = 536_870_910;
        assert_eq!(PackedF32::MAX, max);
        assert_eq!(PackedF32::bytes(max), Some(2_147_483_644));
        assert_eq!(PackedF32::bytes(max + 1), None);
        assert_eq!(PackedF32::bytes(-1), None);
        assert_eq!(PackedF32::next(0, 0), Some(1));
        assert_eq!(PackedF32::next(max - 1, max - 1), Some(max));
        assert_eq!(PackedF32::next(max - 1, max), Some(max));
        assert_eq!(PackedF32::next(max, max), None);
        assert_eq!(PackedF32::next(9, 8), None);
    }

    #[test]
    fn packed_float32_refusal_keeps_the_original_buffer_and_prefix() {
        let owner = Owner::allocate(41, 8).unwrap();
        let weak = Rc::downgrade(&owner.storage);
        let mut data = owner.storage.borrow_mut();
        assert_eq!(data.len(), 36);
        assert_eq!(count_and_capacity(&data), Some((0, 8)));
        for i in 0..8 {
            assert!(append(&mut data, i, 8, i as u32 + 1, |_, _| panic!("no growth")));
        }
        assert_eq!(count_and_capacity(&data), Some((8, 8)));
        let before = data.clone();
        let base = data.as_ptr();
        assert!(!append(&mut data, 8, 8, 0x8000_0000, |_, bytes| {
            assert_eq!(bytes, 68);
            false
        }));
        assert_eq!(base, data.as_ptr());
        assert_eq!(*data, before);
        assert!(append(&mut data, 8, 8, 0x8000_0000, try_grow_bytes));
        assert_eq!(count_and_capacity(&data), Some((9, 16)));
        assert_eq!(&data[4..36], &before[4..]);
        assert_eq!(&data[36..40], &[0, 0, 0, 128]);
        assert_eq!(&data[40..], &[0; 28]);
        drop(data);
        assert!(Rc::ptr_eq(&owner.storage, &weak.upgrade().unwrap()));
        assert_eq!(Rc::strong_count(&owner.storage), 1);
        drop(owner);
        assert!(weak.upgrade().is_none());
    }
}
