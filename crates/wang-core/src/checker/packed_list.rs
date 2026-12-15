//! Lexical ownership admission for a packed float32 list. Like packed record
//! arrays these places cannot be read as general expression values.
use super::*;
use crate::ir::{PackedOp, PackedOwner, PackedPlace, PackedUse, PACKED_NEW};

fn list_args(ty: &TypeRef) -> Option<&[TypeRef]> {
    match &ty.kind {
        TypeRefKind::Named { module: None, name, args }
            if name == "PackedList" && !args.is_empty() => Some(args),
        _ => None,
    }
}

impl Checker {
    pub(super) fn list_place(&self, e: &Expr) -> Option<ExprId> {
        self.packed_binding(e).filter(|id| self.packed_lists.bindings.contains_key(id))
    }

    pub(super) fn check_list_place(
        &mut self, name: &str, mutable: bool, ty: Option<&TypeRef>, init: &Expr, span: Span,
    ) -> bool {
        let alias = self.list_place(init);
        let explicit = ty.and_then(list_args);
        if alias.is_none() && explicit.is_none() {
            return false;
        }
        let m = self.current_module;
        // Never steal a user-defined class's spelling.
        if explicit.is_some() && self.structs.contains_key(&format!("m{m}::PackedList")) {
            return false;
        }
        let Some(function) = self.packed_function.clone()
            .filter(|_| self.scopes.len() == 2 && !mutable && self.async_depth == 0)
        else {
            self.error_code(m, span, "E_PACKED_LIST_CONTEXT",
                "use an immutable outer let in an ordinary synchronous free function");
            return true;
        };
        if self.is_local(name) || self.lookup_global(m, name).is_some() {
            self.error_code(m, span, "E_PACKED_LIST_BINDING", "a packed list requires a fresh local name");
            return true;
        }
        if ty.is_some() && !matches!(explicit, Some([element])
            if matches!(&element.kind, TypeRefKind::Named { module: None, name, args }
                if name == "float32" && args.is_empty()))
        {
            self.error_code(m, span, "E_PACKED_LIST_TYPE", "expected exactly PackedList<float32>");
            return true;
        }

        let owner = if let Some(binding) = alias {
            self.packed_lists.bindings[&binding]
        } else {
            let mut occupied = [false; PackedPlace::LIMIT];
            for owner in self.packed_lists.owners.values().filter(|o| o.function == function) {
                occupied[owner.place.slot()] = true;
            }
            let Some(place) = occupied.iter().position(|&used| !used)
                .and_then(|slot| PackedPlace::new(init.id, slot)) else {
                self.error_code(m, span, "E_PACKED_LIST_CONTEXT", "at most two packed list owners per function");
                return true;
            };
            let capacity = match &init.kind {
                ExprKind::Call { callee, args } if args.len() == 1
                    && matches!(&callee.kind, ExprKind::Field { base, name }
                        if name == "NewPackedFloat32" && matches!(&base.kind,
                            ExprKind::Ident(namespace) if namespace == "List"))
                    && !self.is_local("List") && self.lookup_global(m, "List").is_none()
                    && !self.modules[m].aliases.contains_key("List") => &args[0],
                _ => {
                    self.error_code(m, init.span, "E_PACKED_LIST_INIT",
                        "use List.NewPackedFloat32(capacity) or a direct packed list alias");
                    return true;
                }
            };
            if !self.check_builtin_module("List", init.span)
                || !self.check_builtin_module("Bytes", init.span)
            {
                return true;
            }
            self.check_expr(capacity, Some(&Type::Int(IntTy::I32)));
            self.set_res(init.id, Res::Builtin { name: PACKED_NEW.into() });
            self.packed_lists.owners.insert(init.id, PackedOwner {
                place,
                source: Arc::clone(&self.modules[m].source),
                body: self.functions[&function].statements.clone(),
                function,
                module: m,
                span,
            });
            init.id
        };
        self.set_type(init.id, Type::PackedFloat32List);
        self.packed_lists.bindings.insert(init.id, owner);
        self.scopes.last_mut().expect("outer let").insert(name.into(), VarInfo {
            ty: Type::PackedFloat32List, mutable: false, packed: Some(init.id), class_constructor: None,
        });
        true
    }

    pub(super) fn check_list_operation(
        &mut self, call: &Expr, callee: &Expr, args: &[Expr],
    ) -> Option<Type> {
        let ExprKind::Field { base, name } = &callee.kind else { return None };
        let binding = self.list_place(base)?;
        let m = self.current_module;
        let Some(op) = PackedOp::resolve(name).filter(|_| self.async_depth == 0) else {
            self.error_code(m, callee.span, "E_PACKED_LIST_USE",
                "packed lists only support Len, Capacity, Get, Set and TryPush");
            return Some(Type::Error);
        };
        if self.forbid_packed_owner_operation(binding, op, call.span) {
            return Some(Type::Error);
        }
        let (params, output) = op.signature();
        if args.len() != params.len() {
            self.error_code(m, call.span, "E_PACKED_LIST_ARGUMENTS",
                format!("packed list {name} expects {} argument(s)", params.len()));
            return Some(Type::Error);
        }
        for (arg, ty) in args.iter().zip(params) {
            self.check_expr(arg, Some(ty));
        }
        self.set_type(base.id, Type::PackedFloat32List);
        self.set_res(call.id, Res::Method { name: name.clone() });
        self.packed_lists.methods.insert(call.id, PackedUse {
            binding, receiver: base.id, op, operands: args.iter().map(|a| a.id).collect(),
        });
        Some(output)
    }
}
