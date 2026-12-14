//! Shared checker boundaries for the concrete, non-erased inline sums.
use super::*;

impl Checker {
    pub(super) fn reject_sum(
        &mut self,
        module: usize,
        span: Span,
        family: InlineSum,
        context: &str,
    ) -> Type {
        let code = match family {
            InlineSum::BoolOption => "E_OPTION_CONTEXT",
            InlineSum::Int32Result => "E_RESULT_CONTEXT",
        };
        self.error_code(
            module,
            span,
            code,
            format!(
                "{} is not supported in {context}; use a checked local or ordinary Wang function",
                family.ty()
            ),
        );
        Type::Error
    }

    pub(super) fn resolve_sum(
        &mut self,
        module: usize,
        span: Span,
        family: InlineSum,
        args: &[TypeRef],
    ) -> Type {
        let (required, code): (&[Type], &str) = match family {
            InlineSum::BoolOption => (&[Type::Bool], "E_OPTION_PAYLOAD"),
            InlineSum::Int32Result => (
                &[Type::Int(IntTy::I32), Type::Int(IntTy::I32)],
                "E_RESULT_PAYLOAD",
            ),
        };
        if args.len() == required.len()
            && args
                .iter()
                .zip(required)
                .all(|(arg, ty)| self.resolve_type(arg, module) == *ty)
        {
            return family.ty();
        }
        self.error_code(
            module,
            span,
            code,
            format!("only the concrete type {} is supported", family.ty()),
        );
        Type::Error
    }

    pub(super) fn signature_sum(ret: &Type, params: &[(String, Type)]) -> Option<InlineSum> {
        ret.inline_sum()
            .or_else(|| params.iter().find_map(|(_, ty)| ty.inline_sum()))
    }

    pub(super) fn sum_argument(&self, args: &[Expr]) -> Option<InlineSum> {
        args.iter()
            .find_map(|arg| self.types.get(arg.id as usize).and_then(Type::inline_sum))
    }

    pub(super) fn check_sum_constructor(
        &mut self,
        call: &Expr,
        variant: InlineVariant,
        args: &[Expr],
    ) -> Type {
        let expected = variant.payload_type();
        if usize::from(expected.is_some()) != args.len() {
            let code = match variant.family() {
                InlineSum::BoolOption => "E_OPTION_CONSTRUCTOR",
                InlineSum::Int32Result => "E_RESULT_CONSTRUCTOR",
            };
            self.error_code(
                self.current_module,
                call.span,
                code,
                format!(
                    "{} expects {} argument(s)",
                    variant.pattern_name(),
                    usize::from(expected.is_some())
                ),
            );
            return Type::Error;
        }
        if let (Some(expected), [payload]) = (expected, args) {
            if self.check_expr(payload, Some(&expected)).is_error() {
                return Type::Error;
            }
        }
        self.set_res(call.id, Res::InlineSum { variant });
        variant.family().ty()
    }
}
