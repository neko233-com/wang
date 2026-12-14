//! Shared checker boundaries for finite, non-erased scalar sums.
use super::*;

impl Checker {
    pub(super) fn reject_sum(
        &mut self,
        module: usize,
        span: Span,
        layout: InlineSum,
        context: &str,
    ) -> Type {
        let code = match layout.family() {
            InlineFamily::Option => "E_OPTION_CONTEXT",
            InlineFamily::Result => "E_RESULT_CONTEXT",
        };
        self.error_code(module, span, code,
            format!("{layout} is not supported in {context}; use a checked local or ordinary Wang function"));
        Type::Error
    }

    pub(super) fn resolve_sum(
        &mut self,
        module: usize,
        span: Span,
        family: InlineFamily,
        args: &[TypeRef],
    ) -> Type {
        let layout = match (family, args) {
            (InlineFamily::Option, [payload]) => {
                SumPayload::from_type(&self.resolve_type(payload, module)).map(InlineSum::Option)
            }
            (InlineFamily::Result, [ok, err]) => {
                let ok = SumPayload::from_type(&self.resolve_type(ok, module));
                let err = SumPayload::from_type(&self.resolve_type(err, module));
                ok.zip(err).map(|(ok, err)| InlineSum::Result(ok, err))
            }
            _ => None,
        };
        if let Some(layout) = layout {
            return layout.ty();
        }
        self.reject_sum_payload(module, span, family)
    }

    fn reject_sum_payload(&mut self, module: usize, span: Span, family: InlineFamily) -> Type {
        let (code, name) = match family {
            InlineFamily::Option => ("E_OPTION_PAYLOAD", "Option<P>"),
            InlineFamily::Result => ("E_RESULT_PAYLOAD", "Result<Ok, Err>"),
        };
        self.error_code(
            module,
            span,
            code,
            format!(
                "{name} requires bool or signed/unsigned 8-, 16-, or 32-bit scalar payload types"
            ),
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
        expected: Option<&Type>,
    ) -> Type {
        let family = variant.family();
        let arity = usize::from(variant.has_payload());
        if arity != args.len() {
            let code = match family {
                InlineFamily::Option => "E_OPTION_CONSTRUCTOR",
                InlineFamily::Result => "E_RESULT_CONSTRUCTOR",
            };
            self.error_code(
                self.current_module,
                call.span,
                code,
                format!("{} expects {arity} argument(s)", variant.pattern_name()),
            );
            return Type::Error;
        }
        let context = expected
            .and_then(Type::direct_inline_sum)
            .filter(|s| s.family() == family);
        let layout = if let (None, InlineVariant::Some, [expr]) = (context, variant, args) {
            let actual = self.check_expr(expr, None);
            let payload = if matches!(actual, Type::LitInt(_)) {
                SumPayload::Signed(SumWidth::W32)
            } else if let Some(payload) = SumPayload::from_type(&actual) {
                payload
            } else if actual.is_error() {
                return Type::Error;
            } else {
                return self.reject_sum_payload(self.current_module, expr.span, family);
            };
            if self.coerce(expr, actual, &payload.ty()).is_error() {
                return Type::Error;
            }
            InlineSum::Option(payload)
        } else {
            let layout = context.unwrap_or_else(|| family.default_layout());
            if let (Some(payload), [expr]) = (layout.payload(variant), args) {
                let expected = payload.ty();
                let signed_literal = matches!(&expr.kind,
                    ExprKind::Unary { op: UnOp::Neg, expr } if matches!(expr.kind, ExprKind::Int(_)));
                // Keep the original sign until the width check. Otherwise a
                // contextual unsigned lane treats -1 as unsigned arithmetic.
                // An explicit numeric cast still has its normal wrap rules.
                let actual = if matches!(payload, SumPayload::Unsigned(_)) && signed_literal {
                    let literal = self.check_expr(expr, None);
                    self.coerce(expr, literal, &expected)
                } else {
                    self.check_expr(expr, Some(&expected))
                };
                if actual.is_error() {
                    return Type::Error;
                }
            }
            layout
        };
        self.set_res(call.id, Res::InlineSum { variant, layout });
        layout.ty()
    }
}
