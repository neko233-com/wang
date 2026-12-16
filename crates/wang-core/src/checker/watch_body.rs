//! Private source-watch replay. Only checked, closed signed-integer body slots
//! can be copied; no declaration, diagnostics, IR, or program is cached here.
use std::ops::Range;

use super::*;
use crate::ir::{Code, Compute, Integer};

const MAX_FUNCTIONS: usize = 4096;
const MAX_DIRTY_DECLARATIONS: usize = 256;
const MAX_BODY_EXPRESSIONS: usize = 512;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WatchBodyStats {
    pub checked: u64,
    pub replayed: u64,
    pub elapsed_us: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct BodyRange {
    slots: Range<usize>,
    span: Span,
}

#[derive(Default)]
pub(crate) struct BodyProofs(HashMap<String, BodyRange>);

pub(crate) struct WatchBodyCheck<'a> {
    allow_replay: bool,
    prior: Option<(&'a CheckedProject, &'a BodyProofs, usize)>,
    ranges: HashMap<String, BodyRange>,
    proven: BodyProofs,
    pub(crate) stats: WatchBodyStats,
}

impl<'a> WatchBodyCheck<'a> {
    pub(crate) fn new(
        enabled: bool,
        prior: Option<(&'a CheckedProject, &'a BodyProofs)>,
        modules: &[ModuleUnit],
        entry: usize,
    ) -> Self {
        Self {
            allow_replay: enabled,
            prior: prior.filter(|_| enabled).and_then(|(old, proof)| {
                compare_generation(old, modules, entry).map(|dirty| (old, proof, dirty))
            }),
            ranges: HashMap::new(),
            proven: BodyProofs::default(),
            stats: WatchBodyStats::default(),
        }
    }

    pub(super) fn renumber(&mut self, module: &mut ModuleUnit, next: &mut ExprId) {
        if !self.allow_replay {
            module.ast.renumber(next);
            return;
        }
        let id = module.id;
        module.ast.renumber_with_functions(next, &mut |decl, slots| {
            if self.ranges.len() >= MAX_FUNCTIONS || slots.len() > MAX_BODY_EXPRESSIONS
                || slots.is_empty() || !possible_function(decl) {
                return;
            }
            let key = format!("m{id}::{}", decl.name);
            self.ranges.insert(key, BodyRange {
                span: decl.body.as_ref().expect("renumbered free function body").span,
                slots: slots.start as usize..slots.end as usize,
            });
        });
    }

    pub(super) fn replay(&mut self, f: &FnDef, types: &mut [Type], res: &mut [Res]) -> bool {
        let Some((old, receipts, dirty)) = self.prior else { return false };
        if f.module == dirty || !is_candidate(f) { return false; }
        let Some(current) = self.ranges.get(&f.key) else { return false };
        if receipts.0.get(&f.key) != Some(current) { return false; }
        let Some(before) = old.functions.get(&f.key) else { return false };
        if f.module != before.module || f.params != before.params || f.ret != before.ret
            || f.span != before.span || !is_candidate(before) {
            return false;
        }
        let slots = current.slots.clone();
        let (Some(old_types), Some(old_res), Some(new_types), Some(new_res)) = (
            old.types.get(slots.clone()), old.resolutions.get(slots.clone()),
            types.get_mut(slots.clone()), res.get_mut(slots),
        ) else { return false };
        if !new_types.iter().all(|ty| *ty == Type::Void)
            || !new_res.iter().all(|r| *r == Res::None) {
            return false;
        }
        new_types.clone_from_slice(old_types);
        new_res.clone_from_slice(old_res);
        self.proven.0.insert(f.key.clone(), current.clone());
        self.stats.replayed += 1;
        true
    }

    pub(super) fn record(&mut self, f: &FnDef, types: &[Type], res: &[Res]) {
        if !self.allow_replay || !is_candidate(f) { return; }
        let Some(range) = self.ranges.get(&f.key) else { return };
        let (Some(types), Some(res)) = (types.get(range.slots.clone()), res.get(range.slots.clone()))
            else { return };
        if closed(f) && types.iter().all(|ty| matches!(ty, Type::Int(IntTy::I64) | Type::LitInt(_)))
            && res.iter().all(|res| matches!(
                res, Res::None | Res::Compute { op: Compute {
                    code: Code::Constant(_) | Code::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul),
                    integer: Some(Integer::Signed(IntTy::I64)),
                    ..
                }}
            )) {
            self.proven.0.insert(f.key.clone(), range.clone());
        }
    }

    pub(crate) fn into_proofs(self) -> Option<BodyProofs> {
        self.allow_replay.then_some(self.proven)
    }
}

fn possible_function(decl: &FnDecl) -> bool {
    let signed = |ty: &TypeRef| matches!(&ty.kind,
        TypeRefKind::Named { module: None, name, args }
            if args.is_empty() && matches!(name.as_str(), "int" | "int64"));
    !decl.is_pub && decl.name != "main" && decl.name.len() <= 128
        && plain_declaration(decl)
        && decl.params.len() <= 16
        && decl.params.iter().all(|param| signed(&param.ty))
        && decl.ret.as_ref().is_some_and(signed)
}

fn plain_declaration(decl: &FnDecl) -> bool {
    !decl.is_async && decl.body.is_some() && decl.dll.is_none()
        && decl.type_params.is_empty() && decl.annotations.is_empty()
        && decl.params.iter().all(|param| param.mode == ParamMode::Borrow)
}

fn is_candidate(f: &FnDef) -> bool {
    f.body.is_some() && !f.is_pub && !f.is_async && !f.is_extern && f.dll.is_none()
        && f.generic_instance.is_none() && f.type_params.is_empty()
        && f.annotations.is_empty() && f.take_params.is_empty() && f.mutable_params.is_empty()
        && f.params.iter().all(|(_, ty)| *ty == Type::Int(IntTy::I64))
        && f.ret == Type::Int(IntTy::I64)
}

fn closed(f: &FnDef) -> bool {
    let Some((last, leading)) = f.body.as_ref()
        .filter(|body| body.stmts.len() <= 64).and_then(|body| body.stmts.split_last()) else {
        return false;
    };
    let mut locals: HashMap<&str, bool> = f.params.iter().map(|(name, _)| (name.as_str(), false)).collect();
    for stmt in leading {
        match stmt {
            Stmt::Let { name, mutable, ty: None, init, .. }
                if expression(init, &locals) && !locals.contains_key(name.as_str()) =>
            {
                locals.insert(name, *mutable);
            }
            Stmt::Assign { target, op: AssignOp::Set, value, .. }
                if matches!(&target.kind, ExprKind::Ident(name)
                    if locals.get(name.as_str()) == Some(&true))
                    && expression(value, &locals) => {}
            _ => return false,
        }
    }
    matches!(last, Stmt::Return { value: Some(value), .. } if expression(value, &locals))
}

fn expression(expr: &Expr, locals: &HashMap<&str, bool>) -> bool {
    match &expr.kind {
        ExprKind::Int(_) => true,
        ExprKind::Ident(name) => locals.contains_key(name.as_str()),
        ExprKind::Binary { op: BinOp::Add | BinOp::Sub | BinOp::Mul, left, right } =>
            expression(left, locals) && expression(right, locals),
        _ => false,
    }
}

// The driver has already resolved the new graph and validated the same exact
// effective policy, profile and consumed locks. Compare the actual module
// identities again; a body hit is not permission to reuse an old import edge.
fn compare_generation(old: &CheckedProject, new: &[ModuleUnit], entry: usize) -> Option<usize> {
    if old.entry != entry || old.modules.len() != new.len() { return None; }
    let mut dirty = None;
    for (before, after) in old.modules.iter().zip(new) {
        if before.id != after.id || before.path != after.path || before.source.path != after.source.path
            || before.package_root != after.package_root || before.is_dep != after.is_dep
            || before.aliases != after.aliases || before.source_file_aliases != after.source_file_aliases {
            return None;
        }
        if !Arc::ptr_eq(&before.source, &after.source) && before.source.text != after.source.text {
            if dirty.is_some() || after.id == entry || !after.aliases.is_empty()
                || !same_leaf_declarations(old, before, after) {
                return None;
            }
            dirty = Some(after.id);
        }
    }
    dirty
}

fn same_leaf_declarations(old: &CheckedProject, before: &CheckedModule, after: &ModuleUnit) -> bool {
    if after.ast.items.is_empty() || after.ast.items.len() > MAX_DIRTY_DECLARATIONS
        || old.globals.values().any(|def| def.module == before.id)
        || old.structs.values().any(|def| def.module == before.id)
        || old.enums.values().any(|def| def.module == before.id)
        || old.interfaces.values().any(|def| def.module == before.id)
        || old.functions.values().filter(|def| def.module == before.id).count() != after.ast.items.len() {
        return false;
    }
    let mut old_end = 0;
    let mut new_end = 0;
    let old_bytes = before.source.text.as_bytes();
    let new_bytes = after.source.text.as_bytes();
    for item in &after.ast.items {
        let Item::Fn(decl) = item else { return false };
        if !plain_declaration(decl) { return false; }
        let key = format!("m{}::{}", before.id, decl.name);
        let Some(f) = old.functions.get(&key) else { return false };
        let (Some(old_body), Some(new_body)) = (&f.body, &decl.body) else { return false };
        let (a, b) = (old_body.span, new_body.span);
        let (Some(old_head), Some(new_head)) = (
            old_bytes.get(old_end..a.start as usize),
            new_bytes.get(new_end..b.start as usize),
        ) else { return false };
        if old_head != new_head || !delimited(old_bytes, a) || !delimited(new_bytes, b) {
            return false;
        }
        old_end = a.end as usize;
        new_end = b.end as usize;
    }
    old_bytes.get(old_end..) == new_bytes.get(new_end..)
}

fn delimited(bytes: &[u8], span: Span) -> bool {
    let Some(part) = bytes.get(span.start as usize..span.end as usize) else { return false };
    part.first() == Some(&b'{') && part.last() == Some(&b'}')
}
