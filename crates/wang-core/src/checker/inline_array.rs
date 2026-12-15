//! Front-end boundary for fixed arrays embedded only in value records.
use super::*;
use crate::types::{FixedArrayElement, FixedFieldArray};

impl Checker {
    pub(super) fn fixed_array_field(&mut self, tr: &TypeRef, module: usize) -> Type {
        let TypeRefKind::FixedArray {
            element,
            length,
            length_span,
        } = &tr.kind
        else {
            return self.resolve_type(tr, module);
        };
        let kind = match &element.kind {
            TypeRefKind::Named {
                module: None,
                name,
                args,
            } if args.is_empty() && name == "int32" => FixedArrayElement::Int32,
            TypeRefKind::Named {
                module: None,
                name,
                args,
            } if args.is_empty() && name == "uint32" => FixedArrayElement::UInt32,
            TypeRefKind::Named {
                module: None,
                name,
                args,
            } if args.is_empty() && name == "float32" => FixedArrayElement::Float32,
            _ => {
                self.error_code(
                    module,
                    element.span,
                    "E_FIXED_ARRAY_ELEMENT",
                    "inline array fields require int32, uint32 or float32 elements",
                );
                return Type::Error;
            }
        };
        match FixedFieldArray::new(kind, *length) {
            Some(shape) => Type::FixedFieldArray(shape),
            None => {
                self.error_code(
                    module,
                    *length_span,
                    "E_FIXED_ARRAY_LENGTH",
                    "inline array length must be between 1 and 4",
                );
                Type::Error
            }
        }
    }

    /// Keep the sign of an integer literal until the slot range check. Supplying
    /// the unsigned context first would turn -1 into wrapping negation. Already
    /// typed expressions retain their own width until the record is packed.
    pub(super) fn initialize_unsigned_field(&mut self, value: &Expr, width: UIntTy) {
        let dest = Type::UInt(width);
        // An unadorned magnitude above i64::MAX needs its checked u64
        // constant operation. No other expression receives that hint.
        let wide = width == UIntTy::U64 && matches!(value.kind, ExprKind::WideInt(_));
        let actual = self.check_expr(value, wide.then_some(&dest));
        if let ExprKind::Int(n) = value.kind {
            if n >= 0 && n as u64 <= width.max() {
                self.set_type(value.id, dest);
                return;
            }
        }
        if !actual.is_error() && !crate::layout::unsigned_operand(width, &actual) {
            self.error_code(
                self.current_module,
                value.span,
                "E_VALUE_UNSIGNED_INIT",
                format!(
                    "a {} record field needs a literal in 0..={} or a non-wider unsigned expression",
                    width.name(), width.max()
                ),
            );
            self.set_type(value.id, Type::Error);
        }
    }

    pub(super) fn initialize_fixed_field(&mut self, value: &Expr, shape: FixedFieldArray) {
        let expected = shape.count();
        let ExprKind::Array(items) = &value.kind else {
            self.error_code(
                self.current_module,
                value.span,
                "E_FIXED_ARRAY_INIT",
                format!("inline array field requires a literal with {expected} elements"),
            );
            return;
        };
        if items.len() != expected {
            self.error_code(
                self.current_module,
                value.span,
                "E_FIXED_ARRAY_INIT",
                format!(
                    "inline array literal requires {expected} elements, found {}",
                    items.len()
                ),
            );
        }
        let ty = shape.element.ty();
        for item in items {
            if shape.element == FixedArrayElement::UInt32 {
                self.initialize_unsigned_field(item, UIntTy::U32);
            } else {
                self.check_expr(item, Some(&ty));
            }
        }
        self.set_type(value.id, Type::FixedFieldArray(shape));
    }

    pub(super) fn check_fixed_field_index(
        &mut self,
        e: &Expr,
        index: &Expr,
        shape: FixedFieldArray,
    ) -> Type {
        if let ExprKind::Int(lane) = index.kind {
            if (0..shape.count() as i64).contains(&lane) {
                self.set_type(index.id, Type::Int(IntTy::I32));
                self.set_res(e.id, Res::FixedFieldIndex { lane: lane as u8 });
                return shape.element.ty();
            }
        }
        self.error_code(
            self.current_module,
            index.span,
            "E_FIXED_ARRAY_INDEX",
            format!(
                "inline array index must be an integer literal from 0 through {}",
                shape.count() - 1
            ),
        );
        Type::Error
    }
}
