//! Linear staging for one checked I32 child at a time. No owned VM value,
//! Task/Channel handle or borrow of a lexical scope can enter this buffer.
use super::{ResumeJob, SendValue};
use crate::{
    builtins::TaskCancellation,
    ir::{ChildStart, MAX_CHILD_SPILLS, RESUME_SPILLS},
    types::{IntTy, Type},
    Value,
};
use std::{collections::HashMap, sync::Arc};

enum Scalar {
    I32(i32),
    Bool(bool),
}

pub(crate) struct ChildSnapshot {
    owner: i64,
    values: [Option<Scalar>; MAX_CHILD_SPILLS],
}

impl ChildSnapshot {
    // ChildStart::matches has proven the defining bind IDs and their order.
    // Capture by physical slot: PC2 can retain a sparse subset of PC1.
    pub(crate) fn capture(
        owner: i64,
        child: &ChildStart,
        locals: &HashMap<String, Value>,
    ) -> Option<Self> {
        let mut values = std::array::from_fn(|_| None);
        for (index, slot) in values.iter_mut().enumerate() {
            let Some(live) = child.live_at(index) else {
                continue;
            };
            *slot = Some(match (&live.ty, locals.get(&live.binding)?) {
                (Type::Int(IntTy::I32), Value::Int(n)) => Scalar::I32(i32::try_from(*n).ok()?),
                (Type::Bool, Value::Bool(b)) => Scalar::Bool(*b),
                _ => return None,
            });
        }
        Some(Self { owner, values })
    }

    // Called only while checking the real child link, before publication.
    // All fallible checks precede the move; a second write is never allowed.
    pub(crate) fn install(
        self,
        frame: &mut ResumeJob,
        owner: i64,
        scheduler: u64,
        cancel: &Arc<TaskCancellation>,
    ) -> bool {
        if self.owner != owner
            || frame.id != owner
            || frame.ticket.0.identity() != scheduler
            || !Arc::ptr_eq(&frame.cancel, cancel)
            || frame.spills.iter().any(Option::is_some)
            || cancel.is_cancelled()
        {
            return false;
        }
        for (slot, value) in frame.spills.iter_mut().zip(self.values) {
            *slot = value.map(|v| match v {
                Scalar::I32(n) => SendValue::Int(i64::from(n)),
                Scalar::Bool(b) => SendValue::Bool(b),
            });
        }
        true
    }

    // Build B off-frame. A killed slot and a new definition can have
    // identical physical positions without either being a writeback.
    pub(super) fn stage(
        self,
        frame: &ResumeJob,
        child: &ChildStart,
        carry: i64,
    ) -> Option<[Option<SendValue>; RESUME_SPILLS]> {
        if self.owner != frame.id {
            return None;
        }
        let mut staged = std::array::from_fn(|_| None);
        for (index, value) in self.values.into_iter().enumerate() {
            staged[index] = value.map(|scalar| match scalar {
                Scalar::I32(n) => SendValue::Int(i64::from(n)),
                Scalar::Bool(b) => SendValue::Bool(b),
            });
            if carry & (1 << index) != 0 {
                match (&staged[index], &frame.spills[index]) {
                    (Some(SendValue::Bool(a)), Some(SendValue::Bool(b))) if a == b => {}
                    (Some(SendValue::Int(a)), Some(SendValue::Int(b))) if a == b => {}
                    _ => return None,
                }
            }
        }
        Self::valid(child, &staged).then_some(staged)
    }

    // A numeric 0/1 isn't a VM bool; never coerce either tag.
    pub(crate) fn valid(child: &ChildStart, slots: &[Option<SendValue>; RESUME_SPILLS]) -> bool {
        let present = slots.iter().enumerate().fold(0i64, |mask, (i, slot)| {
            mask | (i64::from(slot.is_some()) << i)
        });
        present == child.live_mask()
            && child.live().len() == present.count_ones() as usize
            && slots[MAX_CHILD_SPILLS..].iter().all(Option::is_none)
            && slots[..MAX_CHILD_SPILLS]
                .iter()
                .enumerate()
                .all(
                    |(i, slot)| match (child.live_at(i).map(|live| &live.ty), slot) {
                        (Some(Type::Int(IntTy::I32)), Some(SendValue::Int(n))) => {
                            i32::try_from(*n).is_ok()
                        }
                        (Some(Type::Bool), Some(SendValue::Bool(_))) | (None, None) => true,
                        _ => false,
                    },
                )
    }
}
