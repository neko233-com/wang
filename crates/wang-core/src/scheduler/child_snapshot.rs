//! Linear staging for the one checked I32 child. No owned VM value,
//! Task/Channel handle or borrow of PC0's scope can enter this buffer.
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
    // PC0 is straight-line, single-scope, with unique immutable names.
    pub(crate) fn capture(
        owner: i64,
        child: &ChildStart,
        locals: &HashMap<String, Value>,
    ) -> Option<Self> {
        let mut values = std::array::from_fn(|_| None);
        for (index, live) in child.live().iter().enumerate() {
            *values.get_mut(index)? = Some(match (&live.ty, locals.get(&live.binding)?) {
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

    // A numeric 0/1 isn't a VM bool; never coerce either tag.
    pub(crate) fn valid(child: &ChildStart, slots: &[Option<SendValue>; RESUME_SPILLS]) -> bool {
        child.live().len() <= MAX_CHILD_SPILLS
            && slots[child.live().len()..].iter().all(Option::is_none)
            && child
                .live()
                .iter()
                .zip(slots)
                .all(|(live, slot)| match (&live.ty, slot) {
                    (Type::Int(IntTy::I32), Some(SendValue::Int(n))) => i32::try_from(*n).is_ok(),
                    (Type::Bool, Some(SendValue::Bool(_))) => true,
                    _ => false,
                })
    }
}
