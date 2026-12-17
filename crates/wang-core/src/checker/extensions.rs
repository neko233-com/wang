//! Extension packages are checked source, not code executed inside the compiler.
use super::*;
use crate::lexer::{lex, TokenKind};

pub(super) struct Candidate {
    key: String,
    direct_only: bool,
}

fn identifier(name: &str) -> bool {
    let (tokens, errors) = lex(SourceFile::new("<extension>", name));
    errors.is_empty()
        && matches!(tokens.first().map(|t| &t.kind), Some(TokenKind::Ident(id)) if id == name)
}

fn method_name(decl: &FnDecl, annotation: &Annotation) -> Result<String, &'static str> {
    if !decl.is_pub || decl.is_async || decl.is_extern() || !decl.type_params.is_empty() {
        return Err("@Extension requires a public, synchronous, non-generic Wang function");
    }
    if decl.params.is_empty() {
        return Err("@Extension requires a receiver as the first parameter");
    }
    match annotation.args.as_slice() {
        [] => Ok(decl.name.clone()),
        [AnnoArg::Pos(AnnoValue::Str(alias))] if identifier(alias) => Ok(alias.clone()),
        _ => Err("expected @Extension or @Extension(\"MethodName\") with a valid identifier"),
    }
}

impl Checker {
    fn reject_extension(&mut self, module: usize, annotations: &[Annotation]) {
        for a in annotations.iter().filter(|a| a.name == crate::ast::EXTENSION_ANNOTATION) {
            self.error_code(module, a.span, "E_EXTENSION_DECL",
                "@Extension is only valid on a module-level function");
        }
    }

    pub(super) fn index_extensions(&mut self, module: usize, item: &Item) {
        match item {
            Item::Fn(decl) => {
                if decl.annotations.iter().any(|a| a.name == super::specialization::MARKER) {
                    return;
                }
                if decl.params.iter().any(|p| p.mode != ParamMode::Borrow) {
                    // Extension dispatch cannot erase explicit ownership modes.
                    // The signature checker diagnoses an explicit marker.
                    return;
                }
                let mut markers = decl.annotations.iter().filter(|a| a.name == crate::ast::EXTENSION_ANNOTATION);
                let marker = markers.next();
                if let Some(duplicate) = markers.next() {
                    self.error_code(module, duplicate.span, "E_EXTENSION_DECL", "duplicate @Extension");
                    return;
                }
                let method = match marker {
                    Some(a) => match method_name(decl, a) {
                        Ok(name) => name,
                        Err(message) => {
                            self.error_code(module, a.span, "E_EXTENSION_DECL", message);
                            return;
                        }
                    },
                    None if decl.params.is_empty() => return,
                    None => decl.name.clone(),
                };
                self.extensions.entry(method).or_default().push(Candidate {
                    key: format!("m{module}::{}", decl.name),
                    direct_only: marker.is_some(),
                });
            }
            Item::Struct(s) => {
                self.reject_extension(module, &s.annotations);
                for field in &s.fields { self.reject_extension(module, &field.annotations); }
                for method in &s.methods { self.reject_extension(module, &method.annotations); }
            }
            Item::Interface(i) => {
                self.reject_extension(module, &i.annotations);
                for method in &i.methods { self.reject_extension(module, &method.annotations); }
            }
            Item::Global(g) => self.reject_extension(module, &g.annotations),
            Item::Enum(e) => self.reject_extension(module, &e.annotations),
            Item::Import(_) => {}
        }
    }

    pub(super) fn extension_target(&self, recv: &Type, name: &str) -> Result<Option<FnDef>, String> {
        let module = self.current_module;
        let aliases = &self.modules[module].aliases;
        let mut local = Vec::new();
        let mut imported = Vec::new();
        for entry in self.extensions.get(name).into_iter().flatten() {
            let Some(f) = self.functions.get(&entry.key) else { continue };
            let Some((_, receiver)) = f.params.first() else { continue };
            if !assignable(recv, receiver) { continue; }
            if f.module == module {
                local.push(f);
            } else if f.is_pub && (!entry.direct_only || aliases.values().any(|&id| id == f.module)) {
                imported.push(f);
            }
        }
        let candidates = if local.is_empty() { imported } else { local };
        match candidates.as_slice() {
            [] => Ok(None),
            [f] => Ok(Some((**f).clone())),
            _ => {
                let mut choices: Vec<_> = candidates.iter().map(|f| {
                    if f.module == module { return f.name.clone(); }
                    aliases.iter().filter(|(_, id)| **id == f.module)
                        .map(|(alias, _)| format!("{alias}.{}", f.name))
                        .min().unwrap_or_else(|| f.key.clone())
                }).collect();
                choices.sort();
                Err(format!("ambiguous extension method `{name}` for type `{recv}`: multiple candidates: {}",
                    choices.join(", ")))
            }
        }
    }
}
