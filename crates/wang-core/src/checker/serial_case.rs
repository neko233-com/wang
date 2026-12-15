//! Inert, checker-unit-test-only evidence for one possible serial case.
//! ExprIds are local to this check. Lexical non-escape does not prove a
//! channel lease: no image, scheduler, archive or executable project leaves
//! this path. A real case domain must still drain on success AND on failure.
use super::*;
use crate::ir::{
    executable_body, AsyncOutput, Body, ChildPolicy, ResumeEdge, ResumePc, ResumeRegion,
    ResumeSlot, Statement, TYPED_ASYNC_ENABLED,
};

pub(super) mod plan;

const I32: Type = Type::Int(IntTy::I32);
const CODE: &str = "E_SERIAL_CASE_WITNESS";

fn bare(attrs: &[Annotation]) -> bool {
    matches!(attrs, [a] if a.name == "test" && a.args.is_empty())
}

fn reject(source: &Arc<SourceFile>, span: Span, why: &str) -> Vec<Diagnostic> {
    vec![Diagnostic::error_code(
        Some(source.clone()),
        span,
        CODE,
        why,
    )]
}

// Record the actual operands, not just instruction counts or source offsets.
// The exact two immutable bindings rule out earlier aliases and later uses
// of either handle, including statements after an early return.
#[derive(Debug, PartialEq, Eq)]
struct Root {
    channel: String,
    task: String,
    worker: String,
    create: ExprId,
    factory: ExprId,
    namespace: ExprId,
    capacity: (ExprId, i64),
    start: ExprId,
    callee: ExprId,
    seed: (ExprId, i32),
    borrow: ExprId,
}

impl Root {
    fn read(channel: &str, init: &Expr, task: &str, call: &Expr) -> Option<Self> {
        let ExprKind::Call {
            callee: factory,
            args,
        } = &init.kind
        else {
            return None;
        };
        let ExprKind::Field { base, name } = &factory.kind else {
            return None;
        };
        let [capacity] = args.as_slice() else {
            return None;
        };
        let ExprKind::Int(n @ 1..=1_000_000) = capacity.kind else {
            return None;
        };
        let ExprKind::Call { callee, args } = &call.kind else {
            return None;
        };
        let ExprKind::Ident(target) = &callee.kind else {
            return None;
        };
        let [seed, borrow] = args.as_slice() else {
            return None;
        };
        let ExprKind::Int(value) = seed.kind else {
            return None;
        };
        if name != "Create"
            || !matches!(&base.kind, ExprKind::Ident(n) if n == "Channel")
            || !matches!(&borrow.kind, ExprKind::Ident(n) if n == channel)
            || channel == task
            || channel == target
            || task == target
        {
            return None;
        }
        Some(Self {
            channel: channel.to_owned(),
            task: task.to_owned(),
            worker: format!("m0::{target}"),
            create: init.id,
            factory: factory.id,
            namespace: base.id,
            capacity: (capacity.id, n),
            start: call.id,
            callee: callee.id,
            seed: (seed.id, i32::try_from(value).ok()?),
            borrow: borrow.id,
        })
    }

    fn source(body: &Block) -> Option<Self> {
        let [Stmt::Let {
            name,
            mutable: false,
            ty: Some(_),
            init,
            ..
        }, Stmt::Let {
            name: task,
            mutable: false,
            ty: None,
            init: call,
            ..
        }] = body.stmts.as_slice()
        else {
            return None;
        };
        Self::read(name, init, task, call)
    }

    fn ir(body: &Body) -> Option<Self> {
        let [a, b] = &*body.instructions else {
            return None;
        };
        let (
            Statement::Bind { name, init },
            Statement::Bind {
                name: task,
                init: call,
            },
        ) = (&a.op, &b.op)
        else {
            return None;
        };
        Self::read(name, init, task, call)
    }
}

#[derive(Debug)]
pub(super) struct Pending {
    ordered: Vec<(String, String)>,
    slot: usize,
    root: Root,
    span: Span,
}

#[derive(Debug)]
pub(super) struct Certificate {
    evidence: Pending,
    // Producer, evaluated argument, await, task read, match, subject read.
    sites: [[ExprId; 6]; 2],
}

// A plan request owns the loader snapshot. A synthetic checker witness
// cannot be upgraded, and neither path can yield a CheckedProject.
pub(super) enum Purpose<'a> {
    Ordinary,
    Witness(&'a [(&'a str, &'a str)]),
    Plan(plan::Request<'a>),
}

impl Purpose<'_> {
    pub(super) fn prepare(
        &self,
        modules: &[ModuleUnit],
        entry: usize,
        watch: bool,
    ) -> Result<Option<Pending>, Vec<Diagnostic>> {
        let selected = match self {
            Self::Ordinary => return Ok(None),
            Self::Witness(cases) => *cases,
            Self::Plan(request) => request.selected(),
        };
        Pending::prepare(modules, entry, watch, selected).map(Some)
    }

    pub(super) fn finish(
        self,
        pending: Option<Pending>,
        p: CheckedProject,
    ) -> Result<Completed, Vec<Diagnostic>> {
        match (self, pending) {
            (Self::Ordinary, None) => Ok(Completed::Program(p)),
            (Self::Witness(_), Some(case)) => case.seal(&p).map(Completed::Witness),
            (Self::Plan(request), Some(case)) => {
                let proof = case.seal(&p)?;
                request.project(&p, proof).map(Box::new).map(Completed::Plan)
            }
            _ => Err(vec![Diagnostic::error_plain("inconsistent serial case request")]),
        }
    }
}

// Re-bind the provisional start to the actual function currently checked.
// It is never a general async entry, even when keys or spans are similar.
pub(super) struct Binder {
    owner: String,
    target: String,
    start: ExprId,
    active: bool,
}

impl Binder {
    pub(super) fn enter(&mut self, f: &FnDef) {
        self.active = self.owner == f.key && bare(&f.annotations) && !f.is_async
            && f.body.as_ref().and_then(Root::source).is_some_and(|r| {
                r.start == self.start && r.worker == self.target
            });
    }

    pub(super) fn matches(&self, expr: &Expr, target: &str) -> bool {
        self.active && expr.id == self.start && self.target == target
    }
}

impl Pending {
    pub(super) fn binder(&self) -> Binder {
        Binder {
            owner: self.ordered[self.slot].0.clone(),
            target: self.root.worker.clone(),
            start: self.bind(),
            active: false,
        }
    }

    pub(super) fn bind(&self) -> ExprId {
        self.root.start
    }

    pub(super) fn prepare(
        modules: &[ModuleUnit],
        entry: usize,
        watch: bool,
        selected: &[(&str, &str)],
    ) -> Result<Self, Vec<Diagnostic>> {
        let [m] = modules else {
            return Err(vec![Diagnostic::error_plain("one local file required")]);
        };
        let invalid = || {
            reject(
                &m.source,
                Span::default(),
                "expected a closed, fully selected serial case",
            )
        };
        if !TYPED_ASYNC_ENABLED
            || entry != 0
            || m.id != 0
            || m.is_dep
            || !m.aliases.is_empty()
            || !m.source_file_aliases.is_empty()
            || watch
        {
            return Err(invalid());
        }
        let mut cases = Vec::new();
        let mut owner = None;
        let mut names = HashSet::new();
        for item in &m.ast.items {
            let Item::Fn(f) = item else {
                return Err(invalid());
            };
            if f.is_pub
                || f.is_extern()
                || f.dll.is_some()
                || !f.type_params.is_empty()
                || f.name == "main"
                || !names.insert(f.name.as_str())
            {
                return Err(invalid());
            }
            if f.is_async && f.annotations.is_empty() {
                continue;
            }
            if f.is_async || !bare(&f.annotations) || !f.params.is_empty() || f.ret.is_some() {
                return Err(invalid());
            }
            let key = format!("m0::{}", f.name);
            let block = f.body.as_ref().ok_or_else(invalid)?;
            if !block.stmts.is_empty() {
                if owner.is_some() {
                    return Err(invalid());
                }
                let root = Root::source(block).ok_or_else(|| {
                    reject(
                        &m.source,
                        block.span,
                        "expected fresh channel and one immutable direct start, no aliases or suffix",
                    )
                })?;
                owner = Some((key.clone(), root, block.span));
            }
            cases.push((key, f.name.clone()));
        }
        let (key, root, span) = owner.ok_or_else(invalid)?;
        cases.sort_by(|a, b| a.1.cmp(&b.1));
        if !cases
            .iter()
            .map(|(k, n)| (k.as_str(), n.as_str()))
            .eq(selected.iter().copied())
        {
            return Err(reject(
                &m.source,
                span,
                "selection must include every local case in name order",
            ));
        }
        let slot = cases
            .iter()
            .position(|(k, _)| k == &key)
            .ok_or_else(invalid)?;
        Ok(Self {
            ordered: cases,
            slot,
            root,
            span,
        })
    }

    pub(super) fn seal(self, p: &CheckedProject) -> Result<Certificate, Vec<Diagnostic>> {
        let sites = self.verify(p).ok_or_else(|| {
            reject(
                &p.modules[p.entry].source,
                self.span,
                "checked bindings, inbound calls or serial observation changed",
            )
        })?;
        Ok(Certificate {
            evidence: self,
            sites,
        })
    }

    fn verify(&self, p: &CheckedProject) -> Option<[[ExprId; 6]; 2]> {
        let r = &self.root;
        let mut ordered = Vec::new();
        for meta in &p.reflection.functions {
            let f = p.functions.get(&meta.key)?;
            if f.module != 0
                || f.key != format!("m0::{}", f.name)
                || f.key != meta.key
                || f.name != meta.name
                || meta.module != 0
                || meta.kind != "fn"
                || meta.owner.is_some()
                || f.is_pub
                || f.is_extern
                || f.dll.is_some()
                || !f.type_params.is_empty()
                || f.generic_instance.is_some()
                || f.is_specialization_template()
                || !f.take_params.is_empty()
                || !f.mutable_params.is_empty()
            {
                return None;
            }
            if f.is_async && f.annotations.is_empty() && meta.annotations.is_empty() {
                continue;
            }
            if f.is_async
                || !bare(&f.annotations)
                || !bare(&meta.annotations)
                || !f.params.is_empty()
                || f.ret != Type::Void
            {
                return None;
            }
            let ast = f.body.as_ref()?;
            let source = Body::lower(p, ast).ok()?;
            let cached = executable_body(p, f).ok()??;
            if f.key == self.ordered.get(self.slot)?.0 {
                if Root::source(ast).as_ref() != Some(r)
                    || Root::ir(&source).as_ref() != Some(r)
                    || Root::ir(cached).as_ref() != Some(r)
                {
                    return None;
                }
            } else if !ast.stmts.is_empty()
                || !source.instructions.is_empty()
                || !cached.instructions.is_empty()
            {
                return None;
            }
            ordered.push((meta.key.clone(), meta.name.clone()));
        }
        ordered.sort_by(|a, b| a.1.cmp(&b.1));
        let channel = Type::Channel(Box::new(I32));
        if ordered != self.ordered
            || p.functions.len() != p.reflection.functions.len()
            || p.types.get(r.create as usize)? != &channel
            || p.types.get(r.borrow as usize)? != &channel
            || p.types.get(r.capacity.0 as usize)? != &I32
            || p.types.get(r.seed.0 as usize)? != &I32
            || !matches!(p.resolutions.get(r.create as usize)?, Res::Builtin { name } if name=="Channel.Create")
            || ![r.capacity.0, r.seed.0, r.borrow]
                .iter()
                .all(|id| matches!(p.resolutions.get(*id as usize), Some(Res::None)))
            || p.async_starts.len() != 3
            || p.resumable_tasks.len() != 1
        {
            return None;
        }

        let worker = p.functions.get(&r.worker)?;
        let plan = p.continuation(&worker.key)?;
        let [a, b] = plan.sites.as_slice() else {
            return None;
        };
        let first = plan.child_site(a.pc)?;
        let next = plan.child_site(b.pc)?;
        let edge = plan.child_edge(a.pc, b.pc)?;
        // ChildStart::matches rederives the entire serial graph from both
        // representations, including the two projections, layouts and leaves.
        if !matches!(worker.params.as_slice(), [(_, x), (_, y)] if x == &I32 && y == &channel)
            || !matches!(
                plan.slots.as_slice(),
                [ResumeSlot::Scalar, ResumeSlot::Channel]
            )
            || a.pc != ResumePc::FIRST
            || b.pc.number() != 2
            || !matches!(a.edge,ResumeEdge::Jump(pc) if pc==b.pc)
            || !matches!(b.edge, ResumeEdge::Stop)
            || edge.policy != ChildPolicy::AfterExhaustiveMatch
            || plan.sites.iter().any(|s| {
                s.region != ResumeRegion::ROOT
                    || s.writeback_mask != 0
                    || s.alternate_task.is_some()
            })
            || !first.matches(p, worker, plan)
            || !next.matches(p, worker, plan)
        {
            return None;
        }
        // Scan ALL references, not just reachable calls. Even a dead alias
        // or an incoming call into an empty case invalidates the closed set.
        let mut edges = HashMap::from([
            (r.start, (&r.worker, AsyncOutput::Unit)),
            (first.producer, (&first.target, AsyncOutput::Int32)),
            (next.producer, (&next.target, AsyncOutput::Int32)),
        ]);
        if edges.len() != 3 {
            return None;
        }
        for (index, res) in p.resolutions.iter().enumerate() {
            let id = index as ExprId;
            match res {
                Res::Fn {
                    module: 0,
                    name,
                    is_extern: false,
                    dll: None,
                    take_params,
                    mutable_params,
                } if take_params.is_empty() && mutable_params.is_empty() => {
                    let (key, kind) = edges.remove(&id)?;
                    let start = p.async_start(id)?;
                    if *key != format!("m0::{name}")
                        || &start.target != key
                        || start.result != kind
                        || p.types.get(index)? != &Type::Task
                    {
                        return None;
                    }
                }
                Res::Builtin { name } if id == r.create && name == "Channel.Create" => {}
                Res::Method { name } if name == "TrySend" => {}
                Res::None | Res::Compute { .. } | Res::PayloadPattern { .. } => {}
                _ => return None,
            }
        }
        if !edges.is_empty() {
            return None;
        }
        let body = executable_body(p, worker).ok()??;
        let ids = |child: &crate::ir::ChildStart| {
            Some([
                child.producer,
                child.argument(body)?.id,
                child.await_id,
                child.await_operand(),
                child.match_id(),
                child.subject_id(),
            ])
        };
        Some([ids(first)?, ids(next)?])
    }
}

fn parse(text: &str) -> Result<Vec<ModuleUnit>, Vec<Diagnostic>> {
    let source = SourceFile::new("serial.test.wang", text);
    let (ast, diagnostics) = crate::parser::parse_file(source.clone());
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    Ok(vec![ModuleUnit {
        id: 0,
        path: "serial.test.wang".into(),
        source,
        ast,
        aliases: Default::default(),
        source_file_aliases: Default::default(),
        package_root: Default::default(),
        is_dep: false,
    }])
}

fn witness(text: &str, selected: &[(&str, &str)]) -> Result<Certificate, Vec<Diagnostic>> {
    match check_pass(parse(text)?, 0, None, None, Purpose::Witness(selected))? {
        Completed::Witness(cert) => Ok(cert),
        Completed::Program(_) | Completed::Plan(_) => unreachable!("expected only a witness"),
    }
}

const CASES: &[(&str, &str)] = &[("m0::empty", "empty"), ("m0::observe", "observe")];

fn example() -> String {
    // New test source; reuse only the frozen worker declarations, not main.
    let (workers, _) = include_str!("../../tests/support/typed_async_serial.wang.txt")
        .split_once("fn main()")
        .unwrap();
    format!(
        r#"{workers}
@test
fn observe() {{
    let reports: Channel<int32> = Channel.Create(2);
    let job = measure(4, reports);
}}
@test
fn empty() {{}}
"#
    )
}

#[test]
#[ignore = "private checker only; requires WANG_P01_TYPED_ASYNC=1"]
fn serial_case_witness_binds_selection_and_both_observations_without_admission() {
    assert!(TYPED_ASYNC_ENABLED);
    let text = example();
    let cert = witness(&text, CASES).unwrap();
    assert_eq!(cert.evidence.slot, 1);
    assert_eq!(cert.evidence.root.worker, "m0::measure");
    assert_eq!(cert.evidence.root.capacity.1, 2);
    assert_eq!(cert.evidence.root.seed.1, 4);
    let distinct: HashSet<_> = cert.sites.into_iter().flatten().collect();
    assert_eq!(distinct.len(), 12);
    assert!(!distinct.contains(&cert.evidence.bind()));
    let errors = check(parse(&text).unwrap(), 0, None).unwrap_err();
    assert!(errors
        .iter()
        .any(|e| e.code.as_deref() == Some("E_ASYNC_UNPROVEN")));
}

#[test]
#[ignore = "private checker only; requires WANG_P01_TYPED_ASYNC=1"]
fn serial_case_witness_rejects_partial_reversed_and_escaped_roots() {
    assert!(TYPED_ASYNC_ENABLED);
    let text = example();
    let escaped = text.replace(
        "let job = measure(4, reports);",
        "let alias = reports; let job = measure(4, alias);",
    );
    let reordered = [CASES[1], CASES[0]];
    for (src, cases) in [
        (&text, &CASES[1..]),
        (&text, &reordered[..]),
        (&escaped, CASES),
    ] {
        let errors = witness(src, cases).unwrap_err();
        assert_eq!(errors[0].code.as_deref(), Some(CODE));
    }
}
