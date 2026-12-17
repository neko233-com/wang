//! Process-local planning identities for checked scalar Wang source units.
//! No object bytes, cache I/O, native labels, inlining, layout or relocation
//! authority. The ordinary compiler still builds one object for the root.
use sha2::{Digest, Sha256};
use std::{collections::{BTreeMap, BTreeSet, VecDeque}, path::PathBuf};
use wang_core::{
    ast::{BinOp, Block, Expr, ExprKind, Stmt, UnOp},
    checker::{CheckedProject, FnDef, Res},
    driver::CheckedNativeSource,
    ir::{Code, Compute, Integer},
    types::Type,
};

pub(crate) type Hash = [u8; 32];
const MAX_MODULES: usize = 1024;
const MAX_SOURCE: usize = 1024 * 1024;
const MAX_TOTAL_SOURCE: usize = 64 * MAX_SOURCE;
const MAX_FUNCTIONS: usize = 8192;
const MAX_EDGES: usize = 4096;
const MAX_NODES: usize = 1024 * 1024;
const MAX_PATH: usize = 1024;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ModuleKey {
    owner: PathBuf,
    source: PathBuf,
}

impl ModuleKey {
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn identifies(&self, owner: &std::path::Path, source: &std::path::Path) -> bool {
        self.owner.as_path() == owner && self.source.as_path() == source
    }

    // Qualified to this exact local checked owner, never the global mN
    // traversal index or body digest. Still not a published Wang ABI name.
    #[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn plain_symbol(&self, function: &str) -> Option<String> {
        use std::fmt::Write as _;
        if !label(function) { return None; }
        let mut hash = Framed::new(b"wang-local-scalar-coff-owner-symbol/1");
        self.feed(&mut hash);
        let mut symbol = String::from("wang_module_v1_");
        for byte in hash.finish() { write!(&mut symbol, "{byte:02x}").ok()?; }
        symbol.push_str("__");
        symbol.push_str(function);
        Some(symbol)
    }

    fn feed(&self, hash: &mut Framed) {
        hash.field(self.owner.as_os_str().as_encoded_bytes());
        hash.field(self.source.as_os_str().as_encoded_bytes());
    }
}

// Links and source aliases are captured separately; package names are
// capability edges even where a source alias differs.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum DependencyKind { ResolvedAlias, PackageImport }

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct DirectDependency {
    // A stable owner is ordered before the bind names, not traversal order.
    pub(crate) target: ModuleKey,
    pub(crate) kind: DependencyKind,
    pub(crate) name: String,
}

pub(crate) struct ModuleRecord {
    pub(crate) implementation: Hash,
    pub(crate) exported_interface: Hash,
    pub(crate) dependencies: Vec<DirectDependency>,
}

pub(crate) struct ModuleSnapshot {
    context: Hash,
    modules: BTreeMap<ModuleKey, ModuleRecord>,
}

/// Relative only to two supported, fresh source snapshots. Not permission to
/// reuse either object or to bypass normal checker, lowering and final link.
pub(crate) struct ModuleImpact {
    pub(crate) recheck: BTreeSet<ModuleKey>,
    pub(crate) removed: BTreeSet<ModuleKey>,
}

struct Framed(Sha256);
impl Framed {
    fn new(domain: &[u8]) -> Self {
        let mut result = Self(Sha256::new());
        result.field(domain);
        result
    }

    fn field(&mut self, bytes: &[u8]) {
        self.0.update((bytes.len() as u64).to_le_bytes());
        self.0.update(bytes);
    }

    fn number(&mut self, n: u64) { self.field(&n.to_le_bytes()); }
    fn text(&mut self, s: &str) { self.field(s.as_bytes()); }
    fn finish(self) -> Hash { self.0.finalize().into() }
}

fn label(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn scalar(ty: &Type, hash: &mut Framed, output: bool, body: bool) -> Option<()> {
    match ty {
        Type::Void if output => hash.field(b"void"),
        Type::Bool => hash.field(b"bool"),
        Type::Int(width) => { hash.field(b"signed"); hash.number(u64::from(width.bits())); }
        Type::UInt(width) => { hash.field(b"unsigned"); hash.number(u64::from(width.bits())); }
        Type::LitInt(value) if body => { hash.field(b"literal"); hash.field(&value.to_le_bytes()); }
        _ => return None,
    }
    Some(())
}

fn signature(f: &FnDef, hash: &mut Framed) -> Option<()> {
    if f.body.is_none() || f.is_async || f.is_extern || f.dll.is_some() || !f.type_params.is_empty()
        || f.generic_instance.is_some() || f.is_specialization_template() || !f.annotations.is_empty()
        || !f.take_params.is_empty() || !f.mutable_params.is_empty() || f.params.len() > 32
        || !label(&f.name) || f.key != format!("m{}::{}", f.module, f.name)
    { return None; }
    hash.text(&f.name);
    hash.number(f.params.len() as u64);
    for (_, ty) in &f.params { scalar(ty, hash, false, false)?; }
    scalar(&f.ret, hash, true, false)
}

fn binop(op: BinOp) -> Option<&'static [u8]> {
    use BinOp::*;
    Some(match op {
        Add => b"add", Sub => b"sub", Mul => b"mul", Eq => b"eq", Ne => b"ne",
        Lt => b"lt", Le => b"le", Gt => b"gt", Ge => b"ge", And => b"and", Or => b"or",
        Div | Mod => return None, // runtime trap/entry effects are out of scope
    })
}

fn integer(ty: Integer, hash: &mut Framed) {
    match ty {
        Integer::Signed(width) => { hash.field(b"signed"); hash.number(u64::from(width.bits())); }
        Integer::Unsigned(width) => { hash.field(b"unsigned"); hash.number(u64::from(width.bits())); }
    }
}

fn compute(op: &Compute, hash: &mut Framed) -> Option<()> {
    match op.code {
        Code::Constant(value) => { hash.field(b"constant"); hash.field(&value.to_le_bytes()); }
        Code::Unary(UnOp::Neg) => hash.field(b"neg"),
        Code::Unary(UnOp::Not) => hash.field(b"not"),
        Code::Binary(operator) => hash.field(binop(operator)?),
        Code::StopOn(value) => { hash.field(b"stop-on"); hash.number((value) as u64); }
        Code::Cast => hash.field(b"cast"),
        Code::BooleanToInteger => hash.field(b"bool-to-int"),
        Code::IntegerToBoolean(ty) => { hash.field(b"int-to-bool"); integer(ty, hash); }
        _ => return None,
    }
    match op.integer {
        Some(ty) => { hash.field(b"width"); integer(ty, hash); }
        None => hash.field(b"no-width"),
    }
    Some(())
}

enum Part<'a> { Block(&'a Block), Statement(&'a Stmt), Expression(&'a Expr) }

// Raw consumed source already captures exact syntax and declaration order.
// This second transcript binds the checked result types, pure lowering and
// logical call targets, without hashing global expression/module ordinals.
fn body(
    program: &CheckedProject, owner: usize, identities: &[ModuleKey],
    root: &Block, budget: &mut usize, hash: &mut Framed,
) -> Option<()> {
    let mut work = vec![Part::Block(root)];
    let module = program.modules.get(owner)?;
    while let Some(part) = work.pop() {
        *budget = budget.checked_sub(1)?;
        match part {
            Part::Block(block) => {
                hash.field(b"block"); hash.number(block.stmts.len() as u64);
                work.extend(block.stmts.iter().rev().map(Part::Statement));
            }
            Part::Statement(stmt) => match stmt {
                Stmt::Let { init, .. } | Stmt::Expr(init) => {
                    hash.field(b"one"); work.push(Part::Expression(init));
                }
                Stmt::Assign { target, value, op, .. } => {
                    if let Some(op) = wang_core::ir::compound(*op) { binop(op)?; }
                    hash.field(b"assign"); work.push(Part::Expression(value)); work.push(Part::Expression(target));
                }
                Stmt::If { cond, then_block, else_block, .. } => {
                    hash.field(b"if"); hash.number((else_block.is_some()) as u64);
                    if let Some(block) = else_block { work.push(Part::Block(block)); }
                    work.push(Part::Block(then_block)); work.push(Part::Expression(cond));
                }
                Stmt::While { cond, body, .. } => {
                    hash.field(b"while"); work.push(Part::Block(body)); work.push(Part::Expression(cond));
                }
                Stmt::Block(block) => work.push(Part::Block(block)),
                Stmt::Return { value, .. } => {
                    hash.field(b"return"); hash.number((value.is_some()) as u64);
                    if let Some(expr) = value { work.push(Part::Expression(expr)); }
                }
                Stmt::Break(_) => hash.field(b"break"),
                Stmt::Continue(_) => hash.field(b"continue"),
                Stmt::For { .. } | Stmt::Spawn { .. } => return None,
            },
            Part::Expression(expr) => {
                // This backend uses const-evaluated return receipts at a
                // separate path. Do not classify them as a normal local node.
                if program.const_eval_return(expr.id).is_some() { return None; }
                let index = usize::try_from(expr.id).ok()?;
                hash.field(b"checked-expression");
                scalar(program.types.get(index)?, hash, true, true)?;
                let lowered = program.resolutions.get(index)?;
                match &expr.kind {
                    ExprKind::Int(_) | ExprKind::WideInt(_) | ExprKind::Bool(_) | ExprKind::Ident(_) => {
                        match lowered {
                            Res::None => hash.field(b"value"),
                            Res::Compute { op } => compute(op, hash)?,
                            _ => return None,
                        }
                    }
                    ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => {
                        let Res::Compute { op } = lowered else { return None; };
                        compute(op, hash)?;
                        work.push(Part::Expression(expr));
                    }
                    ExprKind::Binary { op: operator, left, right } => {
                        binop(*operator)?;
                        let Res::Compute { op } = lowered else { return None; };
                        compute(op, hash)?;
                        work.push(Part::Expression(right)); work.push(Part::Expression(left));
                    }
                    ExprKind::Call { callee, args } => {
                        let Res::Fn { module: target, name, is_extern: false, dll: None, take_params, mutable_params } = lowered
                            else { return None; };
                        if !take_params.is_empty() || !mutable_params.is_empty() { return None; }
                        let owner = match &callee.kind {
                            ExprKind::Ident(written) if written == name => owner,
                            ExprKind::Field { base, name: written } if written == name => {
                                let ExprKind::Ident(alias) = &base.kind else { return None; };
                                *module.aliases.get(alias)?
                            }
                            _ => return None,
                        };
                        if owner != *target { return None; }
                        let f = program.functions.get(&format!("m{target}::{name}"))?;
                        if f.module != module.id && !f.is_pub { return None; }
                        hash.field(b"direct-call");
                        identities.get(*target)?.feed(hash);
                        // Also bind non-inferred ABI operands for this site.
                        signature(f, hash)?;
                        hash.number(args.len() as u64);
                        work.extend(args.iter().rev().map(Part::Expression));
                    }
                    _ => return None, // no data/closures/builtins/tasks/memory/layout projection
                }
            }
        }
    }
    Some(())
}

impl ModuleSnapshot {
    /// Input must be the filesystem check token, not a public Build, cache
    /// row, archive or DTO. Unsupported *anywhere* discards the entire plan.
    pub(crate) fn capture(origin: &CheckedNativeSource) -> Option<Self> {
        let build = origin.build();
        let program = &build.program;
        let modules = &program.modules;
        if modules.is_empty() || modules.len() > MAX_MODULES || program.functions.len() > MAX_FUNCTIONS
            || !build.pruned_modules.is_empty() || program.is_hosted_source_only() || program.uses_typed_tasks()
            || program.uses_resumable_tasks() || program.uses_deadline_tasks() || program.uses_channel_pair_select()
            || !program.structs.is_empty() || !program.interfaces.is_empty()
            || !program.enums.is_empty() || !program.globals.is_empty()
        { return None; }
        let mut paths = BTreeSet::new();
        let mut total = MAX_TOTAL_SOURCE;
        let mut identities = Vec::with_capacity(modules.len());
        for (index, module) in modules.iter().enumerate() {
            let source = &module.source.path;
            let owner = &module.package_root;
            if index != module.id || !source.is_absolute() || !owner.is_absolute() || !source.starts_with(owner)
                || source.as_os_str().as_encoded_bytes().len() > MAX_PATH
                || owner.as_os_str().as_encoded_bytes().len() > MAX_PATH
                || source.extension().is_none_or(|ext| ext != "wang")
                || !paths.insert(source) || module.source.text.len() > MAX_SOURCE
            { return None; }
            total = total.checked_sub(module.source.text.len())?;
            identities.push(ModuleKey { owner: owner.clone(), source: source.clone() });
        }

        let mut functions = vec![BTreeMap::new(); modules.len()];
        for (key, f) in &program.functions {
            if key != &f.key || functions.get_mut(f.module)?.insert(f.name.as_str(), f).is_some()
                || program.may_unwind_fallible_task(key)
            { return None; }
        }

        let mut edge_budget = MAX_EDGES;
        let mut body_budget = MAX_NODES;
        let mut records = BTreeMap::new();
        for (module, (identity, functions)) in modules.iter().zip(identities.iter().zip(functions)) {
            edge_budget = edge_budget.checked_sub(module.aliases.len())?.checked_sub(module.package_imports.len())?;
            let alias_targets: BTreeSet<_> = module.aliases.values().copied().collect();
            let mut bindings = BTreeSet::new();
            let aliases = module.aliases.iter().map(|(name, target)| (DependencyKind::ResolvedAlias, name, *target));
            let imports = module.package_imports.iter().map(|(name, target)| (DependencyKind::PackageImport, name, *target));
            for (kind, name, target) in aliases.chain(imports) {
                if !label(name) || target == module.id || !alias_targets.contains(&target)
                    || !bindings.insert(DirectDependency { target: identities.get(target)?.clone(), kind, name: name.clone() })
                { return None; }
            }
            let dependencies: Vec<_> = bindings.into_iter().collect();

            let mut interface = Framed::new(b"wang-local-scalar-module-interface/1");
            identity.feed(&mut interface);
            interface.number(functions.values().filter(|f| f.is_pub).count() as u64);
            let mut implementation = Framed::new(b"wang-local-checked-scalar-module-implementation/1");
            identity.feed(&mut implementation);
            implementation.number((module.is_dep) as u64);
            implementation.field(module.source.text.as_bytes());
            implementation.number(dependencies.len() as u64);
            for dependency in &dependencies {
                dependency.target.feed(&mut implementation);
                implementation.field(match dependency.kind {
                    DependencyKind::ResolvedAlias => b"resolved-alias",
                    DependencyKind::PackageImport => b"package-import",
                });
                implementation.text(&dependency.name);
            }
            implementation.number(functions.len() as u64);
            for f in functions.values() {
                implementation.number((f.is_pub) as u64);
                signature(f, &mut implementation)?;
                if f.is_pub { signature(f, &mut interface)?; }
                body(program, module.id, &identities, f.body.as_ref()?, &mut body_budget, &mut implementation)?;
            }
            records.insert(identity.clone(), ModuleRecord { implementation: implementation.finish(),
                exported_interface: interface.finish(), dependencies });
        }
        let mut context = Framed::new(b"wang-local-scalar-module-planning-context/1");
        context.field(origin.fragment_context());
        identities.get(program.entry)?.feed(&mut context);
        Some(Self { context: context.finish(), modules: records })
    }

    pub(crate) fn records(&self) -> &BTreeMap<ModuleKey, ModuleRecord> { &self.modules }

    pub(crate) fn impact(&self, next: &Self) -> ModuleImpact {
        let removed = self.modules.keys().filter(|key| !next.modules.contains_key(*key)).cloned().collect();
        if self.context != next.context {
            return ModuleImpact { recheck: next.modules.keys().cloned().collect(), removed };
        }
        let mut impact = ModuleImpact { recheck: BTreeSet::new(), removed };
        let mut changed_surface = impact.removed.clone();
        for (key, fresh) in &next.modules {
            let old = self.modules.get(key);
            if old.is_none_or(|old| old.implementation != fresh.implementation || old.dependencies != fresh.dependencies) {
                impact.recheck.insert(key.clone());
            }
            if old.is_none_or(|old| old.exported_interface != fresh.exported_interface) {
                changed_surface.insert(key.clone());
                impact.recheck.insert(key.clone());
            }
        }
        // Dependents of an interface or owner change are conservatively
        // reached through both graphs. A private body change never seeds BFS.
        let mut reverse = BTreeMap::<&ModuleKey, BTreeSet<&ModuleKey>>::new();
        for graph in [self, next] {
            for (consumer, record) in &graph.modules {
                for edge in &record.dependencies { reverse.entry(&edge.target).or_default().insert(consumer); }
            }
        }
        let mut visited = changed_surface;
        let mut queue: VecDeque<_> = visited.iter().cloned().collect();
        while let Some(changed) = queue.pop_front() {
            if let Some(importers) = reverse.get(&changed) {
                for &importer in importers {
                    if next.modules.contains_key(importer) { impact.recheck.insert(importer.clone()); }
                    if visited.insert(importer.clone()) { queue.push_back(importer.clone()); }
                }
            }
        }
        impact
    }
}
