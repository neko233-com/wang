//! Compile-time boundary of the closed inline Boolean Optional specialization.
use super::*;
use crate::ir::OptionConstructor;

impl Checker {
    pub(super) fn reject_option(&mut self, module: usize, span: Span, context: &str) -> Type {
        self.error_code(
            module,
            span,
            "E_OPTION_CONTEXT",
            format!("Option<bool> is not supported in {context}; use a checked local or ordinary Wang function"),
        );
        Type::Error
    }

    pub(super) fn resolve_option(&mut self, module: usize, span: Span, args: &[TypeRef]) -> Type {
        if let [payload] = args {
            let ty = self.resolve_type(payload, module);
            if ty == Type::Bool {
                return Type::OptionBool;
            }
        }
        self.error_code(
            module,
            span,
            "E_OPTION_PAYLOAD",
            "only the concrete type Option<bool> is supported",
        );
        Type::Error
    }

    pub(super) fn has_option_arg(&self, args: &[Expr]) -> bool {
        args.iter().any(|arg| {
            self.types
                .get(arg.id as usize)
                .is_some_and(Type::contains_option)
        })
    }

    pub(super) fn check_option_constructor(
        &mut self,
        call: &Expr,
        constructor: OptionConstructor,
        args: &[Expr],
    ) -> Type {
        if args.len() != constructor.expected_arguments() {
            self.error_code(
                self.current_module,
                call.span,
                "E_OPTION_CONSTRUCTOR",
                format!(
                    "Option.{constructor:?} expects {} argument(s)",
                    constructor.expected_arguments()
                ),
            );
            return Type::Error;
        }
        if let [payload] = args {
            if self.check_expr(payload, Some(&Type::Bool)).is_error() {
                return Type::Error;
            }
        }
        self.set_res(call.id, Res::Option { constructor });
        Type::OptionBool
    }
}
