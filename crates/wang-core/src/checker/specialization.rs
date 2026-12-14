//! Checked scalar monomorphization for opt-in one-parameter functions.
use super::{settle_literal, Checker, FnDef, Res};
use crate::ast::{Block, Expr, ExprId, ExprKind, Stmt};
use crate::{Span, Type};

pub(super) const MARKER: &str = "Specialize";
const PREFIX: &str = "$wang-specialize$";
pub const SCALAR_INSTANCE_LIMIT: usize = 64;
const TEMPLATE_DEPTH: usize = 16;
const TEMPLATE_STATEMENTS: usize = 128;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GenericInstance {
    /// Project-local qualified template identity; never a persisted identifier.
    pub template: String,
    pub concrete_types: [Type; 1],
}

pub fn is_scalar_instance_name(name: &str) -> bool {
    name.starts_with(PREFIX)
}

fn scalar(ty: &Type) -> bool {
    matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_))
}

fn declaration_problem(f: &FnDef) -> Option<&'static str> {
    if f.annotations.len() != 1 || !f.annotations[0].args.is_empty() {
        return Some("@Specialize takes no arguments and cannot combine with other annotations");
    }
    if f.is_async || f.is_extern || f.name == "main" || f.type_params.len() != 1
        || f.key != format!("m{}::{}", f.module, f.name)
        || !f.take_params.is_empty() || !f.mutable_params.is_empty()
    {
        return Some("@Specialize requires a synchronous non-entry Wang free function with one type parameter");
    }
    if f.ret != Type::TypeParam || !f.params.iter().any(|(_, ty)| *ty == Type::TypeParam)
        || f.params.iter().any(|(_, ty)| *ty != Type::TypeParam && !scalar(ty))
    {
        return Some("@Specialize needs a T result, at least one T input and only T or fixed scalar parameters");
    }
    let mut budget = TEMPLATE_STATEMENTS;
    if !f.body.as_ref().is_some_and(|body| body_is_closed(f, body, 0, &mut budget)) {
        return Some("@Specialize only supports T parameter returns and branches on concrete bool parameters or literals, without calls or recursion");
    }
    None
}

fn body_is_closed(f: &FnDef, body: &Block, depth: usize, budget: &mut usize) -> bool {
    if depth >= TEMPLATE_DEPTH {
        return false;
    }
    body.stmts.iter().all(|stmt| {
        let Some(remaining) = budget.checked_sub(1) else { return false };
        *budget = remaining;
        match stmt {
            Stmt::Return { value: Some(value), .. } => {
                matches!(&value.kind, ExprKind::Ident(name)
                    if f.params.iter().any(|(param, ty)| param == name && *ty == Type::TypeParam))
            }
            Stmt::If { cond, then_block, else_block, .. } => {
                let condition_is_bool = match &cond.kind {
                    ExprKind::Bool(_) => true,
                    ExprKind::Ident(name) => f.params.iter().any(|(param, ty)| param == name && *ty == Type::Bool),
                    _ => false,
                };
                condition_is_bool
                    && body_is_closed(f, then_block, depth + 1, budget)
                    && else_block.as_ref().is_none_or(|alt| body_is_closed(f, alt, depth + 1, budget))
            }
            Stmt::Block(body) => body_is_closed(f, body, depth + 1, budget),
            _ => false,
        }
    })
}

impl Checker {
    pub(super) fn check_specialization_declarations(&mut self) {
        let mut failures: Vec<_> = self.functions.values()
            .chain(self.interfaces.values().flat_map(|i| &i.methods))
            .filter(|f| f.is_specialization_template())
            .filter_map(|f| declaration_problem(f).map(|reason| (f.module, f.span, reason)))
            .collect();
        failures.sort_by_key(|(module, span, _)| (*module, span.start));
        for (module, span, reason) in failures {
            self.error_code(module, span, "E_GENERIC_DECL", reason);
        }
    }

    pub(super) fn specialize_call(
        &mut self,
        template: &FnDef,
        call: ExprId,
        args: &[Expr],
        span: Span,
    ) -> Type {
        if declaration_problem(template).is_some() {
            return Type::Error;
        }
        if self.in_global_init {
            self.error_code(self.current_module, span, "E_GENERIC_TARGET",
                "specialized generic calls are not supported in global initializers");
            return Type::Error;
        }
        if template.params.len() != args.len() {
            self.error_code(self.current_module, span, "E_GENERIC_INFERENCE", format!(
                "expected {} generic call operands, found {}", template.params.len(), args.len()
            ));
            return Type::Error;
        }
        let mut inferred = None;
        for (arg, (_, ty)) in args.iter().zip(&template.params) {
            if *ty != Type::TypeParam {
                self.check_expr(arg, Some(ty));
                continue;
            }
            let actual = self.check_expr(arg, None);
            let concrete = settle_literal(actual.clone());
            if actual.is_error() {
                return Type::Error;
            }
            if !scalar(&concrete) || inferred.as_ref().is_some_and(|previous| *previous != concrete) {
                self.error_code(self.current_module, arg.span, "E_GENERIC_INFERENCE",
                    "every T argument must have the same concrete bool, integer or float type");
                return Type::Error;
            }
            if actual != concrete {
                self.coerce(arg, actual, &concrete);
            }
            inferred = Some(concrete);
        }
        let concrete = inferred.expect("valid template takes a T parameter");
        let name = format!("{PREFIX}{}${}", template.name, concrete.key());
        let key = format!("m{}::{name}", template.module);
        if !self.functions.contains_key(&key) {
            if self.scalar_instance_count >= SCALAR_INSTANCE_LIMIT {
                self.error_code(self.current_module, span, "E_GENERIC_BUDGET", format!(
                    "checked scalar generic specialization is limited to {SCALAR_INSTANCE_LIMIT} distinct instances"
                ));
                return Type::Error;
            }
            self.scalar_instance_count += 1;
            let mut instance = template.clone();
            instance.key = key.clone();
            instance.name = name.clone();
            instance.type_params.clear();
            instance.annotations.clear();
            instance.is_pub = false;
            instance.generic_instance = Some(GenericInstance {
                template: template.key.clone(),
                concrete_types: [concrete.clone()],
            });
            instance.statements = Default::default();
            for (_, ty) in &mut instance.params {
                if *ty == Type::TypeParam {
                    *ty = concrete.clone();
                }
            }
            instance.ret = concrete.clone();
            let mut next = self.types.len() as ExprId;
            crate::ast::renumber_block(instance.body.as_mut().expect("checked template body"), &mut next);
            self.types.resize(next as usize, Type::Void);
            self.resolutions.resize(next as usize, Res::None);
            self.functions.insert(key, instance);
        }
        self.set_res(call, Res::Fn {
            module: template.module,
            name,
            is_extern: false,
            dll: None,
            take_params: Default::default(),
            mutable_params: Default::default(),
        });
        concrete
    }
}
