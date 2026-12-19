//! Read-only, single-buffer editor services. No loading, build hooks or evaluation.
use crate::{
    ast::*,
    lexer::{self, StrPart, TokenKind as K},
    parser, SourceFile, Span, Type,
};
use serde::Serialize;

pub mod refactor;
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: &'static str,
    /// Declaration first, then uses; absolute UTF-16 code units.
    pub offsets: Vec<usize>,
    #[serde(skip)]
    ty: Option<String>,
    #[serde(skip)]
    match_payload: bool,
}

#[derive(Default, Serialize)]
pub struct Index {
    pub symbols: Vec<Symbol>,
    #[serde(skip)]
    names: HashSet<String>,
    #[serde(skip)]
    surrogate_interiors: Vec<usize>,
}

#[derive(Default)]
struct Builder {
    index: Index,
    // Byte positions of tokens, including interpolated expressions.
    tokens: Vec<(usize, String)>,
    // None hides an unresolved pattern name from outer lexical lookup.
    scopes: Vec<HashMap<String, Option<usize>>>,
    // Named types do not occupy the module's value namespace.
    module_types: HashMap<String, usize>,
    local_generic_classes: HashSet<String>,
    type_parameters: Vec<HashMap<String, usize>>,
    import_aliases: HashSet<String>,
    inferred_global_receivers: HashMap<usize, (usize, String)>,
    initializer_item: Option<usize>,
    pattern_locals: HashMap<(u32, u32), String>,
    owner: Option<String>,
}

// Lexical highlighting also works while a document is syntactically incomplete.
pub fn highlights(text: &str) -> Vec<(usize, usize, &'static str)> {
    let file = SourceFile::new("editor.wang", text);
    let (tokens, _) = lexer::lex(file);
    let mut result = vec![];
    let mut last = 0;
    let mut previous = "";
    for t in tokens {
        let (a, b) = (t.span.start as usize, t.span.end as usize);
        let gap = &text[last..a];
        let body = gap.trim();
        if body.starts_with("//") || body.starts_with("/*") {
            let start = last + gap.len() - gap.trim_start().len();
            result.push((start, start + body.len(), "comment"));
        }
        last = b;
        let word = &text[a..b];
        let kind = match t.kind {
            K::Ident(_) if previous == "fn" => "function",
            K::Ident(_) if previous == "@" => "annotation",
            K::Ident(_)
                if matches!(
                    previous,
                    "class" | "interface" | "struct" | "enum" | ":" | "new" | "->"
                ) || Type::from_name(word).is_some() =>
            {
                "type"
            }
            K::Ident(_) if crate::checker::is_builtin_namespace(word) => "namespace",
            K::Ident(_) if text[b..].trim_start().starts_with('(') => "function",
            K::Ident(_) if previous == "." => "field",
            K::Ident(_) => "variable",
            K::Str(_) | K::BytesLit(_) => "string",
            K::Int(_) | K::Float(_) => "number",
            K::True | K::False => "constant",
            K::At => "annotation",
            K::Eof => break,
            _ if word.starts_with(char::is_alphabetic) => "keyword",
            _ => "operator",
        };
        result.push((a, b, kind));
        previous = word;
    }
    result
}

/// Compiler expression IDs are rebased during checking. Source ranges, unlike
/// those IDs, refer to the same binding tokens in the original parsed buffer.
fn checked_pattern_locals(
    file: &std::sync::Arc<SourceFile>,
    module: &ModuleAst,
) -> HashMap<(u32, u32), String> {
    use crate::checker::{check, ModuleUnit, Res};

    if module.items.iter().any(|item| matches!(item, Item::Import(_)))
        || !module.items.iter().any(|item| matches!(item, Item::Enum(e)
            if e.variants.iter().any(|case| case.case_signature.is_some())))
    {
        return HashMap::new();
    }
    let unit = ModuleUnit {
        id: 0,
        path: file.display_path(),
        source: file.clone(),
        ast: module.clone(),
        aliases: HashMap::new(),
        source_file_aliases: HashSet::new(),
        package_root: ".".into(),
        is_dep: false,
    };
    let Ok(project) = check(vec![unit], 0, None) else {
        return HashMap::new();
    };
    project.resolutions.iter().filter_map(|resolution| {
        let Res::PayloadPattern { case, binding: Some((_, span)) } = resolution else {
            return None;
        };
        Some(((span.start, span.end), case.lane().ty()?.to_string()))
    }).collect()
}

impl Index {
    pub fn new(text: &str) -> Result<Self, String> {
        let file = SourceFile::new("editor.wang", text);
        let (module, diagnostics) = parser::parse_file(file.clone());
        if let Some(d) = diagnostics
            .iter()
            .find(|d| d.severity == crate::source::Severity::Error)
        {
            return Err(d.message.clone());
        }
        let mut b = Builder::default();
        b.scopes.push(HashMap::new());
        let mut ranges = vec![(0, text.len())];
        while let Some((start, end)) = ranges.pop() {
            for t in lexer::lex_range(file.clone(), start, end).0 {
                match t.kind {
                    K::Ident(name) => {
                        b.index.names.insert(name.clone());
                        b.tokens.push((t.span.start as usize, name));
                    }
                    K::Str(parts) => {
                        for p in parts {
                            if let StrPart::Expr(_, s) = p {
                                ranges.push((s.start as usize, s.end as usize));
                            }
                        }
                    }
                    _ => (),
                }
            }
        }
        b.tokens.sort_unstable();
        if b.index.names.contains("match") {
            b.pattern_locals = checked_pattern_locals(&file, &module);
        }
        for item in &module.items {
            match item {
                Item::Fn(f) => b.declare(
                    &f.name, "function", f.span, declaration_hint(&f.ret, &[&f.type_params]), None,
                )?,
                Item::Global(g) => b.declare(&g.name, "global", g.span, ty(&g.ty), None)?,
                Item::Struct(c) => {
                    if !c.is_value && !c.type_params.is_empty() {
                        b.local_generic_classes.insert(c.name.clone());
                    }
                    b.declare(&c.name, "class", c.span, Some(c.name.clone()), None)?;
                    for f in &c.fields {
                        b.declare(
                            &f.name,
                            "field",
                            f.span,
                            type_hint(&f.ty, |name| c.type_params.iter().any(|p| p == name)),
                            Some(&c.name),
                        )?;
                    }
                    for m in &c.methods {
                        b.declare(
                            &m.name, "method", m.span,
                            declaration_hint(&m.ret, &[&c.type_params, &m.type_params]),
                            Some(&c.name),
                        )?;
                    }
                }
                Item::Enum(e) => {
                    b.declare(&e.name, "enum", e.span, Some(e.name.clone()), None)?;
                    for v in &e.variants {
                        b.declare(&v.name, "variant", v.span, None, Some(&e.name))?;
                    }
                }
                Item::Interface(i) => {
                    b.declare(&i.name, "interface", i.span, Some(i.name.clone()), None)?;
                    for m in &i.methods {
                        b.declare(&m.name, "method", m.span, ty(&m.ret), Some(&i.name))?;
                    }
                }
                Item::Import(import) => {
                    let alias = match (&import.alias, &import.path) {
                        (Some(alias), _) | (None, ImportPath::Package(alias)) => Some(alias.as_str()),
                        (None, ImportPath::File(path)) => std::path::Path::new(path)
                            .file_stem()
                            .and_then(|stem| stem.to_str()),
                    };
                    b.import_aliases.extend(alias.map(str::to_owned));
                }
            }
        }
        // The checker settles explicit global types and global initializers
        // before checking function bodies, even when a function appears first.
        // Mirror only the locally identifiable constructor case; do not infer
        // through imported types, generic specialization, or arbitrary calls.
        let concrete_classes: HashSet<_> = module.items.iter().filter_map(|item| match item {
            Item::Struct(class) if !class.is_value && class.type_params.is_empty() => {
                Some(class.name.as_str())
            }
            _ => None,
        }).collect();
        for (order, item) in module.items.iter().enumerate() {
            let Item::Global(global) = item else { continue };
            if global.ty.is_some() { continue; }
            let Some(Expr {
                kind: ExprKind::StructLit { module: None, name, type_args, .. }, ..
            }) = global.init.as_ref() else { continue };
            if type_args.is_empty() && concrete_classes.contains(name.as_str()) {
                if let Some(id) = b.scopes[0].get(&global.name).copied().flatten() {
                    b.inferred_global_receivers.insert(id, (order, name.clone()));
                }
            }
        }
        for (order, item) in module.items.iter().enumerate() {
            match item {
                Item::Fn(f) => b.function(f)?,
                Item::Global(g) => {
                    if let Some(t) = &g.ty {
                        b.type_ref(t);
                    }
                    if let Some(e) = &g.init {
                        b.initializer_item = Some(order);
                        b.expr(e);
                        b.initializer_item = None;
                    }
                }
                Item::Interface(interface) => {
                    for method in &interface.methods {
                        // Do not guess what a generic prototype's header means.
                        if !method.type_params.is_empty() {
                            continue;
                        }
                        for param in &method.params {
                            b.type_ref(&param.ty);
                        }
                        if let Some(ret) = &method.ret {
                            b.type_ref(ret);
                        }
                    }
                }
                Item::Struct(c) => {
                    for (name, span) in c.implements.iter().zip(&c.implements_spans) {
                        if name.contains('.') {
                            continue; // A single document cannot follow an import.
                        }
                        if let Some(&id) = b.module_types.get(name) {
                            let symbol = &mut b.index.symbols[id];
                            if symbol.kind == "interface" {
                                symbol.offsets.push(span.start as usize);
                            }
                        }
                    }
                    b.owner = Some(c.name.clone());
                    b.push_type_parameters(&c.name, c.span, &c.type_params)?;
                    for f in &c.fields {
                        b.type_ref(&f.ty);
                    }
                    for f in &c.methods {
                        b.function(f)?;
                    }
                    b.type_parameters.pop();
                    b.owner = None;
                }
                _ => (),
            }
        }
        let offsets = utf16_map_recording(text, |at| b.index.surrogate_interiors.push(at));
        for symbol in &mut b.index.symbols {
            for offset in &mut symbol.offsets {
                *offset = offsets[*offset];
            }
        }
        Ok(b.index)
    }

    pub fn query(&self, at: usize, rename: Option<&str>) -> Result<&Symbol, String> {
        if self.surrogate_interiors.binary_search(&at).is_ok() {
            return Err("UTF-16 offset splits a Unicode scalar".into());
        }
        let symbol = self
            .symbols
            .iter()
            .find(|s| {
                s.offsets
                    .iter()
                    .any(|&p| p <= at && at < p + s.name.encode_utf16().count())
            })
            .ok_or("No resolved Wang symbol here")?;
        if let Some(name) = rename {
            if !matches!(symbol.kind, "local" | "parameter" | "loop") {
                return Err("Only local bindings can be renamed".into());
            }
            if name == "_" && symbol.match_payload {
                return Err("Cannot rename a match payload binding to _: it would discard the payload".into());
            }
            let (tokens, errors) = lexer::lex(SourceFile::new("name", name));
            if !errors.is_empty()
                || tokens.len() != 2
                || !matches!(&tokens[0].kind,K::Ident(n) if n==name)
                || name == "self"
                || Type::from_name(name).is_some()
                || crate::checker::is_builtin_namespace(name)
                || (name != symbol.name && self.names.contains(name))
            {
                return Err("Invalid, reserved or occupied Wang name".into());
            }
        }
        Ok(symbol)
    }
}

pub fn utf16_map(text: &str) -> Vec<usize> {
    utf16_map_recording(text, |_| {})
}

fn utf16_map_recording(text: &str, mut surrogate_interior: impl FnMut(usize)) -> Vec<usize> {
    let mut map = vec![0; text.len() + 1];
    let mut n = 0;
    for (i, c) in text.char_indices() {
        map[i] = n;
        let width = c.len_utf16();
        if width == 2 {
            surrogate_interior(n + 1);
        }
        n += width;
    }
    map[text.len()] = n;
    map
}

fn ty(t: &Option<TypeRef>) -> Option<String> {
    t.as_ref().map(TypeRef::display)
}

fn declaration_hint(t: &Option<TypeRef>, scopes: &[&[String]]) -> Option<String> {
    t.as_ref().and_then(|t| type_hint(t, |name| {
        scopes.iter().any(|params| params.iter().any(|param| param == name))
    }))
}

fn type_hint(t: &TypeRef, is_parameter: impl FnOnce(&str) -> bool) -> Option<String> {
    if let TypeRefKind::Named { module: None, name, .. } = &t.kind {
        if is_parameter(name) {
            // A generic placeholder is not a known nominal receiver.
            return None;
        }
    }
    Some(t.display())
}

fn inline_payload_name(subject: Option<&str>, variant: crate::types::InlineVariant) -> Option<String> {
    use crate::types::{InlineSum, InlineVariant};
    let subject = subject?;
    let layout = match variant {
        InlineVariant::None => return None,
        InlineVariant::Some => {
            let payload = subject.strip_prefix("Option<")?.strip_suffix('>')?.trim();
            let ty = if let Some(rc) = payload.strip_prefix("rc<").or_else(|| payload.strip_prefix("Rc<")) {
                Type::Rc(Box::new(Type::from_name(rc.strip_suffix('>')?.trim())?))
            } else {
                Type::from_name(payload)?
            };
            InlineSum::from_option_type(&ty)?
        }
        InlineVariant::Ok | InlineVariant::Err => {
            let (ok, err) = subject.strip_prefix("Result<")?.strip_suffix('>')?.split_once(',')?;
            InlineSum::from_result_types(&Type::from_name(ok.trim())?, &Type::from_name(err.trim())?)?
        }
    };
    Some(layout.payload_type(variant)?.to_string())
}

impl Builder {
    fn position(&self, span: Span, name: &str) -> Option<usize> {
        let i = self
            .tokens
            .partition_point(|(p, _)| *p < span.start as usize);
        self.tokens[i..]
            .iter()
            .take_while(|(p, _)| *p < span.end as usize)
            .find(|(_, n)| n == name)
            .map(|(p, _)| *p)
    }

    fn declare(
        &mut self,
        name: &str,
        kind: &'static str,
        span: Span,
        ty: Option<String>,
        owner: Option<&str>,
    ) -> Result<(), String> {
        let start = self
            .position(span, name)
            .ok_or_else(|| format!("Missing declaration: {name}"))?;
        let key = owner.map_or_else(|| name.to_owned(), |o| format!("{o}.{name}"));
        let id = self.index.symbols.len();
        let duplicate = if owner.is_none() && matches!(kind, "class" | "enum" | "interface") {
            self.module_types.insert(key, id).is_some()
        } else {
            self.scopes.last_mut().unwrap().insert(key, Some(id)).is_some()
        };
        if duplicate {
            return Err(format!("Ambiguous declaration: {name}"));
        }
        self.index.symbols.push(Symbol {
            name: name.into(),
            kind,
            offsets: vec![start],
            ty,
            match_payload: false,
        });
        Ok(())
    }

    fn declare_match_payload(
        &mut self, name: &str, span: Span, ty: Option<String>,
    ) -> Result<(), String> {
        let id = self.index.symbols.len();
        self.declare(name, "local", span, ty, None)?;
        self.index.symbols[id].match_payload = true;
        Ok(())
    }

    fn reference(&mut self, key: &str, offset: usize) -> Option<String> {
        let id = (*self.scopes.iter().rev().find_map(|scope| scope.get(key))?)?;
        self.reference_symbol(id, offset)
    }

    fn reference_symbol(&mut self, id: usize, offset: usize) -> Option<String> {
        let symbol = &mut self.index.symbols[id];
        symbol.offsets.push(offset);
        symbol.ty.clone().or_else(|| {
            let (declared_at, name) = self.inferred_global_receivers.get(&id)?;
            // Ordinary functions follow completed global type checking. While
            // walking an initializer, the current and later inferred slots
            // are not yet typed. Explicit annotations take precedence above.
            self.initializer_item.is_none_or(|current| *declared_at < current)
                .then(|| name.clone())
        })
    }

    fn has_local_binding(&self, name: &str) -> bool {
        self.scopes[1..].iter().any(|scope| scope.contains_key(name))
    }

    fn enum_qualifier_symbol(&self, name: &str) -> Option<usize> {
        // A local, global or import alias masks an enum qualifier. A module
        // function is a value for a bare identifier/call, not an enum mask.
        if self.import_aliases.contains(name)
            || self.has_local_binding(name)
            || self.scopes[0].get(name).copied().flatten()
                .is_some_and(|id| self.index.symbols[id].kind == "global")
        {
            return None;
        }
        self.module_types.get(name).copied()
            .filter(|&id| self.index.symbols[id].kind == "enum")
    }

    fn push_type_parameters(&mut self, owner: &str, span: Span, params: &[String]) -> Result<(), String> {
        let mut scope = HashMap::with_capacity(params.len());
        if !params.is_empty() {
            let from = self.position(span, owner)
                .ok_or_else(|| format!("Missing generic declaration: {owner}"))? + owner.len();
            let i = self.tokens.partition_point(|(pos, _)| *pos < from);
            // After the declaration name, the parsed angle-bracket header
            // contains exactly these identifiers before any signature/body.
            let header = self.tokens.get(i..i + params.len()).filter(|header| {
                header.iter().zip(params).all(|((pos, token), param)| {
                    *pos < span.end as usize && token == param
                })
            }).ok_or_else(|| format!("Missing type parameter header: {owner}"))?;
            for (at, name) in header {
                scope.insert(name.clone(), self.index.symbols.len());
                self.index.symbols.push(Symbol {
                    name: name.clone(),
                    kind: "type-parameter",
                    offsets: vec![*at],
                    ty: None,
                    match_payload: false,
                });
            }
        }
        self.type_parameters.push(scope);
        Ok(())
    }

    fn type_parameter(&self, name: &str) -> Option<usize> {
        self.type_parameters.iter().rev().find_map(|scope| scope.get(name).copied())
    }

    fn local_type_hint(&self, t: &TypeRef) -> Option<String> {
        type_hint(t, |name| self.type_parameter(name).is_some())
    }

    fn type_ref(&mut self, t: &TypeRef) {
        match &t.kind {
            TypeRefKind::Array(t) | TypeRefKind::FixedArray { element: t, .. } => self.type_ref(t),
            TypeRefKind::Named { module, name, args } => {
                if module.is_none() {
                    if let Some(id) = self.type_parameter(name) {
                        self.index.symbols[id].offsets.push(t.span.start as usize);
                        return;
                    }
                    if let Some(&id) = self.module_types.get(name) {
                        self.index.symbols[id].offsets.push(t.span.start as usize);
                    }
                }
                for a in args {
                    self.type_ref(a);
                }
            }
        }
    }

    fn function(&mut self, f: &FnDecl) -> Result<(), String> {
        self.scopes.push(HashMap::new());
        self.push_type_parameters(&f.name, f.span, &f.type_params)?;
        for p in &f.params {
            self.type_ref(&p.ty);
            self.declare(&p.name, "parameter", p.span, self.local_type_hint(&p.ty), None)?;
        }
        if let Some(t) = &f.ret {
            self.type_ref(t);
        }
        if let Some(body) = &f.body {
            self.block(body)?;
        }
        self.type_parameters.pop();
        self.scopes.pop();
        Ok(())
    }

    fn block(&mut self, b: &Block) -> Result<(), String> {
        self.scopes.push(HashMap::new());
        for stmt in &b.stmts {
            match stmt {
                Stmt::Let {
                    name,
                    ty: t,
                    init,
                    span,
                    ..
                } => {
                    if let Some(t) = t {
                        self.type_ref(t);
                    }
                    let inferred = self.expr(init);
                    let hint = match t {
                        Some(t) => self.local_type_hint(t),
                        None => inferred,
                    };
                    self.declare(name, "local", *span, hint, None)?;
                }
                Stmt::For {
                    var,
                    start,
                    end,
                    body,
                    span,
                } => {
                    self.expr(start);
                    self.expr(end);
                    self.scopes.push(HashMap::new());
                    self.declare(var, "loop", *span, None, None)?;
                    self.block(body)?;
                    self.scopes.pop();
                }
                Stmt::If {
                    cond,
                    then_block,
                    else_block,
                    ..
                } => {
                    self.expr(cond);
                    self.block(then_block)?;
                    if let Some(b) = else_block {
                        self.block(b)?;
                    }
                }
                Stmt::While { cond, body, .. } => {
                    self.expr(cond);
                    self.block(body)?;
                }
                Stmt::Assign { target, value, .. } => {
                    self.expr(target);
                    self.expr(value);
                }
                Stmt::Block(b) => self.block(b)?,
                Stmt::Return { value: Some(e), .. }
                | Stmt::Spawn { call: e, .. }
                | Stmt::Expr(e) => {
                    self.expr(e);
                }
                _ => (),
            }
        }
        self.scopes.pop();
        Ok(())
    }

    /// A named case pattern is spelled like a call, but its argument is not
    /// an expression use. Never link an unproven binding to an outer name.
    fn enter_arm(&mut self, pattern: &MatchPattern, subject: Option<&str>) -> bool {
        match pattern {
            MatchPattern::InlineSum { variant, binding: Some((name, span)) } => {
                self.scopes.push(HashMap::new());
                let payload = inline_payload_name(subject, *variant);
                let _ = self.declare_match_payload(name, *span, payload);
                true
            }
            MatchPattern::Constant(Expr { kind: ExprKind::Call { callee, args }, .. }) => {
                self.expr(callee);
                let [Expr { kind: ExprKind::Ident(name), span, .. }] = args.as_slice() else {
                    return false;
                };
                if name == "_" {
                    return false;
                }
                self.scopes.push(HashMap::new());
                if let Some(ty) = self.pattern_locals.get(&(span.start, span.end)).cloned() {
                    if self.declare_match_payload(name, *span, Some(ty)).is_ok() {
                        return true;
                    }
                }
                self.scopes.last_mut().unwrap().insert(name.clone(), None);
                true
            }
            _ => {
                pattern.visit(&mut |e| { self.expr(e); });
                false
            }
        }
    }

    fn expr(&mut self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Ident(s) if s == "self" => return self.owner.clone(),
            ExprKind::Ident(s) => return self.reference(s, e.span.start as usize),
            ExprKind::Str(parts) => {
                for part in parts {
                    if let StrSeg::Expr(e) = part {
                        self.expr(e);
                    }
                }
            }
            ExprKind::Call { callee, args } => {
                for arg in args {
                    self.expr(arg);
                }
                if let ExprKind::Ident(name) = &callee.kind {
                    // A bare call follows the checker's module-function lookup,
                    // not the lexical lookup used when reading a value.
                    let id = self.scopes[0].get(name).copied().flatten()?;
                    if self.index.symbols[id].kind != "function" {
                        return None;
                    }
                    return self.reference_symbol(id, callee.span.start as usize);
                }
                if let ExprKind::Field { base, .. } = &callee.kind {
                    if let ExprKind::Ident(namespace) = &base.kind {
                        // A direct namespace call is not a read of a same-named
                        // global. Only a lexical binding shadows this call
                        // route; unresolved imports also cannot be linked here.
                        if crate::checker::is_builtin_namespace(namespace)
                            && !self.has_local_binding(namespace)
                        {
                            return None;
                        }
                    }
                }
                return self.expr(callee);
            }
            ExprKind::Field { base, name } => {
                let pos = self.position(
                    Span {
                        start: base.span.end,
                        end: e.span.end,
                    },
                    name,
                )?;
                if let ExprKind::Ident(owner) = &base.kind {
                    if self.import_aliases.contains(owner) && !self.has_local_binding(owner) {
                        return None;
                    }
                    if let Some(id) = self.enum_qualifier_symbol(owner) {
                        self.index.symbols[id].offsets.push(base.span.start as usize);
                        return self.reference(&format!("{owner}.{name}"), pos);
                    }
                }
                let owner = self.expr(base)?;
                // An annotated local retains its instantiated type for inference,
                // but members are declared on the local generic template. Do not
                // erase a qualifier or guess a template from an imported type.
                let member_owner = owner.split_once('<')
                    .filter(|(head, _)| self.local_generic_classes.contains(*head))
                    .map_or(owner.as_str(), |(head, _)| head);
                return self.reference(&format!("{member_owner}.{name}"), pos);
            }
            ExprKind::StructLit {
                module,
                name,
                type_args,
                fields,
            } => {
                let mut start = e.span.start;
                if module.is_none() {
                    let pos = self.position(e.span, name)?;
                    // Constructors name a module type, never a lexical value.
                    // Keep a same-spelling local's rename off the type token.
                    if let Some(&id) = self.module_types.get(name) {
                        let symbol = &mut self.index.symbols[id];
                        if symbol.kind == "class" {
                            symbol.offsets.push(pos);
                        }
                    }
                    start = (pos + name.len()) as u32;
                }
                if let Some(last) = type_args.last() {
                    // Valid explicit arguments are scalar tokens, not field references.
                    start = start.max(last.span.end);
                }
                for (field, value) in fields {
                    if module.is_none() {
                        if let Some(p) = self.position(
                            Span {
                                start,
                                end: value.span.start,
                            },
                            field,
                        ) {
                            self.reference(&format!("{name}.{field}"), p);
                        }
                    }
                    self.expr(value);
                    start = value.span.end;
                }
                if module.is_none() {
                    return Some(name.clone());
                }
            }
            ExprKind::Cast { expr, ty } => {
                self.expr(expr);
                self.type_ref(ty);
                return self.local_type_hint(ty);
            }
            ExprKind::Await(expr) => return self.expr(expr),
            ExprKind::Match { subject, arms } => {
                let subject_ty = self.expr(subject);
                let mut result = None;
                let mut arms_agree = true;
                for (index, arm) in arms.iter().enumerate() {
                    let scoped = self.enter_arm(&arm.pattern, subject_ty.as_deref());
                    if let Some(guard) = &arm.guard { self.expr(guard); }
                    let ty = self.expr(&arm.result);
                    if scoped { self.scopes.pop(); }
                    if index == 0 {
                        result = ty;
                    } else if ty != result {
                        arms_agree = false;
                    }
                }
                // The checker may widen differing arm types to an interface.
                // Only expose a receiver here if every arm proves the same type.
                return if arms_agree { result } else { None };
            }
            ExprKind::Unary { expr, .. } => {
                self.expr(expr);
            }
            ExprKind::Index {
                base: left,
                index: right,
            }
            | ExprKind::Binary { left, right, .. }
            | ExprKind::Range {
                start: left,
                end: right,
            } => {
                self.expr(left);
                self.expr(right);
            }
            ExprKind::Array(items) => {
                for item in items {
                    self.expr(item);
                }
            }
            _ => (),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn editor_fixture_buffer(source: &str) -> String {
        // Repo Wang files are stored LF; an editor can supply BOM/CRLF.
        format!("\u{feff}{}", source.replace('\n', "\r\n"))
    }

    #[test]
    fn local_interface_headers_report_exact_utf16_type_occurrences() {
        let text = editor_fixture_buffer(include_str!(
            "../../../tests/fixtures/editor-interface-local/Main.wang"
        ));
        crate::driver::build_sources("main.wang", &[("main.wang".into(), text.clone())])
            .expect("the local interface declarations and class satisfy the checker");
        let idx = Index::new(&text).unwrap();
        for (name, total) in [("Ticket", 6), ("Reader", 3)] {
            let expected = occurrences(&text, name);
            assert_eq!(expected.len(), total);
            for offset in &expected {
                let hit = idx.query(*offset, None).unwrap();
                assert_eq!((hit.name.as_str(), hit.kind), (name, "interface"));
                assert_eq!(hit.offsets, expected);
                assert!(idx.query(*offset, Some("Renamed")).is_err());
            }
            // Claims depend on original UTF-16 units, not UTF-8 byte offsets.
            assert_ne!(text.find(name).unwrap(), expected[0]);
        }
        let prototype = occurrences(&text, "prototype")[0];
        assert!(idx.query(prototype, None).is_err());
        assert!(idx.query(prototype, Some("Renamed")).is_err());
        let amount = occurrences(&text, "amount");
        assert_eq!(idx.query(amount[1], Some("total")).unwrap().offsets, amount);
    }

    #[test]
    fn interface_headers_do_not_guess_qualified_types_in_same_named_locals() {
        let text = editor_fixture_buffer(include_str!(
            "../../../tests/fixtures/editor-interface-qualified/Main.wang"
        ));
        let external = include_str!("../../../tests/fixtures/editor-interface-qualified/External.wang");
        crate::driver::build_sources("main.wang", &[
            ("main.wang".into(), text.clone()),
            ("External.wang".into(), external.into()),
        ]).expect("both qualified references are valid and resolve in the imported module");
        let idx = Index::new(&text).unwrap();
        for name in ["Reader", "Receipt"] {
            let expected = occurrences(&text, name);
            assert_eq!(idx.query(expected[0], None).unwrap().offsets, [expected[0]]);
            for &position in &expected[1..] {
                assert!(idx.query(position, None).is_err(), "{name} at {position}");
                assert!(idx.query(position, Some("Renamed")).is_err());
            }
        }
        for position in occurrences(&text, "outside") {
            assert!(idx.query(position, None).is_err(), "qualified import alias at {position}");
        }
    }

    #[test]
    fn scoped_rename() {
        let src="// 🐾\nfn f(n: int) { let x = n; if (true) { let x = 2; Io.Println(x); } Io.Println(\"x {x}\"); }";
        let idx = Index::new(src).unwrap();
        let x = src[..src.find("x = n").unwrap()].encode_utf16().count();
        let s = idx.query(x, Some("score")).unwrap();
        assert_eq!(
            s.offsets,
            vec![x, src[..src.rfind("x}").unwrap()].encode_utf16().count()]
        );
        for name in ["n", "fn", "Io", "int", "x y", ""] {
            assert!(idx.query(x, Some(name)).is_err());
        }
        assert!(idx.query(0, None).is_err());
        assert!(Index::new("fn f(){let n = ;}").is_err());
    }

    #[test]
    fn match_subject_pattern_guard_and_result_references() {
        let src = "enum A { Ready = 1 } fn f(a: A, b: bool) -> bool { return match (a) { A.Ready if (b) => b, _ => false }; }";
        let idx = Index::new(src).unwrap();
        let subject = idx.query(src.find("(a)").unwrap() + 1, None).unwrap();
        assert_eq!(subject.offsets.len(), 2);
        let member = idx.query(src.rfind("Ready").unwrap(), None).unwrap();
        assert_eq!(member.offsets.len(), 2);
        let b = idx.query(src.find("(b)").unwrap() + 1, Some("ok")).unwrap();
        assert_eq!(b.offsets.len(), 3);
    }

    fn occurrences(text: &str, word: &str) -> Vec<usize> {
        text.match_indices(word)
            .map(|(start, _)| text[..start].encode_utf16().count())
            .collect()
    }

    #[test]
    fn symbol_query_refuses_split_surrogates_without_shifting_valid_utf16_offsets() {
        let src = "\u{feff}// 汪🐾\r\nfn main() { let 𐐀lane: int32 = 7; Io.Println(𐐀lane); }";
        let idx = Index::new(src).unwrap();
        let expected = occurrences(src, "𐐀lane");
        let len = "𐐀lane".encode_utf16().count();
        let message = "UTF-16 offset splits a Unicode scalar";
        assert_eq!(expected.len(), 2);
        assert_eq!(expected[0], 25, "BOM, BMP, astral pair and CRLF count in the stdin buffer");
        for &at in &expected {
            let symbol = idx.query(at, Some("renamed")).unwrap();
            assert_eq!(symbol.name, "𐐀lane");
            assert_eq!(symbol.offsets, expected);
            assert_eq!(idx.query(at + 1, None).unwrap_err(), message);
            assert_eq!(idx.query(at + 1, Some("renamed")).unwrap_err(), message);
            assert_eq!(idx.query(at + 2, None).unwrap().offsets, expected);
            assert!(idx.query(at + len, None).is_err(), "symbol end remains exclusive");
        }
        let comment = occurrences(src, "🐾")[0];
        assert_eq!(idx.query(comment + 1, None).unwrap_err(), message);
        assert_eq!(idx.query(comment, None).unwrap_err(), "No resolved Wang symbol here");
        assert_eq!(idx.query(src.encode_utf16().count() + 1, None).unwrap_err(), "No resolved Wang symbol here");
    }

    #[test]
    fn named_payload_rename_tracks_guard_and_result_in_utf16() {
        let src = "// 🐾\r\nenum Motion { Idle(), Move(int32) } fn speed(m: Motion) -> int32 { return match (m) { Motion.Move(raw) if (raw > 0) => raw, _ => 0 }; } fn main() {}";
        let index = Index::new(src).unwrap();
        let expected = occurrences(src, "raw");
        for &at in &expected {
            let symbol = index.query(at, Some("velocity")).unwrap();
            assert_eq!(symbol.kind, "local");
            assert_eq!(symbol.ty.as_deref(), Some("int32"));
            assert_eq!(symbol.offsets, expected);
            for bad in ["_", "m", "Move", "fn"] {
                assert!(index.query(at, Some(bad)).is_err());
            }
        }
        let mut renamed = src.encode_utf16().collect::<Vec<_>>();
        for &at in expected.iter().rev() {
            renamed.splice(at..at + 3, "velocity".encode_utf16());
        }
        let after = String::from_utf16(&renamed).unwrap();
        let new_index = Index::new(&after).unwrap();
        assert_eq!(new_index.query(expected[0], None).unwrap().offsets, occurrences(&after, "velocity"));
        assert_eq!(index.query(expected[0], None).unwrap().offsets, expected);
    }

    #[test]
    fn named_payload_same_spelling_in_two_arms_does_not_merge() {
        let src = r#"enum Motion { Idle(), Move(int32) }
            fn report() -> string {
                let motion = Motion.Move(7);
                return match (motion) {
                    Motion.Move(raw) if (raw > 0) => "🐾{raw}",
                    Motion.Move(raw) => "{raw}",
                    Motion.Idle() => "raw"
                };
            }"#;
        let index = Index::new(src).unwrap();
        let raw = occurrences(src, "raw");
        assert_eq!(index.query(raw[1], Some("speed")).unwrap().offsets, raw[..3]);
        assert_eq!(index.query(raw[4], Some("speed")).unwrap().offsets, raw[3..5]);
        assert!(index.query(raw[5], None).is_err());
    }

    #[test]
    fn named_payload_constructor_arguments_and_discard_are_not_bindings() {
        let src = "enum Flag { Idle(), Set(bool) } fn flag(value: bool) -> bool { \
            let state = Flag.Set(value); return match (state) { \
            Flag.Set(_) => value, Flag.Idle() => false }; }";
        let index = Index::new(src).unwrap();
        let args = occurrences(src, "value");
        let arg = index.query(args[1], Some("enabled")).unwrap();
        assert_eq!(arg.kind, "parameter");
        assert_eq!(arg.offsets, args);
        let case = occurrences(src, "Set");
        let variant = index.query(case[2], None).unwrap();
        assert_eq!(variant.kind, "variant");
        assert_eq!(variant.offsets, case);
        assert!(index.query(case[2], Some("Changed")).is_err());
        assert!(index.query(src.find('_').unwrap(), None).is_err());
    }

    #[test]
    fn unproven_named_payload_never_resolves_to_an_outer_symbol() {
        for prefix in ["", "import \"missing.wang\" as unknown; "] {
            let case = if prefix.is_empty() { "Other" } else { "Motion" };
            let src = format!("{prefix}enum Motion {{ Idle(), Move(int32) }} \
                enum Other {{ Idle(), Move(int32) }} var raw: int32 = 0; \
                fn score(m: Motion) -> int32 {{ return match (m) {{ \
                {case}.Move(raw) if (raw > 0) => raw, _ => raw }}; }}");
            let index = Index::new(&src).unwrap();
            let raw = occurrences(&src, "raw");
            assert_eq!(index.query(raw[0], None).unwrap().offsets, [raw[0], raw[4]]);
            for &at in &raw[1..4] {
                assert!(index.query(at, None).is_err());
            }
        }
    }

    #[test]
    fn option_payload_binding_indexes_only_its_arm() {
        let src = "fn f(v: Option<bool>) -> bool { return match (v) { Option.Some(payload) if (payload) => payload, Option.Some(_) => false, Option.None() => false }; }";
        let index = Index::new(src).unwrap();
        let first = src.find("payload").unwrap();
        let binding = index.query(src.rfind("payload").unwrap(), None).unwrap();
        assert_eq!(binding.kind, "local");
        assert_eq!(binding.offsets, src.match_indices("payload").map(|(at, _)| at).collect::<Vec<_>>());
        assert_eq!(binding.offsets[0], first);
    }

    #[test]
    fn match_payload_rename_rejects_discard_without_reserving_ordinary_underscore() {
        let checked = |text: &str| {
            crate::driver::build_sources("main.wang", &[("main.wang".into(), text.into())])
        };
        let bodies = [
            "fn f(v: Option<bool>) -> bool { return match (v) { \
             Option.Some(payload) if (payload) => payload, \
             Option.Some(other) => false, Option.None() => false }; }",
            "fn f(v: Result<uint64, int64>) -> uint64 { return match (v) { \
             Result.Ok(payload) => payload, Result.Error(code) => code as uint64 }; }",
            "fn f(v: Result<uint64, int64>) -> int64 { return match (v) { \
             Result.Ok(code) => code as int64, Result.Error(payload) => payload }; }",
            "enum Flag { Off(), On(bool) } fn f(v: Flag) -> bool { return match (v) { \
             Flag.On(payload) => payload, Flag.Off() => false }; }",
        ];
        for body in bodies {
            let text = format!("// \u{1f43e}\r\n{body}");
            assert!(!text.contains('_'), "the old occupied-name rule must not mask this case");
            checked(&text).expect("the original payload is a checked binding");
            let index = Index::new(&text).unwrap();
            let offsets = occurrences(&text, "payload");
            assert!(offsets.len() >= 2, "include the binding and a live use");
            for &at in &offsets {
                let error = index.query(at, Some("_")).unwrap_err();
                assert_eq!(error, "Cannot rename a match payload binding to _: it would discard the payload");
                assert_eq!(index.query(at, Some("renamed")).unwrap().offsets, offsets);
            }
            checked(&text.replace("payload", "renamed")).expect("a normal rename remains valid");
            let broken = checked(&text.replace("payload", "_")).expect_err("discard removes the binding");
            assert!(broken.iter().any(|d| d.message.contains("unknown variable") && d.message.contains('_')));
        }

        let ordinary = "fn f() -> int32 { let lane: int32 = 7; return lane; }";
        let index = Index::new(ordinary).unwrap();
        let offsets = occurrences(ordinary, "lane");
        assert_eq!(index.query(offsets[0], Some("_")).unwrap().offsets, offsets);
        checked(&ordinary.replace("lane", "_")).expect("underscore remains a valid ordinary local name");
    }

    #[test]
    fn split_result_pattern_bindings_keep_checked_payload_types() {
        let src = "fn f(v: Result<uint64, int64>) -> uint64 { return match (v) { Result.Ok(raw) => raw, Result.Error(code) => code as uint64 }; }";
        let index = Index::new(src).unwrap();
        assert_eq!(index.query(src.rfind("raw").unwrap(), None).unwrap().ty.as_deref(), Some("uint64"));
        assert_eq!(index.query(src.rfind("code").unwrap(), None).unwrap().ty.as_deref(), Some("int64"));
        assert_eq!(inline_payload_name(Some("Result<uint64, float64>"), crate::types::InlineVariant::Ok), None);
    }

    #[test]
    fn enum_member_references_are_qualified_by_type() {
        let src = "enum A { Ready = 1 } enum B { Ready = 1 } fn f() -> B { return B.Ready; }";
        let idx = Index::new(src).unwrap();
        let use_at = src.rfind("Ready").unwrap();
        let variant = idx.query(use_at, None).unwrap();
        assert_eq!(variant.kind, "variant");
        assert_eq!(variant.offsets, vec![src.find("B { Ready").unwrap() + 4, use_at]);
        assert_eq!(idx.query(src.find("Ready").unwrap(), None).unwrap().offsets.len(), 1);
    }

    #[test]
    fn constructor_tokens_are_not_rename_uses_of_shadowing_locals() {
        for declaration in ["class", "struct"] {
            let src = format!(
                "// 🐾\r\n{declaration} Parcel {{ payload: int32; }}\n\
                 fn main() {{ let Parcel: int32 = 7;\n\
                 let result = new Parcel {{ payload: Parcel }};\n\
                 Io.Println(Parcel); Io.Println(result.payload); }}"
            );
            crate::driver::build_sources("main.wang", &[("main.wang".into(), src.clone())])
                .expect("the real checker keeps the constructor and local in distinct namespaces");
            let idx = Index::new(&src).unwrap();
            let at = occurrences(&src, "Parcel");
            assert_eq!(at.len(), 5);
            let type_locations = [at[0], at[2]];
            let local_locations = [at[1], at[3], at[4]];
            for &pos in &type_locations {
                assert_eq!(idx.query(pos, None).unwrap().offsets, type_locations);
                assert!(idx.query(pos, Some("amount")).is_err(), "constructor is not editable as a local");
            }
            for &pos in &local_locations {
                assert_eq!(idx.query(pos, Some("amount")).unwrap().offsets, local_locations);
            }
        }
    }

    #[test]
    fn a_qualified_constructor_never_uses_the_current_buffers_type_or_value() {
        let src = "import \"not-loaded.wang\" as dep; class Parcel { payload: int32; }\n\
                   fn main() { let Parcel: int32 = 7;\n\
                   let result = new dep.Parcel { payload: Parcel }; }";
        let idx = Index::new(src).unwrap();
        let at = occurrences(src, "Parcel");
        assert_eq!(at.len(), 4);
        assert_eq!(idx.query(at[0], None).unwrap().offsets, [at[0]]);
        assert!(idx.query(at[2], None).is_err(), "the editor must not guess or load a dependency");
        assert_eq!(idx.query(at[3], Some("amount")).unwrap().offsets, [at[1], at[3]]);
    }

    #[test]
    fn inferred_global_constructor_resolves_member_before_global_declaration() {
        let source = concat!(
            "// \u{1f43e}\r\n",
            "fn read() -> int32 { if (true) { return avatar.points; } return 0; }\r\n",
            "class Avatar { points: int32; }\r\n",
            "let avatar = new Avatar { points: 7 };\r\n",
            "fn main() { Io.Println(read()); }\r\n",
        );
        crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect("the checker settles constructor types before checking functions");
        let index = Index::new(source).unwrap();
        let points = occurrences(source, "points");
        assert_eq!(points.len(), 3);
        let field = index.query(points[0], None).unwrap();
        assert_eq!(field.kind, "field");
        assert_eq!(field.offsets, [points[1], points[0], points[2]]);
        assert!(index.query(points[0], Some("score")).is_err());

        let qualified = concat!(
            "import \"external.wang\" as dep;\n",
            "class Avatar { points: int32; }\n",
            "let avatar = new dep.Avatar { points: 7 };\n",
            "fn read() -> int32 { return avatar.points; }",
        );
        let index = Index::new(qualified).unwrap();
        let points = occurrences(qualified, "points");
        assert_eq!(points.len(), 3);
        assert_eq!(index.query(points[0], None).unwrap().offsets, [points[0]]);
        assert!(index.query(points[1], None).is_err());
        assert!(index.query(points[2], None).is_err());
    }

    #[test]
    fn inferred_global_receiver_is_not_visible_to_earlier_initializer() {
        let source = concat!(
            "\u{feff}// \u{1f43e}\r\n",
            "class Avatar { points: int32; }\r\n",
            "let early = avatar.points;\r\n",
            "let avatar = new Avatar { points: 7 };\r\n",
            "let later = avatar.points;\r\n",
            "fn main() { Io.Println(later); }\r\n",
        );
        let checked = |text: &str| {
            crate::driver::build_sources("main.wang", &[("main.wang".into(), text.into())])
        };
        let errors = checked(source).err().expect("an earlier initializer cannot infer a later global");
        assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_GLOBAL_INFERENCE")));
        checked(&source.replace("let early = avatar.points;\r\n", ""))
            .expect("a later initializer can read the already inferred global");

        let index = Index::new(source).unwrap();
        let points = occurrences(source, "points");
        assert_eq!(points.len(), 4);
        assert!(index.query(points[1], None).is_err());
        assert_eq!(index.query(points[3], None).unwrap().offsets, [points[0], points[2], points[3]]);
    }

    #[test]
    fn module_type_tokens_ignore_same_named_global_function_and_local_values() {
        let global = r#"
class Parcel { payload: int32; }
var Parcel: int32 = 7;
fn main() {
    let before: Parcel = new Parcel { payload: Parcel };
    { let Parcel: int32 = 1; Io.Println(Parcel); }
    Io.Println(Parcel);
    Io.Println(before.payload);
}
"#;
        let function = r#"
struct Packet { payload: int32; }
fn Packet() -> int32 { return 7; }
fn main() {
    let out: Packet = new Packet { payload: Packet() };
    Io.Println(out.payload);
}
"#;
        for (source, name, type_uses, value_uses, value_kind) in [
            (global, "Parcel", [0, 2, 3], &[1, 4, 7][..], "global"),
            (function, "Packet", [0, 2, 3], &[1, 4][..], "function"),
        ] {
            crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
                .expect("the checker accepts separate type and value declarations");
            let idx = Index::new(source).unwrap();
            let at = occurrences(source, name);
            for (uses, kind) in [(type_uses.as_slice(), "class"), (value_uses, value_kind)] {
                let offsets = uses.iter().map(|&i| at[i]).collect::<Vec<_>>();
                for &pos in &offsets {
                    let symbol = idx.query(pos, None).unwrap();
                    assert_eq!(symbol.kind, kind);
                    assert_eq!(symbol.offsets, offsets);
                    assert!(idx.query(pos, Some("amount")).is_err());
                }
            }
            if value_kind == "global" {
                assert_eq!(idx.query(at[6], Some("amount")).unwrap().offsets, [at[5], at[6]]);
            }
        }
    }

    #[test]
    fn enum_qualifiers_preserve_value_and_unresolved_import_precedence() {
        let source = r#"
enum Choice { Yes = 1 }
fn Choice() -> int32 { return 7; }
class Item { Yes: int32; }
fn read(Choice: Item) -> int32 { return Choice.Yes; }
fn main() {
    let chosen: Choice = Choice.Yes;
    Io.Println(Choice());
}
"#;
        crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect("bare call, local fields, and enum qualifiers are distinct");
        let idx = Index::new(source).unwrap();
        let choice = occurrences(source, "Choice");
        let yes = occurrences(source, "Yes");
        assert_eq!(idx.query(choice[5], None).unwrap().offsets, [choice[0], choice[4], choice[5]]);
        assert_eq!(idx.query(choice[6], None).unwrap().offsets, [choice[1], choice[6]]);
        assert_eq!(idx.query(choice[3], Some("item")).unwrap().offsets, [choice[2], choice[3]]);
        assert_eq!(idx.query(yes[2], None).unwrap().offsets, [yes[1], yes[2]]);
        assert_eq!(idx.query(yes[3], None).unwrap().offsets, [yes[0], yes[3]]);

        let global = r#"
enum Choice { Yes = 1 }
class Item { Yes: int32; }
var Choice: Item = new Item { Yes: 7 };
fn main() { Io.Println(Choice.Yes); }
"#;
        crate::driver::build_sources("main.wang", &[("main.wang".into(), global.into())])
            .expect("a typed global masks a same-name enum qualifier");
        let idx = Index::new(global).unwrap();
        let choice = occurrences(global, "Choice");
        let yes = occurrences(global, "Yes");
        assert_eq!(idx.query(choice[0], None).unwrap().offsets, [choice[0]]);
        assert_eq!(idx.query(choice[2], None).unwrap().offsets, [choice[1], choice[2]]);
        assert_eq!(idx.query(yes[3], None).unwrap().offsets, [yes[1], yes[2], yes[3]]);

        for import in [
            r#"import "missing.wang" as Choice;"#,
            r#"import "Choice.wang";"#,
            "import Choice;",
        ] {
            let source = format!(
                "{import} enum Choice {{ Yes = 1 }} fn Choice() -> int32 {{ return 7; }} \
                 fn main() {{ Io.Println(Choice.Yes); }}"
            );
            let idx = Index::new(&source).unwrap();
            let choice = source.rfind("Choice").unwrap();
            let yes = source.rfind("Yes").unwrap();
            assert!(idx.query(choice, None).is_err(), "never guess through a named import");
            assert!(idx.query(yes, None).is_err());
        }
    }

    #[test]
    fn direct_call_identity_keeps_same_named_lexical_values_out_of_the_call() {
        let source = "// \u{1f43e}\r\nfn score() -> int32 { return 23; }\r\n\
                      fn main() { let score: int32 = 7; Io.Println(score()); Io.Println(score); }";
        let checked = |text: &str| {
            crate::driver::build_sources("main.wang", &[("main.wang".into(), text.into())])
        };
        let build = checked(source).expect("the original source checks");
        assert_eq!(build.resolutions.iter().filter(|r| matches!(
            r, crate::checker::Res::Fn { module: 0, name, .. } if name == "score"
        )).count(), 1);
        let idx = Index::new(source).unwrap();
        let at = occurrences(source, "score");
        assert_eq!(at.len(), 4);
        let func = idx.query(at[2], None).unwrap();
        assert_eq!(func.kind, "function");
        assert_eq!(func.offsets, [at[0], at[2]]);
        assert!(idx.query(at[2], Some("points")).is_err());
        let local = idx.query(at[3], Some("points")).unwrap();
        assert_eq!(local.kind, "local");
        assert_eq!(local.offsets, [at[1], at[3]]);

        let rewrite = |offsets: &[usize]| {
            let mut edited = source.to_string();
            let matches: Vec<_> = source.match_indices("score").collect();
            for (byte, name) in matches.into_iter().rev() {
                if offsets.contains(&source[..byte].encode_utf16().count()) {
                    edited.replace_range(byte..byte + name.len(), "points");
                }
            }
            edited
        };
        checked(&rewrite(&local.offsets)).expect("applying exactly the editor's edits preserves checking");
        let errors = checked(&rewrite(&[at[1], at[2], at[3]])).expect_err("renaming the call breaks the program");
        assert!(errors.iter().any(|d| d.message.contains("unknown function") && d.message.contains("points")));
    }

    #[test]
    fn direct_namespace_call_does_not_reference_a_same_named_global() {
        let source = concat!(
            "// \u{1f43e}\r\n",
            "class Console { value: int32; fn Println(n: int32) { } }\r\n",
            "var Io: Console = new Console { value: 7 };\r\n",
            "fn main() {\r\n",
            "    Io.Println(Io.value);\r\n",
            "    { let Io: Console = new Console { value: 8 }; Io.Println(9); }\r\n",
            "}\r\n",
        );
        crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect("builtin and lexical receiver calls follow different checker routes");
        let idx = Index::new(source).unwrap();
        let io = occurrences(source, "Io");
        let println = occurrences(source, "Println");
        assert_eq!(io.len(), 5);
        assert_eq!(println.len(), 3);
        assert_eq!(idx.query(io[2], None).unwrap().offsets, [io[0], io[2]]);
        assert!(idx.query(io[1], None).is_err());
        assert!(idx.query(println[1], None).is_err());
        assert_eq!(idx.query(io[4], Some("console")).unwrap().offsets, [io[3], io[4]]);
        assert_eq!(idx.query(println[2], None).unwrap().offsets, [println[0], println[2]]);
    }

    #[test]
    fn unresolved_direct_callee_does_not_claim_a_same_named_parameter() {
        let source = "fn f(missing: int32) -> int32 { missing(); return missing; }";
        let errors = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect_err("a bare parameter is not a direct-call candidate");
        assert!(errors.iter().any(|d| d.message.contains("unknown function") && d.message.contains("missing")));
        let idx = Index::new(source).unwrap();
        let at = occurrences(source, "missing");
        assert_eq!(at.len(), 3);
        assert!(idx.query(at[1], None).is_err());
        assert!(idx.query(at[1], Some("value")).is_err());
        assert_eq!(idx.query(at[2], Some("value")).unwrap().offsets, [at[0], at[2]]);
    }

    #[test]
    fn match_receivers_never_guess_a_concrete_owner_from_one_arm() {
        let source = concat!(
            "// \u{1f43e}\r\n",
            r#"
interface Reader { fn cost() -> int32; }
class Concrete implements Reader {
    value: int32;
    fn cost() -> int32 { return self.value; }
}
fn mixed(selector: bool, direct: Concrete, wide: Reader) -> int32 {
    return (match (selector) { true if (selector) => direct, true => wide, false => wide }).cost();
}
fn from_index(flag: bool, direct: Concrete, others: List<Reader>) -> int32 {
    return (match (flag) { true => direct, false => others[0] }).cost();
}
fn all_concrete(flag: bool, left: Concrete, right: Concrete) -> int32 {
    return (match (flag) { true => left, false => right }).cost();
}
"#
        );
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect("the real checker admits all three receiver expressions");
        let interface = checked.resolutions.iter().filter(|r| matches!(
            r, crate::checker::Res::InterfaceMethod { interface, method }
                if interface == "m0::Reader" && method == "cost"
        )).count();
        let concrete = checked.resolutions.iter().filter(|r| matches!(
            r, crate::checker::Res::UserMethod { owner, key }
                if owner == "m0::Concrete" && key == "m0::Concrete::cost"
        )).count();
        assert_eq!((interface, concrete), (2, 1));

        let index = Index::new(source).unwrap();
        let at = occurrences(source, "cost");
        assert_eq!(at.len(), 5);
        assert_eq!(index.query(at[0], None).unwrap().offsets, [at[0]]);
        assert!(index.query(at[2], None).is_err(), "incompatible known owners must not guess");
        assert!(index.query(at[3], None).is_err(), "one unknown arm must not guess");
        assert_eq!(index.query(at[4], None).unwrap().offsets, [at[1], at[4]]);
        let selector = occurrences(source, "selector");
        assert_eq!(selector.len(), 3);
        assert_eq!(index.query(selector[2], Some("enabled")).unwrap().offsets, selector);
        let wide = occurrences(source, "wide");
        assert_eq!(wide.len(), 3);
        assert_eq!(index.query(wide[2], Some("fallback")).unwrap().offsets, wide);
    }

    #[test]
    fn generic_type_parameters_navigate_to_their_own_header_not_the_module_type() {
        let source = concat!(
            "// \u{1f43e}\r\n",
            r#"
class Item { id: int32; }
class Holder<Item> {
    readonly value: Item;
    fn get() -> Item { return self.value; }
}
fn pass<Item>(value: Item) -> Item { return value; }
fn outside(value: Item) -> Item {
    let fresh = new Item { id: 7 };
    return value;
}
"#
        );
        let checked = crate::driver::build_sources("main.wang", &[("main.wang".into(), source.into())])
            .expect("the checker admits independent generic and nominal type names");
        let pass = &checked.functions["m0::pass"];
        for ty in [&pass.params[0].1, &pass.ret] {
            assert!(matches!(ty, Type::GenericSlot { declaration, ordinal: 0 }
                if declaration == "m0::pass"));
        }
        let holder = &checked.structs["m0::Holder"];
        assert!(matches!(&holder.fields[0].1, Type::GenericSlot { declaration, ordinal: 0 }
            if declaration == "m0::Holder"));
        let outside = &checked.functions["m0::outside"];
        assert_eq!(outside.ret, Type::Struct("m0::Item".into()));

        let index = Index::new(source).unwrap();
        let at = occurrences(source, "Item");
        assert_eq!(at.len(), 10);
        for (kind, offsets) in [
            ("class", vec![at[0], at[7], at[8], at[9]]),
            ("type-parameter", vec![at[1], at[2], at[3]]),
            ("type-parameter", vec![at[4], at[5], at[6]]),
        ] {
            for &at in &offsets {
                let symbol = index.query(at, None).unwrap();
                assert_eq!(symbol.kind, kind);
                assert_eq!(symbol.offsets, offsets);
                assert!(index.query(at, Some("Other")).is_err(), "not a renameable value");
            }
        }
    }

    #[test]
    fn annotated_generic_class_receivers_keep_local_method_navigation() {
        let source = concat!(
            "\u{feff}// \u{6c6a}\u{1f43e}\r\n",
            "import \"peer.wang\" as peer;\r\n",
            "class Cell<T> { readonly coordinate: T; fn Read() -> T { return self.coordinate; } }\r\n",
            "fn main() {\r\n",
            "    let seed: int32 = 7;\r\n",
            "    let local = new Cell { coordinate: seed };\r\n",
            "    let proven: Cell<int32> = local;\r\n",
            "    Io.Println(proven.Read());\r\n",
            "    let remote = new peer.Cell { coordinate: seed };\r\n",
            "    let qualified: peer.Cell<int32> = remote;\r\n",
            "    Io.Println(qualified.Read());\r\n",
            "}\r\n",
        );
        let peer = "pub class Cell<T> { readonly coordinate: T; pub fn Read() -> T { return self.coordinate; } }";
        let checked = crate::driver::build_sources("main.wang", &[
            ("main.wang".into(), source.into()), ("peer.wang".into(), peer.into()),
        ]).expect("both readonly local annotations and getter calls must check");
        let methods: Vec<_> = checked.resolutions.iter().filter_map(|resolution| match resolution {
            crate::checker::Res::UserMethod { owner, key } if key.ends_with("::Read") => Some(owner),
            _ => None,
        }).collect();
        assert_eq!(methods.len(), 2);
        assert_ne!(methods[0], methods[1]);

        let index = Index::new(source).unwrap();
        let at = occurrences(source, "Read");
        assert_eq!(at.len(), 3);
        for offset in [at[0], at[1]] {
            let symbol = index.query(offset, None).unwrap();
            assert_eq!(symbol.kind, "method");
            assert_eq!(symbol.offsets, [at[0], at[1]]);
        }
        assert!(index.query(at[2], None).is_err(), "qualified class belongs to another document");
    }

    #[test]
    fn typed_member_and_forward_call() {
        let src = "class A { n: int; } class B { n: int; } fn f(a: A) { g(a.n); } fn g(n: int) {}";
        let idx = Index::new(src).unwrap();
        let field = idx.query(src.find("a.n").unwrap() + 2, None).unwrap();
        assert_eq!(field.offsets[0], src.find("n:").unwrap());
        let g = src.find("g(a").unwrap();
        assert_eq!(
            idx.query(g, None).unwrap().offsets[0],
            src.rfind("g(n").unwrap()
        );
        assert!(idx.query(g, Some("other")).is_err());
    }
}
