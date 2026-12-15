//! Checked, nonescaping, growable ordinary List<int32> places.
//! A failed proof leaves the entire owner on the ordinary List path.
use std::collections::{HashMap, HashSet};

use crate::ast::{Block, Expr, ExprId, ExprKind, Stmt, StrSeg};
use crate::checker::{CheckedProject, Res};
use crate::types::{IntTy, Type};
use super::{Call, CallTarget};

const I32: Type = Type::Int(IntTy::I32);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct DenseListPlace {
    declaration: ExprId,
}

impl DenseListPlace {
    pub fn declaration(self) -> ExprId { self.declaration }
}

pub struct DenseListGeometry;

impl DenseListGeometry {
    pub const WIDTH: usize = 4;
    pub const INITIAL: usize = 4;
    pub const MAX: usize = i32::MAX as usize;

    pub fn bytes(cap: usize) -> Option<usize> {
        if cap > Self::MAX { return None; }
        let bytes = cap.checked_mul(Self::WIDTH)?;
        // Rust slice and pointer-offset bound also applies on a 32-bit VM.
        (bytes <= isize::MAX as usize).then_some(bytes)
    }

    pub fn next(len: usize, cap: usize) -> Option<usize> {
        Self::bytes(cap)?;
        if len > cap || len == Self::MAX { return None; }
        if len < cap { return Some(cap); }
        let limit = Self::MAX.min(isize::MAX as usize / Self::WIDTH);
        let next = if cap == 0 { Self::INITIAL } else { cap.saturating_mul(2).min(limit) };
        (next > cap && Self::bytes(next).is_some()).then_some(next)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DenseListBinding {
    Allocate { owner: DenseListPlace },
    Alias { owner: DenseListPlace },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DenseListOp { Len, Get, Set, Push }

impl DenseListOp {
    fn from_method(name: &str) -> Option<Self> {
        Some(match name {
            "Len" => Self::Len, "Get" => Self::Get, "Set" => Self::Set, "Push" => Self::Push,
            _ => return None,
        })
    }

    fn signature(self) -> (&'static [Type], Type) {
        static ONE: [Type; 1] = [I32];
        static TWO: [Type; 2] = [I32, I32];
        match self {
            Self::Len => (&[], I32),
            Self::Get => (&ONE, I32),
            Self::Set => (&TWO, Type::Void),
            Self::Push => (&ONE, Type::Void),
        }
    }
}

pub struct DenseListCall<'a> {
    pub owner: DenseListPlace,
    pub op: DenseListOp,
    pub operands: &'a [Expr],
}

#[derive(Clone, Debug)]
struct Site {
    module: usize,
    owner: DenseListPlace,
    receiver: ExprId,
    op: DenseListOp,
    args: Vec<ExprId>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct DenseLists {
    bindings: HashMap<ExprId, (usize, DenseListBinding)>,
    calls: HashMap<ExprId, Site>,
}

fn is_list(project: &CheckedProject, expr: &Expr) -> bool {
    matches!(project.types.get(expr.id as usize), Some(Type::List(inner)) if **inner == I32)
}

fn is_constructor(project: &CheckedProject, expr: &Expr) -> bool {
    is_list(project, expr)
        && matches!(project.resolutions.get(expr.id as usize), Some(Res::Builtin { name }) if name == "List.New")
        && matches!(&expr.kind, ExprKind::Call { args, .. } if args.is_empty())
}

pub fn dense_list_binding(
    project: &CheckedProject, module: usize, expr: &Expr,
) -> Result<Option<DenseListBinding>, &'static str> {
    let Some(&(origin, binding)) = project.dense_lists.bindings.get(&expr.id) else { return Ok(None) };
    let exact = match binding {
        DenseListBinding::Allocate { owner } => owner.declaration == expr.id && is_constructor(project, expr),
        DenseListBinding::Alias { .. } => is_list(project, expr) && matches!(&expr.kind, ExprKind::Ident(_))
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None)),
    };
    if origin != module || !exact { return Err("invalid checked dense list binding"); }
    Ok(Some(binding))
}

fn checked_method<'a>(
    project: &CheckedProject, expr: &'a Expr,
) -> Option<(DenseListOp, &'a Expr, &'a [Expr])> {
    let call = Call::lower(expr, project.resolutions.get(expr.id as usize)?)?;
    let CallTarget::BuiltinMethod { name, .. } = call.target else { return None };
    let ExprKind::Call { callee, args } = &expr.kind else { return None };
    let ExprKind::Field { base: receiver, .. } = &callee.kind else { return None };
    let op = DenseListOp::from_method(name)?;
    let (params, ret) = op.signature();
    let args = args.as_slice();
    (is_list(project, receiver) && args.len() == params.len()
        && project.types.get(expr.id as usize) == Some(&ret)
        && args.iter().zip(params).all(|(arg, ty)| project.types.get(arg.id as usize) == Some(ty)))
        .then_some((op, receiver.as_ref(), args))
}

pub fn dense_list_call<'a>(
    project: &CheckedProject, module: usize, expr: &'a Expr,
) -> Result<Option<DenseListCall<'a>>, &'static str> {
    let Some(site) = project.dense_lists.calls.get(&expr.id) else { return Ok(None) };
    let (op, receiver, operands) = checked_method(project, expr).ok_or("invalid checked dense list call")?;
    if site.module != module || site.op != op || site.receiver != receiver.id
        || site.args.iter().copied().ne(operands.iter().map(|arg| arg.id))
    {
        return Err("invalid checked dense list call");
    }
    Ok(Some(DenseListCall { owner: site.owner, op, operands }))
}

/// Derive from the final graph, not from a possibly reused checker body cache.
/// One ordinary outer binding per function; aliased contents are still mutable.
/// No data from an unproved function is published to the table.
pub(crate) fn collect_dense_lists(project: &CheckedProject) -> DenseLists {
    let mut result = DenseLists::default();
    if !cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")) {
        return result;
    }
    for function in project.functions.values() {
        if function.is_async || function.is_extern || !function.params.is_empty()
            || !function.annotations.is_empty() || !function.type_params.is_empty()
            || function.generic_instance.is_some() || function.is_specialization_template()
            || function.key != format!("m{}::{}", function.module, function.name)
            || project.fallible_task_functions.contains(&function.key)
            || project.resumable_tasks.contains_key(&function.key)
        {
            continue;
        }
        let Some(body) = &function.body else { continue };
        let mut roots = body.stmts.iter().filter_map(|stmt| match stmt {
            Stmt::Let { mutable: false, ty: Some(_), init, .. } if is_constructor(project, init) => Some(init.id),
            _ => None,
        });
        let Some(declaration) = roots.next() else { continue };
        if roots.next().is_some() { continue; }
        let owner = DenseListPlace { declaration };
        let mut scan = Scan {
            project, module: function.module, owner,
            names: HashSet::new(), proof: DenseLists::default(),
        };
        if scan.block(body, true, 0) && !scan.proof.calls.is_empty() {
            result.bindings.extend(scan.proof.bindings);
            result.calls.extend(scan.proof.calls);
        }
    }
    result
}

struct Scan<'a> {
    project: &'a CheckedProject,
    module: usize,
    owner: DenseListPlace,
    // Aliases can be introduced only in the outer scope. Any shadow of an
    // active name declines the owner instead of guessing a binding identity.
    names: HashSet<String>,
    proof: DenseLists,
}

impl Scan<'_> {
    const MAX_WALK_DEPTH: usize = 64;

    fn local(&self, expr: &Expr) -> bool {
        matches!(&expr.kind, ExprKind::Ident(name) if self.names.contains(name))
            && matches!(self.project.resolutions.get(expr.id as usize), Some(Res::None))
            && is_list(self.project, expr)
    }

    fn block(&mut self, body: &Block, outer: bool, depth: usize) -> bool {
        if depth > Self::MAX_WALK_DEPTH { return false; }
        body.stmts.iter().all(|stmt| {
            let next = depth + 1;
            match stmt {
                Stmt::Let { name, mutable, init, .. } => {
                    if self.names.contains(name) { return false; }
                    let kind = if outer && !*mutable && init.id == self.owner.declaration {
                        Some(DenseListBinding::Allocate { owner: self.owner })
                    } else if outer && !*mutable && self.local(init) {
                        Some(DenseListBinding::Alias { owner: self.owner })
                    } else {
                        None
                    };
                    if let Some(kind) = kind {
                        self.names.insert(name.clone());
                        self.proof.bindings.insert(init.id, (self.module, kind));
                        true
                    } else {
                        self.expr(init, next)
                    }
                }
                Stmt::Assign { target, value, .. } => self.expr(target, next) && self.expr(value, next),
                Stmt::If { cond, then_block, else_block, .. } => self.expr(cond, next)
                    && self.block(then_block, false, next)
                    && else_block.as_ref().is_none_or(|body| self.block(body, false, next)),
                Stmt::While { cond, body, .. } => self.expr(cond, next) && self.block(body, false, next),
                Stmt::For { var, start, end, body, .. } => !self.names.contains(var)
                    && self.expr(start, next) && self.expr(end, next) && self.block(body, false, next),
                Stmt::Block(body) => self.block(body, false, next),
                Stmt::Expr(expr) => self.expr(expr, next),
                Stmt::Return { value, .. } => value.as_ref().is_none_or(|expr| self.expr(expr, next)),
                Stmt::Break(_) | Stmt::Continue(_) => true,
                Stmt::Spawn { .. } => false,
            }
        })
    }

    fn expr(&mut self, expr: &Expr, depth: usize) -> bool {
        if depth > Self::MAX_WALK_DEPTH { return false; }
        let next = depth + 1;
        match &expr.kind {
            ExprKind::Ident(name) => !self.names.contains(name),
            ExprKind::Call { callee, args } => {
                if let Some((op, receiver, operands)) = checked_method(self.project, expr) {
                    if self.local(receiver) {
                        self.proof.calls.insert(expr.id, Site {
                            module: self.module, owner: self.owner, receiver: receiver.id, op,
                            args: operands.iter().map(|arg| arg.id).collect(),
                        });
                        // Nested exact scalar reads are legal; the runtime
                        // does not borrow backing storage across operands.
                        return args.iter().all(|arg| self.expr(arg, next));
                    }
                }
                self.expr(callee, next) && args.iter().all(|arg| self.expr(arg, next))
            }
            ExprKind::Field { base, .. } => self.expr(base, next),
            ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => self.expr(expr, next),
            ExprKind::Index { base: a, index: b } | ExprKind::Binary { left: a, right: b, .. }
            | ExprKind::Range { start: a, end: b } => self.expr(a, next) && self.expr(b, next),
            ExprKind::Array(items) => items.iter().all(|item| self.expr(item, next)),
            ExprKind::StructLit { fields, .. } => fields.iter().all(|(_, item)| self.expr(item, next)),
            ExprKind::Str(parts) => parts.iter().all(|part| match part {
                StrSeg::Text(_) => true, StrSeg::Expr(value) => self.expr(value, next),
            }),
            ExprKind::Await(_) | ExprKind::Match { .. } => false,
            ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Float(_) | ExprKind::Bool(_)
            | ExprKind::BytesLit(_) | ExprKind::EnumVariant { .. } => true,
        }
    }
}
