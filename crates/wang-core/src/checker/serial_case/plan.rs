//! Test-only, read-only CaseV2 source planning. This is NOT a cache identity,
//! a native image proof, a Task grant or an issued Channel lease. Nothing
//! in this module accepts a Build, a prechecked tree or a caller's digest.
use super::*;
use crate::ir::{Call, CallTarget, ChildEdge, ChildLive, Instruction, MAX_CHILD_SPILLS};
use crate::manifest::Project;
use sha2::{Digest, Sha256};
use std::path::Path;

#[cfg(all(windows, target_arch = "x86_64", target_env = "msvc"))]
mod tests;

type Errors = Vec<Diagnostic>;

fn invalid(why: &str) -> Errors {
    vec![Diagnostic::error_code(None, Span::default(), "E_SERIAL_CASE_PLAN", why)]
}

#[derive(Debug, PartialEq, Eq)]
struct CaseId {
    ordinal: usize,
    module: usize,
    key: String,
    name: String,
    declaration: Span,
}

// The two leaf roles are fixed int32 -> int32. A repeated target does not
// collapse distinct calls or their argument, match and observation IDs.
#[derive(Debug, PartialEq, Eq)]
struct Cut {
    pc: ResumePc,
    target: String,
    leaf_return: ExprId,
    ids: [ExprId; 6],
    producer_ordinal: usize,
    resume: std::ops::Range<usize>,
    live: Vec<(usize, ChildLive)>,
}

#[derive(Debug, PartialEq, Eq)]
struct Send {
    pc: ResumePc,
    call: ExprId,
    receiver: ExprId,
    argument: ExprId,
}

// A future consumer must acquire and drain a real per-invocation lease.
// The source proves only lexical confinement to this formal and its uses.
#[derive(Debug, PartialEq, Eq)]
struct BorrowObligation {
    formal: String,
    sends: Vec<Send>,
}

// Deliberately no Clone, serialization, general IR or back-reference to the
// check. Private fields: no test can install a plan into another project.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::checker) struct SerialCasePlan {
    origin: [u8; 32],
    ordered: Vec<CaseId>,
    owner: usize,
    root: Root,
    references: Vec<(ExprId, String)>,
    scalar_types: Vec<(ExprId, Type)>,
    cuts: [Cut; 2],
    edge: ChildEdge,
    borrow: BorrowObligation,
}

pub(in crate::checker) struct Request<'a> {
    selected: &'a [(&'a str, &'a str)],
    source: Arc<SourceFile>,
    digest: Sha256,
}

fn frame(hash: &mut Sha256, bytes: &[u8]) {
    hash.update((bytes.len() as u64).to_le_bytes());
    hash.update(bytes);
}

// The only Plan constructor starts with the actual file and the policy the
// loader consumed. No read-after-check of edited source, hooks or parse cache.
fn plan_serial_cases(
    path: &Path,
    profile: Option<&str>,
    selected: &[(&str, &str)],
) -> Result<SerialCasePlan, Errors> {
    let test_file = |p: &Path| p.file_name().and_then(|n| n.to_str())
        .is_some_and(|n| n.ends_with(".test.wang"));
    if !TYPED_ASYNC_ENABLED
        || !cfg!(all(windows, target_arch = "x86_64", target_env = "msvc"))
        || selected.is_empty()
        || !path.is_file()
        || !test_file(path)
    {
        return Err(invalid("expected a fully selected private Win64 test file"));
    }
    let project = Project::discover(path).map_err(|why| invalid(&why))?;
    let policy = &project.manifest.modules;
    if !project.single_file || project.manifest.build.is_some()
        || !project.manifest.dependencies.is_empty()
        || profile.is_some_and(|name| !policy.profiles.contains_key(name))
    {
        return Err(invalid("expected a closed project and known profile without hooks"));
    }
    let allowed = (!policy.is_default()).then(|| policy.effective_allow(profile));
    let pruned = policy.effective_deny(profile);
    let loaded = crate::loader::load_config_snapshot(&project, profile, None)?;
    let [m] = loaded.modules.as_slice() else {
        return Err(invalid("expected exactly one local source"));
    };
    let Some([config]) = loaded.consumed_configs.as_deref() else {
        return Err(invalid("missing exclusive configuration snapshot"));
    };
    if config.root != loaded.root || m.package_root != loaded.root
        || !m.source.path.starts_with(&loaded.root)
        || !test_file(&m.source.path)
    {
        return Err(invalid("test file and policy do not share a local origin"));
    }
    // Stable only inside this private compiler, not a serialized ABI.
    let mut digest = Sha256::new();
    frame(&mut digest, b"wang-case-plan/1:win64-msvc:self-linked:typed:whole:no-plugins");
    frame(&mut digest, loaded.root.as_os_str().as_encoded_bytes());
    frame(&mut digest, m.source.path.as_os_str().as_encoded_bytes());
    frame(&mut digest, m.source.text.as_bytes());
    let config_bytes = serde_json::to_vec(&(&config.manifest, profile, &allowed, &pruned))
        .map_err(|_| invalid("cannot fingerprint test policy"))?;
    frame(&mut digest, &config_bytes);
    frame(&mut digest, config.lock_digest.as_ref().map_or(&[][..], |hash| hash.as_slice()));
    let request = Request { selected, source: Arc::clone(&m.source), digest };
    match check_pass(loaded.modules, loaded.entry, allowed.as_ref(), None, Purpose::Plan(request))? {
        Completed::Plan(plan) => Ok(*plan),
        _ => Err(invalid("a planning request may return only a plan")),
    }
}

impl Request<'_> {
    pub(super) fn selected(&self) -> &[(&str, &str)] {
        self.selected
    }

    pub(super) fn project(
        mut self,
        p: &CheckedProject,
        proof: Certificate,
    ) -> Result<SerialCasePlan, Errors> {
        let case = proof.evidence;
        let fail = || reject(&self.source, case.span, "selection or serial case projection changed");
        if !matches!(p.modules.as_slice(), [m] if Arc::ptr_eq(&m.source, &self.source))
            || p.entry != 0 || !p.globals.is_empty()
        {
            return Err(fail());
        }
        // Selection is a demand, not provenance. Reconstruct identities from
        // the same check after all normal diagnostics and graph validation.
        let mut excluded = false;
        let mut actual = crate::testing::discover_cases(p, None, |_, _, _| excluded = true)
            .map_err(|_| fail())?;
        actual.sort_by(|a, b| a.name.cmp(&b.name));
        if excluded || actual.len() != case.ordered.len() {
            return Err(fail());
        }
        let mut ordered = Vec::with_capacity(actual.len());
        for (ordinal, test) in actual.into_iter().enumerate() {
            let (key, name) = &case.ordered[ordinal];
            let f = p.functions.get(key).ok_or_else(fail)?;
            if test.module != f.module || test.name != *name
                || test.skip_reason.is_some() || test.platform.is_some()
            {
                return Err(fail());
            }
            self.digest.update((ordinal as u64).to_le_bytes());
            self.digest.update((f.module as u64).to_le_bytes());
            frame(&mut self.digest, f.key.as_bytes());
            frame(&mut self.digest, f.name.as_bytes());
            self.digest.update(f.span.start.to_le_bytes());
            self.digest.update(f.span.end.to_le_bytes());
            ordered.push(CaseId {
                ordinal, module: f.module, key: f.key.clone(), name: f.name.clone(),
                declaration: f.span,
            });
        }

        let worker = p.functions.get(&case.root.worker).ok_or_else(fail)?;
        let graph = p.continuation(&worker.key).ok_or_else(fail)?;
        let [a, b] = graph.sites.as_slice() else { return Err(fail()) };
        let edge = *graph.child_edge(a.pc, b.pc).ok_or_else(fail)?;
        let cached = executable_body(p, worker).ok().flatten().ok_or_else(fail)?;
        let fresh = Body::lower(p, worker.body.as_ref().ok_or_else(fail)?).map_err(|_| fail())?;
        let projection = schedule(p, worker, cached, proof.sites).ok_or_else(fail)?;
        if schedule(p, worker, &fresh, proof.sites).as_ref() != Some(&projection) {
            return Err(fail());
        }
        let (cuts, borrow) = projection;
        let mut functions: HashSet<_> = ordered.iter().map(|id| id.key.as_str()).collect();
        functions.insert(worker.key.as_str());
        functions.extend(cuts.iter().map(|cut| cut.target.as_str()));
        if functions.len() != p.functions.len() {
            return Err(fail());
        }
        // Keep the independent incoming-edge census for a future Local-only
        // consumer. IDs are inspection data, never callable addresses.
        let mut references = Vec::new();
        let mut scalar_types = Vec::new();
        for (id, res) in p.resolutions.iter().enumerate() {
            if let Res::Fn { module, name, .. } = res {
                references.push((id as ExprId, format!("m{module}::{name}")));
            }
            let ty = settle_literal(p.types.get(id).ok_or_else(fail)?.clone());
            if ty == I32 || ty == Type::Bool {
                scalar_types.push((id as ExprId, ty));
            }
        }
        Ok(SerialCasePlan {
            origin: self.digest.finalize().into(),
            ordered,
            owner: case.slot,
            root: case.root,
            references,
            scalar_types,
            cuts,
            edge,
            borrow,
        })
    }
}

// ChildStart::matches has independently replayed the complete scalar trace,
// including each leaf. Preserve cut order and physical holes, not a packed
// approximation, and enumerate all effects even in unselected lexical arms.
fn schedule(
    p: &CheckedProject,
    worker: &FnDef,
    body: &Body,
    ids: [[ExprId; 6]; 2],
) -> Option<([Cut; 2], BorrowObligation)> {
    let graph = p.continuation(&worker.key)?;
    let formal = worker.params.get(1)?.0.clone();
    let mut borrow = BorrowObligation { formal, sends: Vec::new() };
    let mut cuts = Vec::new();
    for (site, ids) in graph.sites.iter().zip(ids) {
        let child = graph.child_site(site.pc)?;
        let leaf = p.functions.get(&child.target)?;
        let leaf_body = executable_body(p, leaf).ok()??;
        let [Instruction { op: Statement::Return(Some(value)), .. }] = &*leaf_body.instructions
        else { return None };
        let instructions = site.instructions(body)?;
        let start = child.ordinal() + 1;
        let resume = start..start + instructions.len();
        if child.argument(body)?.id != ids[1]
            || !std::ptr::eq(instructions, body.instructions.get(resume.clone())?)
        {
            return None;
        }
        borrow.walk(p, site.pc, instructions)?;
        let live = (0..MAX_CHILD_SPILLS)
            .filter_map(|slot| child.live_at(slot).map(|def| (slot, def.clone())))
            .collect();
        cuts.push(Cut {
            pc: site.pc, target: leaf.key.clone(), leaf_return: value.id, ids,
            producer_ordinal: child.ordinal(), resume, live,
        });
    }
    let mut known = p.resolutions.iter().enumerate().filter_map(|(id, r)| {
        matches!(r, Res::Method { .. }).then_some(id as ExprId)
    }).collect::<HashSet<_>>();
    if known.len() != borrow.sends.len()
        || !borrow.sends.iter().all(|s| known.remove(&s.call))
    {
        return None;
    }
    Some((cuts.try_into().ok()?, borrow))
}

impl BorrowObligation {
    fn walk(&mut self, p: &CheckedProject, pc: ResumePc, items: &[Instruction]) -> Option<()> {
        for item in items {
            match &item.op {
                Statement::Bind { .. } => {}
                Statement::Branch { if_true, if_false, .. } => {
                    self.walk(p, pc, &if_true.instructions)?;
                    if let Some(other) = if_false {
                        self.walk(p, pc, &other.instructions)?;
                    }
                }
                Statement::Scope(inner) => self.walk(p, pc, &inner.instructions)?,
                Statement::Evaluate(e) => {
                    let op = Call::lower(e, p.resolutions.get(e.id as usize)?)?;
                    let CallTarget::BuiltinMethod { name: "TrySend", receiver } = op.target
                    else { return None };
                    let [arg] = op.arguments() else { return None };
                    if !matches!(&receiver.kind, ExprKind::Ident(n) if n == &self.formal)
                        || !matches!(p.resolutions.get(receiver.id as usize)?, Res::None)
                        || !matches!(p.types.get(receiver.id as usize)?, Type::Channel(t) if **t == I32)
                        || settle_literal(p.types.get(arg.id as usize)?.clone()) != I32
                    {
                        return None;
                    }
                    self.sends.push(Send {
                        pc, call: e.id, receiver: receiver.id, argument: arg.id,
                    });
                }
                _ => return None,
            }
        }
        Some(())
    }
}
