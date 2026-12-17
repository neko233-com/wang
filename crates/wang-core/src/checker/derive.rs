//! Deterministic, static built-in method generation. Generated methods are
//! ordinary Wang AST, not runtime reflection, source text, or host calls.
use super::ModuleUnit;
use crate::{
    ast::{AnnoArg, AnnoValue, Annotation, BinOp, Block, Expr, ExprKind, FnDecl, Item,
        Param, ParamMode, Stmt, StrSeg, StructDecl, TypeRef, TypeRefKind},
    source::{Diagnostic, Span},
    types::Type,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const MAX_GENERATED: usize = 128;
const MAX_FIELDS: usize = 32;
const CONTEXT: &str = "E_DERIVE_CONTEXT";
const ARGUMENT: &str = "E_DERIVE_ARGUMENT";
const COLLISION: &str = "E_DERIVE_COLLISION";
const FIELD: &str = "E_DERIVE_FIELD";

/// Checked-snapshot provenance, keyed like the ordinary method registry.
/// It is intentionally not a serialized ID, reflection annotation, or a
/// source location at which an editor may insert/replace a declared name.
#[derive(Clone, Debug)]
pub(super) struct Origin {
    pub(super) module: usize,
    pub(super) annotation: Span,
    pub(super) generated: bool,
}

#[derive(Clone, Copy)]
enum Kind { Equals, Text, Json }

impl Kind {
    fn method(self) -> &'static str {
        match self { Self::Equals => "Equals", Self::Text | Self::Json => "ToString" }
    }

    fn result(self) -> &'static str {
        match self { Self::Equals => "bool", Self::Text | Self::Json => "string" }
    }
}

fn is_derive(annotation: &Annotation) -> bool { matches!(annotation.name.as_str(), "Equals" | "ToString") }

fn any(attrs: &[Annotation]) -> bool { attrs.iter().any(is_derive) }

pub(super) fn present(modules: &[ModuleUnit]) -> bool {
    modules.iter().flat_map(|module| &module.ast.items).any(|item| match item {
        Item::Struct(item) => any(&item.annotations) || item.methods.iter().any(|m| any(&m.annotations))
            || item.fields.iter().any(|f| any(&f.annotations)),
        Item::Interface(item) => any(&item.annotations) || item.methods.iter().any(|m| any(&m.annotations)),
        Item::Fn(item) => any(&item.annotations),
        Item::Global(item) => any(&item.annotations),
        Item::Enum(item) => any(&item.annotations),
        Item::Import(_) => false,
    })
}

fn arg(annotation: &Annotation) -> Option<Kind> {
    match (annotation.name.as_str(), annotation.args.as_slice()) {
        ("Equals", []) => Some(Kind::Equals),
        ("ToString", [AnnoArg::Named(key, AnnoValue::Str(mode))]) if key == "type" => match mode.as_str() {
            "text" => Some(Kind::Text),
            "json" => Some(Kind::Json),
            _ => None,
        },
        _ => None,
    }
}

fn plain_name(ty: &TypeRef) -> Option<&str> {
    match &ty.kind {
        TypeRefKind::Named { module: None, name, args } if args.is_empty() => Some(name),
        _ => None,
    }
}

fn literal_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 96
        && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn scalar_fields(decl: &StructDecl) -> bool {
    let mut names = BTreeSet::new();
    !decl.fields.is_empty() && decl.fields.len() <= MAX_FIELDS && decl.fields.iter().all(|field|
        literal_name(&field.name) && names.insert(field.name.as_str())
        && plain_name(&field.ty).and_then(Type::from_name)
            .is_some_and(|ty| matches!(ty, Type::Bool | Type::Int(_) | Type::UInt(_))))
}

fn same_signature(method: &FnDecl, decl: &StructDecl, kind: Kind) -> bool {
    // Wang has no type aliases here; a plain builtin name resolves before
    // local nominals, and this non-generic local nominal name is exact.
    // A qualified foreign name is never guessed to be the same receiver.
    method.is_pub && !method.is_async && method.body.is_some() && method.dll.is_none()
        && method.type_params.is_empty() && method.type_bounds.is_empty()
        && method.ret.as_ref().and_then(plain_name).and_then(Type::from_name) == Type::from_name(kind.result())
        && match (kind, method.params.as_slice()) {
            (Kind::Equals, [other]) => other.mode == ParamMode::Borrow
                && plain_name(&other.ty) == Some(decl.name.as_str()),
            (Kind::Text | Kind::Json, []) => true,
            _ => false,
        }
}

fn expression(kind: ExprKind, span: Span) -> Expr { Expr { id: 0, kind, span } }

fn read_field(receiver: &str, field: &str, span: Span) -> Expr {
    expression(ExprKind::Field {
        base: Box::new(expression(ExprKind::Ident(receiver.into()), span)), name: field.into(),
    }, span)
}

fn binary(op: BinOp, left: Expr, right: Expr, span: Span) -> Expr {
    expression(ExprKind::Binary { op, left: Box::new(left), right: Box::new(right) }, span)
}

fn generate(decl: &StructDecl, kind: Kind, span: Span) -> FnDecl {
    let mut params = Vec::new();
    let value = match kind {
        Kind::Equals => {
            params.push(Param {
                name: "other".into(), ty: TypeRef::named(&decl.name, span), span, mode: ParamMode::Borrow,
            });
            let mut equal = decl.fields.iter().map(|field| binary(
                BinOp::Eq, read_field("self", &field.name, span), read_field("other", &field.name, span), span,
            ));
            let head = equal.next().expect("nonempty bounded scalar fields");
            equal.fold(head, |both, next| binary(BinOp::And, both, next, span))
        }
        Kind::Text | Kind::Json => {
            let json = matches!(kind, Kind::Json);
            let mut parts = vec![StrSeg::Text(if json { "{".into() } else { format!("{}(", decl.name) })];
            for (index, field) in decl.fields.iter().enumerate() {
                let separator = if index == 0 { "" } else if json { "," } else { ", " };
                // The permitted key alphabet needs no JSON escaping.
                let key = if json { format!("{separator}\"{}\":", field.name) }
                    else { format!("{separator}{}=", field.name) };
                parts.push(StrSeg::Text(key));
                parts.push(StrSeg::Expr(read_field("self", &field.name, span)));
            }
            parts.push(StrSeg::Text(if json { "}".into() } else { ")".into() }));
            expression(ExprKind::Str(parts), span)
        }
    };
    FnDecl {
        name: kind.method().into(), is_pub: true, is_async: false, type_params: Vec::new(),
        type_bounds: Vec::new(), annotations: Vec::new(), params, ret: Some(TypeRef::named(kind.result(), span)),
        body: Some(Block { stmts: vec![Stmt::Return { value: Some(value), span }], span }),
        dll: None, span,
    }
}

fn reject_other(
    attrs: &[Annotation], source: &Arc<crate::source::SourceFile>, diagnostics: &mut Vec<Diagnostic>,
) {
    for attr in attrs.iter().filter(|attr| is_derive(attr)) {
        diagnostics.push(Diagnostic::error_code(Some(source.clone()), attr.span, CONTEXT,
            "this built-in derive is only supported on a concrete local source class"));
    }
}

pub(super) fn expand(
    modules: &mut [ModuleUnit], entry: usize, filesystem_source: bool,
) -> Result<BTreeMap<String, Origin>, Vec<Diagnostic>> {
    let root = modules.get(entry).map(|module| module.package_root.clone());
    let mut origins = BTreeMap::new();
    let mut diagnostics = Vec::new();
    for module in modules {
        let source = &module.source;
        let local = filesystem_source && root.as_ref() == Some(&module.package_root)
            && source.path.is_absolute() && source.path.starts_with(&module.package_root)
            && source.path.extension().is_some_and(|ext| ext == "wang");
        for item in &mut module.ast.items {
            let decl = match item {
                Item::Struct(decl) => decl,
                Item::Fn(item) => { reject_other(&item.annotations, source, &mut diagnostics); continue; }
                Item::Global(item) => { reject_other(&item.annotations, source, &mut diagnostics); continue; }
                Item::Enum(item) => { reject_other(&item.annotations, source, &mut diagnostics); continue; }
                Item::Interface(item) => {
                    reject_other(&item.annotations, source, &mut diagnostics);
                    for method in &item.methods { reject_other(&method.annotations, source, &mut diagnostics); }
                    continue;
                }
                Item::Import(_) => continue,
            };
            for field in &decl.fields { reject_other(&field.annotations, source, &mut diagnostics); }
            for method in &decl.methods { reject_other(&method.annotations, source, &mut diagnostics); }
            let mut pending = BTreeMap::new();
            let error = |span, code, message| Diagnostic::error_code(Some(source.clone()), span, code, message);
            let mut bad = false;
            for attr in decl.annotations.iter().filter(|attr| is_derive(attr)) {
                let Some(kind) = arg(attr) else {
                    diagnostics.push(error(attr.span, ARGUMENT, "use @Equals or @ToString(type = text|json)"));
                    bad = true;
                    continue;
                };
                if pending.insert(kind.method(), (kind, attr.span)).is_some() {
                    diagnostics.push(error(attr.span, COLLISION, "two derives would generate the same method"));
                    bad = true;
                }
            }
            if bad || pending.is_empty() { continue; }
            if !local || decl.is_value || !decl.type_params.is_empty() || !decl.implements.is_empty()
                || !literal_name(&decl.name) || Type::from_name(&decl.name).is_some()
            {
                let (_, span) = *pending.values().next().expect("nonempty derive set");
                diagnostics.push(error(span, CONTEXT,
                    "built-in derives currently require a concrete local source class without interfaces"));
                continue;
            }
            for (name, (kind, annotation)) in pending {
                let key = format!("m{}::{}::{name}", module.id, decl.name);
                if origins.len() == MAX_GENERATED || origins.contains_key(&key) {
                    diagnostics.push(error(annotation, COLLISION, "duplicate or excessive derive request"));
                    continue;
                }
                let mut handwritten = decl.methods.iter().filter(|method| method.name == name);
                if let Some(method) = handwritten.next() {
                    if handwritten.next().is_some() || !same_signature(method, decl, kind) {
                        diagnostics.push(error(method.span, COLLISION,
                            "handwritten method does not match the requested derive signature"));
                    } else {
                        origins.insert(key, Origin { module: module.id, annotation, generated: false });
                    }
                    // A matching handwritten member wins without a field
                    // check or generating even a provisional method body.
                    continue;
                }
                if decl.fields.iter().any(|field| field.name == name) {
                    diagnostics.push(error(annotation, COLLISION, "derived method name is already a field"));
                    continue;
                }
                if !scalar_fields(decl) {
                    diagnostics.push(error(annotation, FIELD,
                        "generated methods require 1 to 32 direct bool or integer fields"));
                    continue;
                }
                let method = generate(decl, kind, annotation);
                origins.insert(key, Origin { module: module.id, annotation, generated: true });
                decl.methods.push(method);
            }
        }
    }
    if diagnostics.is_empty() { Ok(origins) } else { Err(diagnostics) }
}
