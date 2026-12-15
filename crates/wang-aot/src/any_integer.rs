//! Narrow native proof for an erased signed integer, not a runtime type tag.
use crate::{CheckedProject, Expr, ExprKind, FnState, Inputs, Integer, Res, Type, UnOp, Value};
use wang_core::{ast::TypeRefKind, types::IntTy};

const UNPROVEN: &str = "E_NATIVE_ANY_INT: cannot cast `any` to a signed integer without an in-range signed literal; keep a typed integer or use the VM";

impl FnState {
    fn signed_local(&self, expr: &Expr, value: Value) -> Option<i64> {
        let ExprKind::Ident(name) = &expr.kind else { return None };
        let local = self.lookup(name)?;
        let &(original, n) = self.signed_literals.get(&local.as_u32())?;
        (original == value).then_some(n)
    }

    pub(super) fn signed_binding(
        &self,
        program: &CheckedProject,
        init: &Expr,
        ty: &Type,
        value: Value,
    ) -> Option<i64> {
        // Follow only a direct read or the exact literal lowering. In
        // particular, a folded expression or a no-op cast is not a literal.
        let n = match &init.kind {
            ExprKind::Int(n) => *n,
            ExprKind::Ident(_) => self.signed_local(init, value)?,
            ExprKind::Unary { op: UnOp::Neg, expr } if matches!(ty, Type::Int(_) | Type::LitInt(_)) => {
                let ExprKind::Int(n) = &expr.kind else { return None };
                let Res::Compute { op } = program.resolutions.get(init.id as usize)? else {
                    return None;
                };
                if program.types.get(expr.id as usize) != Some(&Type::Int(IntTy::I64))
                    || !matches!(op.bind(init), Ok(Inputs::Unary(UnOp::Neg, _)))
                    || op.integer.is_some_and(|width| width.ty() != *ty)
                {
                    return None;
                }
                n.checked_neg()?
            }
            _ => return None,
        };
        match ty {
            Type::Any => Some(n),
            Type::Int(width) if width.wrap(n) == n => Some(n),
            Type::LitInt(actual) if *actual == n => Some(n),
            _ => None,
        }
    }

    pub(super) fn recover_signed_literal(
        &self,
        program: &CheckedProject,
        cast: &Expr,
        value: Value,
        target: IntTy,
    ) -> Result<Value, String> {
        let ExprKind::Cast { expr, ty } = &cast.kind else { return Err(UNPROVEN.into()) };
        let TypeRefKind::Named { module: None, name, args } = &ty.kind else {
            return Err(UNPROVEN.into());
        };
        let Some(Res::Compute { op }) = program.resolutions.get(cast.id as usize) else {
            return Err(UNPROVEN.into());
        };
        // Test the *written* destination before any contextual widening.
        // Normal static integer casts can wrap; recovery from any cannot.
        if !args.is_empty()
            || Type::from_name(name) != Some(Type::Int(target))
            || op.integer != Some(Integer::Signed(target))
            || !self.signed_local(expr, value).is_some_and(|n| target.wrap(n) == n)
        {
            return Err(UNPROVEN.into());
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use crate::{tests::in_memory_build, AotCompiler};

    fn lower(source: &str) -> Result<(), String> {
        let build = in_memory_build(source);
        AotCompiler::new(&build, false, Some("x86_64-pc-windows-msvc"), Vec::new(), false)?
            .compile()
            .map(|_| ())
    }

    fn reject(source: &str) {
        let message = lower(source).expect_err("native literal proof must fail");
        assert!(message.contains("E_NATIVE_ANY_INT: cannot cast"), "{source}: {message}");
    }

    #[test]
    fn native_any_signed_literals_aliases_and_typed_wrap() {
        lower(include_str!("../../../tests/fixtures/native-any-signed.wang")).unwrap();
    }

    #[test]
    fn native_any_signed_written_width_precedes_widening() {
        for (n, width) in [("128", 8), ("-129", 8), ("32768", 16), ("2147483648", 32)] {
            reject(&format!(
                "fn main() {{ let n: int64 = {n}; let x: any = n; let y: int64 = x as int{width}; Io.Println(y); }}"
            ));
        }
    }

    #[test]
    fn native_any_signed_unknown_or_reassigned_has_no_origin() {
        for source in [
            "fn read(v: any) -> int { return v as int; } fn main() { Io.Println(read(42)); }",
            "fn get() -> any { let x: any = 42; return x; } fn main() { let v: any = get(); Io.Println(v as int); }",
            "fn main() { var v: any = 42; v = 43; Io.Println(v as int); }",
            "fn read(b: bool) -> int { var v: any = 42; if (b) { v = 43; } return v as int; } fn main() { Io.Println(read(true)); }",
            "fn main() { let n: int = 40 + 2; let x: any = n; Io.Println(x as int); }",
        ] {
            reject(source);
        }
    }
}
