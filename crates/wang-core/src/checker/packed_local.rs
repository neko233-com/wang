//! The fixed-array local is a checked place, not a first-class value.
use super::*;
use crate::ir::{PackedDecl, MAX_PACKED_ROWS};

impl Checker {
    pub(super) fn check_packed_local(
        &mut self,
        name: &str,
        mutable: bool,
        annotation: &TypeRef,
        init: &Expr,
        span: Span,
    ) {
        let TypeRefKind::FixedArray {
            element,
            length,
            length_span,
        } = &annotation.kind
        else {
            return;
        };
        let module = self.current_module;
        let element_type = self.resolve_type(element, module);
        if !self.is_record(&element_type) {
            if !element_type.is_error() {
                self.error_code(
                    module,
                    element.span,
                    "E_FIXED_ARRAY_CONTEXT",
                    "standalone fixed arrays require a value record element",
                );
            }
            return;
        }
        let Some(function) = self
            .packed_function
            .clone()
            .filter(|_| self.scopes.len() == 2 && !self.packed_declared && !mutable)
        else {
            self.error_code(
                module,
                span,
                "E_PACKED_LOCAL_CONTEXT",
                "use at most one immutable packed local in an ordinary function's outer body",
            );
            return;
        };
        if !(1..=MAX_PACKED_ROWS).contains(length) {
            self.error_code(
                module,
                *length_span,
                "E_PACKED_LOCAL_LENGTH",
                format!("packed local length must be from 1 through {MAX_PACKED_ROWS}"),
            );
            return;
        }
        let ExprKind::Array(items) = &init.kind else {
            self.error_code(
                module,
                init.span,
                "E_PACKED_LOCAL_INIT",
                "packed local requires an array literal of record constructors",
            );
            return;
        };
        if items.len() != *length as usize
            || items
                .iter()
                .any(|item| !matches!(item.kind, ExprKind::StructLit { .. }))
        {
            self.error_code(
                module,
                init.span,
                "E_PACKED_LOCAL_INIT",
                format!("packed local requires exactly {length} record constructors"),
            );
            return;
        }
        for item in items {
            self.check_expr(item, Some(&element_type));
        }
        if self
            .scopes
            .last()
            .is_some_and(|scope| scope.contains_key(name))
        {
            self.error(
                module,
                span,
                format!("variable `{name}` is already declared in this scope"),
            );
            return;
        }
        let Type::Struct(record) = element_type else {
            unreachable!("checked value record")
        };
        // A packed binding and its initializer have no first-class Type.
        // Looking them up through any ordinary value path is a diagnostic.
        self.scopes.last_mut().expect("outer block").insert(
            name.to_owned(),
            VarInfo {
                ty: Type::Void,
                mutable: false,
                packed: Some(init.id),
            },
        );
        self.packed_declared = true;
        self.packed_records.declarations.insert(
            init.id,
            PackedDecl {
                module,
                span,
                function,
                record,
                rows: *length as u8,
                layout: None,
            },
        );
    }

    pub(super) fn packed_binding(&self, expression: &Expr) -> Option<ExprId> {
        let ExprKind::Ident(name) = &expression.kind else {
            return None;
        };
        self.lookup_local(name)?.packed
    }

    pub(super) fn check_packed_index(
        &mut self,
        expression: &Expr,
        base: &Expr,
        index: &Expr,
    ) -> Option<Type> {
        let declaration = self.packed_binding(base)?;
        let row = Type::Struct(
            self.packed_records
                .declarations
                .get(&declaration)?
                .record
                .clone(),
        );
        let ty = self.check_expr(index, None);
        if !matches!(ty, Type::Int(_) | Type::LitInt(_)) {
            if !ty.is_error() {
                self.error_code(
                    self.current_module,
                    index.span,
                    "E_PACKED_LOCAL_INDEX",
                    "packed record array index must be a signed integer",
                );
            }
            return Some(Type::Error);
        }
        self.packed_records.reads.insert(expression.id, declaration);
        Some(row)
    }

    pub(super) fn reject_packed_use(&mut self, expression: &Expr) -> Type {
        self.error_code(
            self.current_module,
            expression.span,
            "E_PACKED_LOCAL_USE",
            "packed local arrays allow only direct indexing for value reads",
        );
        Type::Error
    }
}
