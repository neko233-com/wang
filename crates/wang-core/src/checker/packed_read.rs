//! A read span is a checked lexical place, never a value or writable loan.
use super::*;
use crate::ir::{PackedOp, PackedReadOp, PackedReadSite, PackedView, PACKED_READ_NEW};

impl Checker {
    pub(super) fn check_packed_read_place(
        &mut self, name: &str, mutable: bool, ty: Option<&TypeRef>, init: &Expr, span: Span,
    ) -> bool {
        let Some(TypeRef { kind: TypeRefKind::Named { module: None, name: family, args }, .. }) = ty
            else { return false };
        let m = self.current_module;
        if family != "PackedRead" || args.is_empty()
            || self.structs.contains_key(&format!("m{m}::PackedRead"))
        {
            return false;
        }
        if !matches!(args.as_slice(), [element] if matches!(&element.kind,
            TypeRefKind::Named { module: None, name, args } if name == "float32" && args.is_empty()))
        {
            self.error_code(m, span, "E_PACKED_READ_TYPE", "expected exactly PackedRead<float32>");
            return true;
        }
        let Some(block) = self.packed_region.filter(|_| self.packed_function.is_some()
            && self.scopes.len() > 2 && self.async_depth == 0 && !mutable) else {
            self.error_code(m, span, "E_PACKED_READ_SCOPE",
                "bind a read span with let in a nested synchronous block");
            return true;
        };
        if self.is_local(name) || self.lookup_global(m, name).is_some() {
            self.error_code(m, span, "E_PACKED_READ_SCOPE", "a packed read span needs a fresh local name");
            return true;
        }
        if self.packed_borrow.is_some() {
            self.error_code(m, span, "E_PACKED_READ_LOAN", "this owner already has a live read span");
            return true;
        }
        let origin = match &init.kind {
            ExprKind::Call { callee, args } => match (&callee.kind, args.as_slice()) {
                (ExprKind::Field { base, name }, [start, count]) if name == PACKED_READ_NEW =>
                    self.list_place(base).map(|binding| (binding, base, start, count)),
                _ => None,
            },
            _ => None,
        };
        let Some((binding, base, start, count)) = origin else {
            self.error_code(m, init.span, "E_PACKED_READ_INIT",
                "initialize a read span with a checked packed owner.ReadSpan(start, count)");
            return true;
        };
        let owner = self.packed_lists.bindings[&binding];
        let index = Type::Int(IntTy::I32);
        // The owner is not borrowed until both scalar expressions finish.
        self.check_expr(start, Some(&index));
        self.check_expr(count, Some(&index));
        self.set_type(base.id, Type::PackedFloat32List);
        self.set_type(init.id, Type::PackedFloat32Read);
        self.set_res(init.id, Res::Method { name: PACKED_READ_NEW.into() });
        self.packed_lists.views.insert(init.id, PackedView { binding, base: base.id,
            start: start.id, count: count.id, block });
        self.packed_borrow = Some(owner);
        self.scopes.last_mut().expect("packed read scope").insert(name.into(), VarInfo {
            ty: Type::PackedFloat32Read, mutable: false, packed: Some(init.id),
        });
        true
    }

    pub(super) fn check_packed_read_call(
        &mut self, call: &Expr, callee: &Expr, args: &[Expr],
    ) -> Option<Type> {
        let ExprKind::Field { base, name } = &callee.kind else { return None };
        let view = self.packed_binding(base)
            .filter(|key| self.packed_lists.views.contains_key(key))?;
        let m = self.current_module;
        let Some(op) = PackedReadOp::resolve(name).filter(|_| self.async_depth == 0) else {
            self.error_code(m, call.span, "E_PACKED_READ_USE", "packed read spans only support Len and Get");
            return Some(Type::Error);
        };
        let (params, output) = op.operation().signature();
        if args.len() != params.len() {
            self.error_code(m, call.span, "E_PACKED_READ_USE",
                format!("packed read span {name} expects {} argument(s)", params.len()));
            return Some(Type::Error);
        }
        for (arg, ty) in args.iter().zip(params) {
            self.check_expr(arg, Some(ty));
        }
        self.set_type(base.id, Type::PackedFloat32Read);
        self.set_res(call.id, Res::Method { name: name.clone() });
        self.packed_lists.reads.insert(call.id, PackedReadSite {
            view, receiver: base.id, op, index: args.first().map(|e| e.id),
        });
        Some(output)
    }

    pub(super) fn forbid_packed_loan_write(&mut self, binding: ExprId, op: PackedOp, span: Span) -> bool {
        if matches!(op, PackedOp::Set | PackedOp::TryPush)
            && self.packed_borrow.is_some_and(|owner| self.packed_lists.bindings[&binding] == owner)
        {
            self.error_code(self.current_module, span, "E_PACKED_READ_LOAN",
                "cannot write or grow this owner while its packed read span is live");
            return true;
        }
        false
    }
}
