//! Checked scalar monomorphization for opt-in one-parameter functions.
use super::{settle_literal, Checker, FnDef, Res, StructDef};
use crate::ast::{Block, Expr, ExprId, ExprKind, Stmt};
use crate::{Span, Type};
use std::collections::{BTreeMap, HashSet, VecDeque};

pub(super) const MARKER: &str = "Specialize";
const PREFIX: &str = "$wang-specialize$";
pub const SCALAR_INSTANCE_LIMIT: usize = 64;
const TEMPLATE_DEPTH: usize = 16;
const TEMPLATE_STATEMENTS: usize = 128;
const TEMPLATE_COMPOSITION_HOPS: usize = 16;

#[derive(Default)]
pub(super) struct ScalarSpecialization {
    pub(super) verified: HashSet<String>,
    pub(super) pending: VecDeque<String>,
    pub(super) checking_template: bool,
    instances: usize,
}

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

fn method_owner(f: &FnDef) -> Option<&str> {
    f.key.rsplit_once("::")
        .and_then(|(namespace, _)| namespace.contains("::").then_some(namespace))
}

fn declaration_problem(f: &FnDef, owner: Option<&StructDef>) -> Option<&'static str> {
    if f.annotations.len() != 1 || !f.annotations[0].args.is_empty() {
        return Some("@Specialize takes no arguments and cannot combine with other annotations");
    }
    if f.is_async || f.is_extern || f.name == "main" || f.type_params.len() != 1
        || !f.take_params.is_empty() || !f.mutable_params.is_empty()
    {
        return Some("@Specialize requires a synchronous non-entry Wang function or class method with one type parameter");
    }
    if method_owner(f).is_some()
        && !owner.is_some_and(|class| {
            !class.is_value && class.type_params.is_empty() && class.implements.is_empty()
        })
    {
        return Some("@Specialize methods require a concrete non-generic class without interface dispatch");
    }
    if f.ret != Type::TypeParam || !f.params.iter().any(|(_, ty)| *ty == Type::TypeParam)
        || f.params.iter().any(|(_, ty)| *ty != Type::TypeParam && !scalar(ty))
    {
        return Some("@Specialize needs a T result, at least one T input and only T or fixed scalar parameters");
    }
    None
}

fn forwarding_target(checker: &Checker, caller: &FnDef, callee: &Expr, args: &[Expr]) -> Option<String> {
    let ExprKind::Ident(name) = &callee.kind else { return None };
    if method_owner(caller).is_some() || caller.params.iter().any(|(param, _)| param == name) {
        return None;
    }
    let key = format!("m{}::{name}", caller.module);
    let target = checker.functions.get(&key)?;
    if !target.is_specialization_template()
        || method_owner(target).is_some()
        || args.len() != target.params.len()
        || !args.iter().zip(&target.params).all(|(actual, (_, expected))| {
            // T forwards as T and a fixed scalar can only go to the
            // identical fixed type. No other expression acquires proof.
            matches!(&actual.kind, ExprKind::Ident(name)
                if caller.params.iter().any(|(param, ty)| param == name && ty == expected))
        })
    {
        return None;
    }
    Some(key)
}

fn body_is_closed(
    checker: &Checker,
    f: &FnDef,
    owner: Option<&StructDef>,
    body: &Block,
    depth: usize,
    budget: &mut usize,
    forwarded: &mut Option<String>,
) -> bool {
    if depth >= TEMPLATE_DEPTH {
        return false;
    }
    body.stmts.iter().all(|stmt| {
        let Some(remaining) = budget.checked_sub(1) else { return false };
        *budget = remaining;
        match stmt {
            Stmt::Return { value: Some(value), .. } => match &value.kind {
                ExprKind::Ident(name) =>
                    f.params.iter().any(|(param, ty)| param == name && *ty == Type::TypeParam),
                ExprKind::Call { callee, args } if forwarded.is_none() => {
                    *forwarded = forwarding_target(checker, f, callee, args);
                    forwarded.is_some()
                }
                _ => false,
            },
            Stmt::If { cond, then_block, else_block, .. } => {
                let condition_is_bool = match &cond.kind {
                    ExprKind::Bool(_) => true,
                    ExprKind::Ident(name) => f.params.iter().any(|(param, ty)| param == name && *ty == Type::Bool),
                    ExprKind::Field { base, name } => {
                        matches!(&base.kind, ExprKind::Ident(receiver) if receiver == "self")
                            && owner.and_then(|class| class.field_type(name)) == Some(&Type::Bool)
                    }
                    _ => false,
                };
                condition_is_bool
                    && body_is_closed(checker, f, owner, then_block, depth + 1, budget, forwarded)
                    && else_block.as_ref().is_none_or(|alt| body_is_closed(checker, f, owner, alt, depth + 1, budget, forwarded))
            }
            Stmt::Block(body) => body_is_closed(checker, f, owner, body, depth + 1, budget, forwarded),
            _ => false,
        }
    })
}

// Each template can certify at most one outgoing edge. Prove every path
// before any concrete function body can request a downstream instance.
fn composition_problem<'a>(
    graph: &'a BTreeMap<String, Option<String>>,
    mut key: &'a str,
) -> Option<(&'static str, &'static str)> {
    let mut visited = HashSet::new();
    for _ in 0..=TEMPLATE_COMPOSITION_HOPS {
        if !visited.insert(key) {
            return Some(("E_GENERIC_DECL", "specialization forwarding contains a cycle"));
        }
        match graph.get(key) {
            Some(Some(next)) => key = next,
            Some(None) => return None,
            None => return Some(("E_GENERIC_DECL", "specialization forwarding target is unproven")),
        }
    }
    Some(("E_GENERIC_BUDGET", "specialization forwarding exceeds 16 direct calls"))
}

impl Checker {
    pub(super) fn check_specialization_declarations(&mut self) {
        let mut failures = Vec::new();
        let mut graph = BTreeMap::new();
        for f in self.functions.values()
            .chain(self.interfaces.values().flat_map(|i| &i.methods))
            .filter(|f| f.is_specialization_template())
        {
            let owner = method_owner(f).and_then(|key| self.structs.get(key));
            if let Some(reason) = declaration_problem(f, owner) {
                failures.push((f.module, f.span, "E_GENERIC_DECL", reason));
                continue;
            }
            let mut budget = TEMPLATE_STATEMENTS;
            let mut forwarded = None;
            if f.body.as_ref().is_some_and(|body| {
                super::block_returns(body)
                    && body_is_closed(self, f, owner, body, 0, &mut budget, &mut forwarded)
            }) {
                graph.insert(f.key.clone(), forwarded);
            } else {
                failures.push((f.module, f.span, "E_GENERIC_DECL",
                    "@Specialize requires a closed scalar body; free functions may return one same-module marked call with unchanged parameters"));
            }
        }
        for key in graph.keys() {
            if let Some((code, reason)) = composition_problem(&graph, key) {
                let f = &self.functions[key];
                failures.push((f.module, f.span, code, reason));
            } else {
                self.scalar_specialization.verified.insert(key.clone());
            }
        }
        failures.sort_by_key(|(module, span, _, _)| (*module, span.start));
        for (module, span, code, reason) in failures {
            self.error_code(module, span, code, reason);
        }
    }

    pub(super) fn specialize_call(
        &mut self,
        template: &FnDef,
        call: ExprId,
        args: &[Expr],
        span: Span,
    ) -> Type {
        let owner_key = method_owner(template);
        if !self.scalar_specialization.verified.contains(&template.key) {
            return Type::Error;
        }
        if self.in_global_init {
            self.error_code(self.current_module, span, "E_GENERIC_TARGET",
                "specialized generic calls are not supported in global initializers");
            return Type::Error;
        }
        if self.scalar_specialization.checking_template {
            // Only the certified forwarding edge can reach here. Check the
            // source template for diagnostics, but don't generate an erased
            // fallback body; only concrete clones are execution targets.
            self.check_call_args(template, args, span);
            self.set_res(call, direct_resolution(template.module, template.name.clone()));
            return template.ret.clone();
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
        let (namespace, _) = template.key.rsplit_once("::").expect("checked template key");
        let key = format!("{namespace}::{name}");
        if !self.functions.contains_key(&key) {
            if self.scalar_specialization.instances >= SCALAR_INSTANCE_LIMIT {
                self.error_code(self.current_module, span, "E_GENERIC_BUDGET", format!(
                    "checked scalar generic specialization is limited to {SCALAR_INSTANCE_LIMIT} distinct instances"
                ));
                return Type::Error;
            }
            self.scalar_specialization.instances += 1;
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
            self.functions.insert(key.clone(), instance);
            self.scalar_specialization.pending.push_back(key.clone());
        }
        let resolution = if let Some(owner) = owner_key {
            Res::UserMethod { key, owner: owner.to_owned() }
        } else {
            direct_resolution(template.module, name)
        };
        self.set_res(call, resolution);
        concrete
    }
}

fn direct_resolution(module: usize, name: String) -> Res {
    Res::Fn {
        module,
        name,
        is_extern: false,
        dll: None,
        take_params: Default::default(),
        mutable_params: Default::default(),
    }
}
