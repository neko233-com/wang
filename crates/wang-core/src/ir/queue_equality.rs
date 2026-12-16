//! Checked ordinary FIFO equality, independent of allocation and ring head.
use crate::{ast::BinOp, types::FloatTy, value::{values_equal, Value}, Type};

pub const NATIVE_QUEUE_EQUALITY_ERROR: &str =
    "E_NATIVE_QUEUE_EQUALITY: native queue equality requires identical Bool, integer, float64, string, bytes or memview elements";

#[derive(Clone, Copy, Debug)]
pub struct QueueEqualityPlan<'t> {
    element: &'t Type,
    negate: bool,
}

impl<'t> QueueEqualityPlan<'t> {
    pub fn lower(op: BinOp, lhs: &'t Type, rhs: &Type) -> Result<Option<Self>, &'static str> {
        let negate = match op {
            BinOp::Eq => false,
            BinOp::Ne => true,
            _ => return Ok(None),
        };
        let Type::Queue(element) = lhs else {
            return if matches!(rhs, Type::Queue(_)) {
                Err(NATIVE_QUEUE_EQUALITY_ERROR)
            } else {
                Ok(None)
            };
        };
        let element = element.as_ref();
        if lhs != rhs || !matches!(
            element, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(FloatTy::F64) | Type::Str | Type::Bytes | Type::MemView
        ) {
            return Err(NATIVE_QUEUE_EQUALITY_ERROR);
        }
        Ok(Some(Self { element, negate }))
    }

    pub const fn element(self) -> &'t Type { self.element }

    pub const fn result(self, same_fifo: bool) -> bool { same_fifo != self.negate }

    pub(crate) fn evaluate(self, lhs: &Value, rhs: &Value) -> bool {
        // Existing VecDeque structural order and exact VM scalar equality.
        self.result(values_equal(lhs, rhs))
    }
}
