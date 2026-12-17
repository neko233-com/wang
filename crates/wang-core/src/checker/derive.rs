//! Deterministic, static built-in method generation. Generated methods are
//! ordinary Wang AST, not runtime reflection, source text, or host calls.
use super::{derive_selector::DeriveSelector, ModuleUnit};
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
enum Kind { Equals, Text, Json, Default, CustomText }

impl Kind {
    fn method(self) -> &'static str {
        match self { Self::Equals => "Equals", Self::Text | Self::Json | Self::CustomText => "ToString", Self::Default => "Default" }
    }

    fn result(self) -> &'static str {
        match self { Self::Equals => "bool", Self::Text | Self::Json | Self::CustomText => "string", Self::Default => unreachable!("nominal factory") }
    }
}

fn is_derive(annotation: &Annotation) -> bool { matches!(annotation.name.as_str(), "Equals" | "ToString" | "DeriveText") }

fn class_derive(annotation: &Annotation) -> bool { is_derive(annotation) || annotation.name == "Default" }

pub(super) fn factory_name(class: &str) -> String { format!("#default${class}") }

fn any(attrs: &[Annotation]) -> bool { attrs.iter().any(is_derive) }

pub(super) fn present(modules: &[ModuleUnit]) -> bool {
    modules.iter().flat_map(|module| &module.ast.items).any(|item| match item {
        Item::Struct(item) => !item.associated.is_empty() || item.annotations.iter().any(class_derive)
            || item.methods.iter().any(|m| any(&m.annotations))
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
        ("Default", []) => Some(Kind::Default),
        ("DeriveText", []) => Some(Kind::CustomText),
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

fn supported_fields(decl: &StructDecl, kind: Kind) -> bool {
    let mut names = BTreeSet::new();
    !decl.fields.is_empty() && decl.fields.len() <= MAX_FIELDS && decl.fields.iter().all(|field|
        literal_name(&field.name) && names.insert(field.name.as_str())
        && plain_name(&field.ty).and_then(Type::from_name).is_some_and(|ty| match ty {
            Type::Bool | Type::Int(_) | Type::UInt(_) => true,
            // Text uses ordinary borrowed interpolation. JSON would need
            // a checked scalar quote operation, not raw interpolation.
            Type::Str => matches!(kind, Kind::Equals | Kind::Text) && field.readonly,
            _ => false,
        }))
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
            (Kind::Text | Kind::Json | Kind::CustomText, []) => true,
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

fn generate(decl: &StructDecl, kind: Kind, span: Span, fields: &[&crate::ast::FieldDecl]) -> FnDecl {
    let mut params = Vec::new();
    let value = match kind {
        Kind::Default => unreachable!("separate factory generation"),
        Kind::Equals => {
            params.push(Param {
                name: "other".into(), ty: TypeRef::named(&decl.name, span), span, mode: ParamMode::Borrow,
            });
            let mut equal = fields.iter().map(|field| binary(
                BinOp::Eq, read_field("self", &field.name, span), read_field("other", &field.name, span), span,
            ));
            let head = equal.next().expect("nonempty bounded scalar fields");
            equal.fold(head, |both, next| binary(BinOp::And, both, next, span))
        }
        Kind::Text | Kind::Json | Kind::CustomText => {
            let json = matches!(kind, Kind::Json);
            let mut parts = vec![StrSeg::Text(if json { "{".into() } else { format!("{}(", decl.name) })];
            for (index, field) in fields.iter().enumerate() {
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

fn default_field(field: &crate::ast::FieldDecl, span: Span) -> Option<Expr> {
    let ty = plain_name(&field.ty).and_then(Type::from_name)?;
    let mut attrs = field.annotations.iter()
        .filter(|attr| attr.name == crate::ast::HOT_FIELD_DEFAULT_ANNOTATION);
    let value = match attrs.next() {
        None => None,
        Some(attr) => {
            if attrs.next().is_some() { return None; }
            Some(match attr.args.as_slice() {
                [AnnoArg::Pos(value)] => value,
                [AnnoArg::Named(key, value)] if key == "value" => value,
                _ => return None,
            })
        }
    };
    let kind = match (ty, value) {
        (Type::Bool, None) => ExprKind::Bool(false),
        (Type::Bool, Some(AnnoValue::Bool(value))) => ExprKind::Bool(*value),
        (Type::Int(_) | Type::UInt(_), None) => ExprKind::Int(0),
        (Type::Int(width), Some(AnnoValue::Int(value))) if width.wrap(*value) == *value => ExprKind::Int(*value),
        (Type::UInt(width), Some(AnnoValue::Int(value))) if *value >= 0 && (*value as u64) <= width.max() => ExprKind::Int(*value),
        _ => return None,
    };
    Some(expression(kind, span))
}

fn generate_factory(decl: &StructDecl, span: Span) -> Option<FnDecl> {
    if !supported_fields(decl, Kind::Default) { return None; }
    let fields = decl.fields.iter().map(|field| Some((field.name.clone(), default_field(field, span)?)))
        .collect::<Option<Vec<_>>>()?;
    let value = expression(ExprKind::StructLit {
        module: None, name: decl.name.clone(), type_args: Vec::new(), fields,
    }, span);
    Some(FnDecl {
        name: "Default".into(), is_pub: true, is_async: false, type_params: Vec::new(),
        type_bounds: Vec::new(), annotations: Vec::new(), params: Vec::new(),
        ret: Some(TypeRef::named(&decl.name, span)),
        body: Some(Block { stmts: vec![Stmt::Return { value: Some(value), span }], span }),
        dll: None, span,
    })
}

fn matches_factory(method: &FnDecl, name: &str) -> bool {
    method.name == "Default" && method.is_pub && !method.is_async && method.dll.is_none()
        && method.body.is_some() && method.type_params.is_empty() && method.type_bounds.is_empty()
        && method.annotations.is_empty() && method.params.is_empty()
        && method.ret.as_ref().and_then(plain_name) == Some(name)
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
    selector: Option<&DeriveSelector>,
) -> Result<BTreeMap<String, Origin>, Vec<Diagnostic>> {
    let root = modules.get(entry).map(|module| module.package_root.clone());
    let mut origins = BTreeMap::new();
    let mut diagnostics = Vec::new();
    let mut selector_used = false;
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
            for attr in decl.annotations.iter().filter(|attr| class_derive(attr)) {
                let Some(kind) = arg(attr) else {
                    diagnostics.push(error(attr.span, ARGUMENT, "use @Default, @Equals, @ToString(type = text|json) or @DeriveText"));
                    bad = true;
                    continue;
                };
                if matches!(kind, Kind::CustomText) {
                    if selector.is_none() || module.id != entry {
                        diagnostics.push(error(attr.span, CONTEXT,
                            "@DeriveText requires an explicitly pinned native selector on the entry source"));
                        bad = true;
                        continue;
                    }
                    selector_used = true;
                }
                if pending.insert(kind.method(), (kind, attr.span)).is_some() {
                    diagnostics.push(error(attr.span, COLLISION, "two derives would generate the same method"));
                    bad = true;
                }
            }
            if !decl.associated.is_empty() && !pending.contains_key("Default") {
                diagnostics.push(error(decl.associated[0].span, CONTEXT,
                    "static fn Default requires an annotated local class"));
                continue;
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
                if matches!(kind, Kind::Default) {
                    if decl.methods.iter().any(|method| method.name == name)
                        || decl.fields.iter().any(|field| field.name == name)
                    {
                        diagnostics.push(error(annotation, COLLISION, "Default conflicts with an instance member"));
                        continue;
                    }
                    let generated = match decl.associated.as_slice() {
                        [] => {
                            let Some(factory) = generate_factory(decl, annotation) else {
                                diagnostics.push(error(annotation, FIELD,
                                    "generated Default requires direct bool/integer fields and exact scalar defaults"));
                                continue;
                            };
                            decl.associated.push(factory);
                            true
                        }
                        [method] if matches_factory(method, &decl.name) => false,
                        [first, ..] => {
                            diagnostics.push(error(first.span, COLLISION,
                                "expected one static fn Default() returning the exact class"));
                            continue;
                        }
                    };
                    origins.insert(key, Origin { module: module.id, annotation, generated });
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
                if !supported_fields(decl, kind) {
                    let fields = if matches!(kind, Kind::Equals) {
                        "generated Equals requires 1 to 32 direct bool, integer or readonly string fields"
                    } else if matches!(kind, Kind::Text) {
                        "generated ToString(type = text) requires 1 to 32 direct bool, integer or readonly string fields"
                    } else {
                        "generated methods require 1 to 32 direct bool or integer fields"
                    };
                    diagnostics.push(error(annotation, FIELD, fields));
                    continue;
                }
                let fields: Vec<_> = decl.fields.iter().filter(|field| {
                    !matches!(kind, Kind::CustomText) || selector.is_some_and(|selector|
                        plain_name(&field.ty).and_then(Type::from_name).is_some_and(|ty| selector.admits(ty)))
                }).collect();
                if fields.is_empty() {
                    diagnostics.push(error(annotation, FIELD, "the pinned selector selected no scalar fields"));
                    continue;
                }
                let method = generate(decl, kind, annotation, &fields);
                origins.insert(key, Origin { module: module.id, annotation, generated: true });
                decl.methods.push(method);
            }
        }
    }
    if selector.is_some() && !selector_used && diagnostics.is_empty() {
        diagnostics.push(Diagnostic::error_code(None, Span::default(), CONTEXT,
            "the entry source has no @DeriveText request for the pinned selector"));
    }
    if diagnostics.is_empty() { Ok(origins) } else { Err(diagnostics) }
}
