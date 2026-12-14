//! Closed, constructor-inferred generic class instances.
use super::{settle_literal, Checker, FnDef, GenericInstance, Res};
use crate::ast::{Expr, ExprKind, FnDecl, Stmt, StructDecl};
use crate::{Span, Type};
use std::collections::HashMap;

const PREFIX: &str = "$wang-class$";
const CLASS_INSTANCE_LIMIT: usize = 64;

/// Applies to the reserved class name in either a class key or a method key.
pub fn is_generic_class_instance_key(key: &str) -> bool {
    key.split("::").nth(1).is_some_and(|name| name.starts_with(PREFIX))
}

pub(super) fn carries_instance_type(ty: &Type) -> bool {
    use Type::*;
    match ty {
        Struct(key) => is_generic_class_instance_key(key),
        Array(inner) | List(inner) | ReadOnlyList(inner) | Set(inner) | ReadOnlySet(inner)
        | Queue(inner) | Channel(inner) | Rc(inner) | Arc(inner) | Weak(inner)
        | ArenaRef(inner) => carries_instance_type(inner),
        Map(key, value) | ReadOnlyMap(key, value) => {
            carries_instance_type(key) || carries_instance_type(value)
        }
        Fn(params, ret) => carries_instance_type(ret) || params.iter().any(carries_instance_type),
        _ => false,
    }
}

#[derive(Default)]
pub(super) struct ClassSpecialization {
    templates: HashMap<String, ClassTemplate>,
    instances: usize,
}

#[derive(Clone)]
struct ClassTemplate {
    field: String,
    getter: Option<FnDecl>,
}

fn prove_template(decl: &StructDecl) -> Option<ClassTemplate> {
    let [field] = decl.fields.as_slice() else { return None };
    if decl.type_params.len() != 1 || !decl.annotations.is_empty()
        || !decl.implements.is_empty() || !field.readonly || !field.annotations.is_empty()
        || super::specialization::bare_slot(&decl.type_params, &field.ty) != Some(0)
    {
        return None;
    }
    let getter = match decl.methods.as_slice() {
        [] => None,
        [method] if proves_getter(decl, &field.name, method) => Some(method.clone()),
        _ => return None,
    };
    Some(ClassTemplate { field: field.name.clone(), getter })
}

fn proves_getter(decl: &StructDecl, field: &str, method: &FnDecl) -> bool {
    if method.is_async || !method.type_params.is_empty() || !method.params.is_empty()
        || !method.annotations.is_empty()
        || method.ret.as_ref().and_then(|ret| super::specialization::bare_slot(&decl.type_params, ret)) != Some(0)
    {
        return false;
    }
    let Some(body) = &method.body else { return false };
    matches!(body.stmts.as_slice(), [Stmt::Return { value: Some(value), .. }]
        if matches!(&value.kind, ExprKind::Field { base, name }
            if name == field && matches!(&base.kind, ExprKind::Ident(id) if id == "self")))
}

impl Checker {
    /// The prefilled declaration is metadata only; no erased methods enter
    /// the checked function table, even when an unproven class is unused.
    pub(super) fn register_generic_class(&mut self, key: &str, decl: &StructDecl) {
        let module = self.structs[key].module;
        let diagnostics = crate::effects::unexecutable_class_member_contracts(&self.file(module), decl);
        self.diagnostics.extend(diagnostics);
        for method in &decl.methods {
            if let Some(marker) = method.annotations.iter().find(|annotation| annotation.name == "Specialize") {
                self.error_code(module, marker.span, "E_GENERIC_DECL",
                    "@Specialize requires a non-generic receiver; inferred generic classes only support a direct getter");
            }
        }
        let Some(template) = prove_template(decl) else { return };
        let def = self.structs.get_mut(key).expect("prefilled generic class");
        def.fields = vec![(template.field.clone(),
            Type::GenericSlot { declaration: key.to_owned(), ordinal: 0 }, Vec::new())];
        def.readonly_fields = vec![template.field.clone()];
        self.class_specialization.templates.insert(key.to_owned(), template);
    }

    pub(super) fn generic_class_type_reference(
        &mut self, module: usize, qualifier: Option<&str>, name: &str, span: Span,
    ) -> Option<Type> {
        let owner = qualifier.map_or(Some(module), |alias| self.modules[module].aliases.get(alias).copied())?;
        let key = format!("m{owner}::{name}");
        let def = self.structs.get(&key)?;
        if def.type_params.is_empty() || (owner != module && !def.is_pub) {
            return None;
        }
        self.error_code(module, span, "E_GENERIC_CLASS_TARGET",
            "generic classes must be inferred from direct construction; explicit and unapplied type references are not supported");
        Some(Type::Error)
    }

    pub(super) fn reject_generic_class_use(&mut self, span: Span, reason: &str) -> Type {
        self.error_code(self.current_module, span, "E_GENERIC_CLASS_TARGET", reason);
        Type::Error
    }

    pub(super) fn check_generic_class_constructor(
        &mut self, key: &str, whole: &Expr, fields: &[(String, Expr)],
    ) -> Type {
        if self.in_global_init || self.async_depth > 0 || !self.generic_params.is_empty() {
            return self.reject_generic_class_use(whole.span,
                "inferred generic classes require a concrete synchronous local context");
        }
        let Some(template) = self.class_specialization.templates.get(key).cloned() else {
            self.error_code(self.current_module, whole.span, "E_GENERIC_CLASS_DECL",
                "generic class inference requires one readonly type-parameter field and at most one direct getter");
            return Type::Error;
        };
        let [(name, value)] = fields else {
            self.error_code(self.current_module, whole.span, "E_GENERIC_CLASS_INFERENCE",
                "generic class construction requires exactly one initialized field");
            return Type::Error;
        };
        if name != &template.field {
            self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_INFERENCE",
                format!("generic class construction requires the field {}", template.field));
            return Type::Error;
        }
        let actual = self.check_expr(value, None);
        if actual.is_error() {
            return Type::Error;
        }
        let concrete = settle_literal(actual.clone());
        if !matches!(concrete, Type::Bool | Type::Int(_) | Type::UInt(_) | Type::Float(_) | Type::Str) {
            self.error_code(self.current_module, value.span, "E_GENERIC_CLASS_INFERENCE",
                "generic class field must determine an exact concrete bool, integer, float or string type");
            return Type::Error;
        }
        if actual != concrete && self.coerce(value, actual, &concrete).is_error() {
            return Type::Error;
        }
        let def = &self.structs[key];
        let name = format!("{PREFIX}{}${}", def.name, concrete.key());
        let concrete_key = format!("m{}::{name}", def.module);
        if !self.structs.contains_key(&concrete_key) {
            if self.class_specialization.instances >= CLASS_INSTANCE_LIMIT {
                self.error_code(self.current_module, whole.span, "E_GENERIC_CLASS_BUDGET",
                    format!("checked generic class construction is limited to {CLASS_INSTANCE_LIMIT} distinct instances"));
                return Type::Error;
            }
            self.class_specialization.instances += 1;
            let mut instance = def.clone();
            instance.key = concrete_key.clone();
            instance.type_params.clear();
            instance.is_pub = false;
            instance.fields[0].1 = concrete.clone();
            instance.generic_instance = Some(GenericInstance {
                template: key.to_owned(),
                concrete_types: vec![concrete.clone()],
            });
            let module = instance.module;
            self.structs.insert(concrete_key.clone(), instance);
            if let Some(getter) = template.getter {
                let getter_key = format!("{concrete_key}::{}", getter.name);
                let mut body = getter.body.expect("proven getter");
                let mut next = self.types.len() as crate::ast::ExprId;
                crate::ast::renumber_block(&mut body, &mut next);
                self.types.resize(next as usize, Type::Void);
                self.resolutions.resize(next as usize, Res::None);
                self.functions.insert(getter_key.clone(), FnDef {
                    key: getter_key.clone(),
                    module,
                    name: format!("{name}.{}", getter.name),
                    type_params: Vec::new(),
                    params: Vec::new(),
                    take_params: Default::default(),
                    mutable_params: Default::default(),
                    generic_instance: Some(GenericInstance {
                        template: format!("{key}::{}", getter.name),
                        concrete_types: vec![concrete.clone()],
                    }),
                    ret: concrete,
                    body: Some(body),
                    statements: Default::default(),
                    annotations: Vec::new(),
                    span: getter.span,
                    is_pub: getter.is_pub,
                    is_extern: false,
                    is_async: false,
                    dll: None,
                });
                self.scalar_specialization.pending.push_back(getter_key);
            }
        }
        self.set_res(whole.id, Res::StructCtor { key: concrete_key.clone() });
        Type::Struct(concrete_key)
    }
}
