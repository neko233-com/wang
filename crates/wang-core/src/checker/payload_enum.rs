//! Closed named value enums. Source type checks are nominal; the
//! private word codec is shared only after the case and type have been proved.
use super::*;
use crate::ir::PayloadCase;

/// A package link (or any edge without ordinary file provenance) quarantines
/// its target graph for imported named enums. A second quoted alias cannot
/// turn a package target into a local source declaration.
pub(super) fn non_file_modules(modules: &[ModuleUnit]) -> HashSet<usize> {
    let mut todo = Vec::new();
    for module in modules {
        todo.extend(module.aliases.iter().filter_map(|(alias, &target)| {
            (!module.source_file_aliases.contains(alias)).then_some(target)
        }));
    }
    let mut excluded = HashSet::new();
    while let Some(id) = todo.pop() {
        if excluded.insert(id) {
            todo.extend(modules[id].aliases.values().copied());
        }
    }
    excluded
}

impl EnumDef {
    pub(super) fn is_payload(&self) -> bool {
        self.variants
            .iter()
            .any(|variant| variant.case_signature.is_some())
    }
}

fn has_private_signature(f: &FnDef) -> bool {
    !f.is_pub
        && !f.is_extern
        && !f.is_async
        && f.name != "main"
        && f.type_params.is_empty()
        && f.generic_instance.is_none()
        && f.annotations.is_empty()
        && f.take_params.is_empty()
        && f.mutable_params.is_empty()
        && f.key == format!("m{}::{}", f.module, f.name)
}

impl Checker {
    pub(super) fn check_payload_enum_declaration(&mut self, module: usize, decl: &EnumDecl) {
        if !decl.variants.iter().any(|v| v.case_signature.is_some()) {
            return;
        }
        if !decl.annotations.is_empty()
            || is_builtin_namespace(&decl.name)
            || matches!(decl.name.as_str(), "Option" | "Result")
            || !(2..=PayloadCase::MAX_CASES).contains(&decl.variants.len())
            || !decl
                .variants
                .iter()
                .any(|v| matches!(v.case_signature, Some(EnumCaseSignature::Unit)))
        {
            self.error_code(module, decl.span, "E_PAYLOAD_ENUM_DECL",
                "a named value enum needs 2–16 unannotated cases, including a unit and an int32 case, and a non-intrinsic name");
        }
        let mut has_value = false;
        for variant in &decl.variants {
            match &variant.case_signature {
                Some(EnumCaseSignature::Unit) => {}
                Some(EnumCaseSignature::Value(ty)) if matches!(&ty.kind,
                    TypeRefKind::Named { module: None, name, args }
                        if name == "int32" && args.is_empty()) => { has_value = true; }
                _ => self.error_code(module, variant.span, "E_PAYLOAD_ENUM_DECL",
                    "use explicit Case() or Case(int32); integral values and other payload types cannot mix here"),
            }
        }
        if !has_value {
            self.error_code(
                module,
                decl.span,
                "E_PAYLOAD_ENUM_DECL",
                "a named value enum needs an exact int32 payload case",
            );
        }
    }

    pub(super) fn reject_payload_context(&mut self, span: Span, message: &str) -> Type {
        self.error_code(self.current_module, span, "E_PAYLOAD_ENUM_CONTEXT", message);
        Type::Error
    }

    /// The existing integral-enum lexical boundary also applies to named
    /// cases. The qualifier is syntax; it is never executed as an operand.
    pub(super) fn enum_qualifier<'a>(
        &self, base: &'a Expr,
    ) -> Option<(usize, &'a str, Option<&'a str>)> {
        let module = self.current_module;
        match &base.kind {
            ExprKind::Ident(name) if !self.is_local(name)
                && self.lookup_global(module, name).is_none()
                && !self.modules[module].aliases.contains_key(name) => Some((module, name, None)),
            ExprKind::Field { base: qualifier, name } => {
                let ExprKind::Ident(alias) = &qualifier.kind else { return None };
                if self.is_local(alias) {
                    return None;
                }
                let owner = *self.modules[module].aliases.get(alias)?;
                if self.lookup_global(owner, name).is_some() {
                    return None;
                }
                Some((owner, name, Some(alias)))
            }
            _ => None,
        }
    }

    pub(super) fn check_payload_import(
        &mut self, module: usize, owner: usize, alias: &str, is_pub: bool, span: Span,
    ) -> bool {
        let message = if owner != module && !is_pub {
            "named payload enum is private to its defining module"
        } else if !self.modules[module].source_file_aliases.contains(alias)
            || self.payload_non_file_modules.contains(&module)
            || self.payload_non_file_modules.contains(&owner)
        {
            "imported named payload enums require a direct project source-file import, not a package or an unproven alias"
        } else {
            return true;
        };
        self.error_code(module, span, "E_PAYLOAD_ENUM_CONTEXT", message);
        false
    }

    /// None is not a named enum qualifier; Err already has its diagnostic.
    pub(super) fn resolve_payload_case(
        &mut self, callee: &Expr,
    ) -> Option<Result<PayloadCase, ()>> {
        let ExprKind::Field { base, name } = &callee.kind else { return None };
        let (owner, type_name, alias) = self.enum_qualifier(base)?;
        let key = format!("m{owner}::{type_name}");
        let def = self.enums.get(&key).filter(|def| def.is_payload())?;
        let is_pub = def.is_pub;
        if let Some(alias) = alias {
            if !self.check_payload_import(self.current_module, owner, alias, is_pub, callee.span) {
                return Some(Err(()));
            }
        }
        let case = self.enums[&key].variants.iter().enumerate()
            .find(|(_, variant)| variant.name == *name)
            .and_then(|(ordinal, variant)| PayloadCase::new(
                owner, &key, ordinal, matches!(variant.case_signature, Some(EnumCaseSignature::Value(_))),
            ));
        Some(case.ok_or_else(|| self.error_code(
            self.current_module, callee.span, "E_PAYLOAD_ENUM_CASE", "unknown named payload enum case",
        )))
    }

    pub(super) fn check_payload_constructor(
        &mut self,
        call: &Expr,
        callee: &Expr,
        args: &[Expr],
    ) -> Option<Type> {
        let module = self.current_module;
        let Ok(case) = self.resolve_payload_case(callee)? else { return Some(Type::Error) };
        if args.len() != usize::from(case.carries_int32()) {
            self.error_code(
                module,
                call.span,
                "E_PAYLOAD_ENUM_CASE",
                "wrong number of arguments for the checked enum case",
            );
            return Some(Type::Error);
        }
        if let [payload] = args {
            let ty = self.check_expr(payload, None);
            let int32 = Type::Int(IntTy::I32);
            if matches!(ty, Type::LitInt(_)) {
                if self.coerce(payload, ty, &int32).is_error() {
                    return Some(Type::Error);
                }
            } else if ty != int32 {
                if !ty.is_error() {
                    self.error_code(
                        module,
                        payload.span,
                        "E_PAYLOAD_ENUM_VALUE",
                        "a named payload case requires an exact int32 value",
                    );
                }
                return Some(Type::Error);
            }
        }
        let ty = Type::PayloadEnum(case.enum_key().to_owned());
        self.set_res(call.id, Res::PayloadConstructor(case));
        Some(ty)
    }

    pub(super) fn has_payload_arguments(&self, args: &[Expr]) -> bool {
        args.iter().any(|a| {
            self.types
                .get(a.id as usize)
                .is_some_and(Type::contains_payload_enum)
        })
    }

    pub(super) fn is_private_payload_call(&self, id: ExprId) -> bool {
        let Some(Res::Fn { module, name, .. }) = self.resolutions.get(id as usize) else {
            return false;
        };
        *module == self.current_module
            && self
                .functions
                .get(&format!("m{module}::{name}"))
                .is_some_and(has_private_signature)
    }

    pub(super) fn check_payload_signatures(&mut self) {
        let invalid: Vec<_> = self
            .functions
            .values()
            .chain(self.interfaces.values().flat_map(|i| &i.methods))
            .filter(|f| {
                (f.ret.contains_payload_enum()
                    || f.params.iter().any(|(_, ty)| ty.contains_payload_enum()))
                    && !has_private_signature(f)
            })
            .map(|f| (f.module, f.span))
            .collect();
        for (module, span) in invalid {
            self.error_code(module, span, "E_PAYLOAD_ENUM_CONTEXT",
                "named payload enum signatures require a same-module private synchronous free function");
        }
    }
}
