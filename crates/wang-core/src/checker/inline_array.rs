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
            } if args.is_empty() && name == "float32" => FixedArrayElement::Float32,
            _ => {
                self.error_code(
                    module,
                    element.span,
                    "E_FIXED_ARRAY_ELEMENT",
                    "inline array fields require int32 or float32 elements",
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
            self.check_expr(item, Some(&ty));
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
