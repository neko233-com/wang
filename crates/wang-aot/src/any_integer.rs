//! Narrow native proof for an erased integer, not a runtime type tag.
use crate::{CheckedProject, Expr, ExprKind, FnState, Inputs, Integer, Res, Type, UnOp, Value};
use wang_core::ast::TypeRefKind;
use wang_core::ir::IntegerPayload;
use wang_core::types::{IntTy, UIntTy};

const UNPROVEN: &str = "E_NATIVE_ANY_INT: cannot cast `any` to an integer without an in-range integer literal; keep a typed integer or use the VM";

impl FnState {
    fn integer_local(
        &self,
        program: &CheckedProject,
        expr: &Expr,
        value: Value,
    ) -> Option<IntegerPayload> {
        let ExprKind::Ident(name) = &expr.kind else { return None };
        if !matches!(program.resolutions.get(expr.id as usize), Some(Res::None)) {
            return None;
        }
        let local = self.lookup(name)?;
        let &(original, n) = self.integer_literals.get(&local.as_u32())?;
        (original == value).then_some(n)
    }

    pub(super) fn integer_binding(
        &self,
        program: &CheckedProject,
        init: &Expr,
        ty: &Type,
        value: Value,
    ) -> Option<IntegerPayload> {
        use IntegerPayload::{Signed, Unsigned};
        // Follow only a direct read or the exact literal lowering. In
        // particular, a folded expression or a no-op cast is not a literal.
        let n = match &init.kind {
            ExprKind::Int(n) if matches!(ty, Type::UInt(_)) => Unsigned(u64::try_from(*n).ok()?),
            ExprKind::Int(n) => Signed(*n),
            ExprKind::WideInt(n) => {
                let Res::Compute { op } = program.resolutions.get(init.id as usize)? else {
                    return None;
                };
                if ty != &Type::UInt(UIntTy::U64)
                    || op.integer != Some(Integer::Unsigned(UIntTy::U64))
                    || !matches!(op.bind(init), Ok(Inputs::Constant(bits)) if bits == *n as i64)
                {
                    return None;
                }
                Unsigned(*n)
            }
            ExprKind::Ident(_) => self.integer_local(program, init, value)?,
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
                Signed(n.checked_neg()?)
            }
            _ => return None,
        };
        // A typed alias must preserve both family and mathematical value.
        // Erasure forwards evidence; it cannot create or change its tag.
        match ty {
            Type::Any => Some(n),
            Type::LitInt(actual) if Signed(*actual) == n => Some(n),
            _ => n.recover(Integer::of(ty)?).filter(|v| *v == n),
        }
    }

    pub(super) fn recover_integer_literal(
        &self,
        program: &CheckedProject,
        cast: &Expr,
        value: Value,
        target: &Type,
    ) -> Result<Value, String> {
        let ExprKind::Cast { expr, ty } = &cast.kind else { return Err(UNPROVEN.into()) };
        let TypeRefKind::Named { module: None, name, args } = &ty.kind else {
            return Err(UNPROVEN.into());
        };
        let Some(Res::Compute { op }) = program.resolutions.get(cast.id as usize) else {
            return Err(UNPROVEN.into());
        };
        // Check the written width, not a wider storage context. For a
        // lossless integer recovery both native representations have equal bits.
        let width = Integer::of(target).ok_or(UNPROVEN)?;
        if !args.is_empty()
            || Type::from_name(name).as_ref() != Some(target)
            || op.integer != Some(width)
            || self.integer_local(program, expr, value).and_then(|n| n.recover(width)).is_none()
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
    fn any_integer_recovery_accepts_aliases_and_exact_target_families() {
        lower(include_str!("../../../tests/fixtures/native-any-integer.wang")).unwrap();
    }

    #[test]
    fn any_integer_recovery_refuses_negative_high_bit_and_narrow_overflow() {
        for (source, n, target, storage) in [
            ("int8", "-1", "uint64", "uint64"),
            ("uint64", "9223372036854775808", "int64", "int64"),
            ("uint64", "18446744073709551615", "int64", "int64"),
            ("uint16", "255", "int8", "int64"),
            ("uint16", "256", "uint8", "uint64"),
            ("int32", "256", "uint8", "uint64"),
        ] {
            reject(&format!(
                "fn main() {{ let n: {source} = {n}; let x: any = n; let y: {storage} = x as {target}; Io.Println(y); }}"
            ));
        }
    }

    #[test]
    fn any_integer_recovery_does_not_infer_unsigned_words() {
        for source in [
            "fn read(v: any) -> uint8 { return v as uint8; } fn main() { Io.Println(read(42)); }",
            "fn main() { let n: uint8 = 7; var v: any = n; v = n; Io.Println(v as uint8); }",
            "fn main() { let n: uint8 = 3; let m: uint8 = n + n; let v: any = m; Io.Println(v as uint8); }",
            "fn main() { let n: uint8 = 3; let v: any = n as uint8; Io.Println(v as uint8); }",
        ] {
            reject(source);
        }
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
