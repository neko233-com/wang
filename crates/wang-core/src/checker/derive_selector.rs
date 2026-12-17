//! An explicitly pinned, compile-time Bool field selector. No VM or host.
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use super::{check, ModuleUnit};
use crate::types::Type;
#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
use crate::{
    ast::{Expr, ExprKind, Item, ParamMode, Stmt, UnOp},
    lexer::{self, TokenKind as T},
    parser,
    source::{has_errors, SourceFile},
};

pub(crate) struct DeriveSelector {
    for_bool: bool,
    for_integer: bool,
}

impl DeriveSelector {
    pub(super) fn admits(&self, field: Type) -> bool {
        match field {
            Type::Bool => self.for_bool,
            Type::Int(_) | Type::UInt(_) => self.for_integer,
            _ => false,
        }
    }
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) const MAX_SOURCE: usize = 16 * 1024;

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
pub(crate) fn check_pinned(text: &str) -> Option<DeriveSelector> {
    // Bound parser work before parsing: no strings, comments, generics,
    // nested delimiters, or other recursive Wang constructs even provisionally.
    if text.len() > MAX_SOURCE || !text.bytes().all(|b| {
        b.is_ascii_alphanumeric() || b.is_ascii_whitespace() || b"_():->{}!;".contains(&b)
    }) {
        return None;
    }
    let source = SourceFile::new("<derive-selector>", text);
    let (tokens, diagnostics) = lexer::lex(source.clone());
    if has_errors(&diagnostics) || tokens.len() > 32 { return None; }
    let kinds: Vec<_> = tokens.into_iter().map(|token| token.kind).collect();
    let [T::Fn, T::Ident(name), T::LParen, T::Ident(parameter), T::Colon,
        T::Ident(input), T::RParen, T::Arrow, T::Ident(output), T::LBrace, T::Return,
        tail @ .., T::RBrace, T::Eof] = kinds.as_slice() else { return None; };
    if name != "Select" || input != "bool" || output != "bool" || parameter.len() > 64 {
        return None;
    }
    let expression = tail.strip_suffix(&[T::Semi])?;
    let (atom, prefix) = expression.split_last()?;
    if prefix.len() >= crate::ir::CONSTANT_CALL_DEPTH_LIMIT
        || !prefix.iter().all(|kind| *kind == T::Bang)
        || !matches!(atom, T::True | T::False) && !matches!(atom, T::Ident(name) if name == parameter)
    { return None; }

    let (ast, diagnostics) = parser::parse_file(source.clone());
    if has_errors(&diagnostics) { return None; }
    let [Item::Fn(function)] = ast.items.as_slice() else { return None; };
    let [param] = function.params.as_slice() else { return None; };
    let [Stmt::Return { value: Some(value), .. }] = function.body.as_ref()?.stmts.as_slice()
        else { return None; };
    if function.name != "Select" || function.is_async || function.dll.is_some()
        || !function.annotations.is_empty() || !function.type_params.is_empty()
        || !function.type_bounds.is_empty() || param.mode != ParamMode::Borrow
        || param.name.as_str() != parameter.as_str() || !exact_expression(value, parameter, 0)
    { return None; }
    let program = check(vec![ModuleUnit {
        id: 0, path: "<derive-selector>".into(), source, ast, aliases: Default::default(),
        source_file_aliases: Default::default(), package_root: Default::default(), is_dep: false,
    }], 0, Some(&Default::default())).ok()?;
    let [for_bool, for_integer] = crate::ir::evaluate_derive_predicate(&program)?;
    Some(DeriveSelector { for_bool, for_integer })
}

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
fn exact_expression(expr: &Expr, parameter: &str, depth: usize) -> bool {
    depth < crate::ir::CONSTANT_CALL_DEPTH_LIMIT && match &expr.kind {
        ExprKind::Bool(_) => true,
        ExprKind::Ident(name) => name == parameter,
        ExprKind::Unary { op: UnOp::Not, expr } => exact_expression(expr, parameter, depth + 1),
        _ => false,
    }
}
