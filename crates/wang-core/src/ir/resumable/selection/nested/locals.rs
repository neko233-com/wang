//! Capture the binding selected by each local read, not just the
//! spelling. Uses in an initializer precede insertion of the new binding.
#[cfg(test)]
mod tests;
use super::*;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Local {
    region: ResumeRegion,
    name: String,
    init: ExprId,
    pc: ResumePc,
    ordinal: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    Capture(usize),
    Init(ExprId),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Catalogue {
    locals: Vec<Local>,
    reads: Vec<(ExprId, Origin)>,
    spill_sources: Vec<ExprId>,
}

impl Catalogue {
    fn visible(&self, region: ResumeRegion, name: &str) -> Option<&Local> {
        self.locals
            .iter()
            .rev()
            .find(|v| v.name == name && v.region.contains(region))
    }

    pub(super) fn inspect(
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
        body: &Body,
        owned: bool,
    ) -> Option<Self> {
        let mut book = Self::default();
        let params = worker
            .params
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.as_str(), i))
            .collect::<BTreeMap<_, _>>();
        if params.len() != worker.params.len() {
            return None;
        }
        for site in &plan.sites {
            let mut bits = site.new_spill_mask;
            let inspect = |book: &mut Self, e: &Expr| {
                visit(p, e, &mut |read, name| {
                    let origin = if let Some(v) = book.visible(site.region, name) {
                        if v.pc != site.pc {
                            let bit =
                                1i64 << book.spill_sources.iter().position(|id| *id == v.init)?;
                            if site.incoming_mask & bit == 0 {
                                return None;
                            }
                        }
                        Origin::Init(v.init)
                    } else {
                        Origin::Capture(*params.get(name)?)
                    };
                    book.reads.push((read, origin));
                    Some(())
                })
            };
            for (i, op) in site.instructions(body)?.iter().enumerate() {
                let (name, init) = match &op.op {
                    Statement::Bind { name, init } => (name, init),
                    Statement::Evaluate(e) => {
                        inspect(&mut book, e)?;
                        continue;
                    }
                    _ => return None,
                };
                inspect(&mut book, init)?;
                let shadow = match (owned, site.pc.number(), i) {
                    (true, 2, 2) => Some((1, 3)),
                    (true, 3, 3) => Some((2, 2)),
                    _ => None,
                };
                let previous = book
                    .visible(site.region, name)
                    .map(|v| (v.pc.number(), v.ordinal));
                if params.contains_key(name.as_str()) || previous != shadow {
                    return None;
                }
                book.locals.push(Local {
                    region: site.region,
                    name: name.clone(),
                    init: init.id,
                    pc: site.pc,
                    ordinal: i,
                });
                // PC-local nominal deliveries and ephemeral clones never
                // cross an edge. Ordinary writes retain their exact slot.
                if bits != 0 && i != 0 {
                    let index = bits.trailing_zeros() as usize;
                    let spill = plan.spills.get(index)?;
                    if index != book.spill_sources.len()
                        || spill.region != site.region
                        || &spill.binding != name
                    {
                        return None;
                    }
                    bits &= bits - 1;
                    book.spill_sources.push(init.id);
                }
            }
            if bits != 0 {
                return None;
            }
            if let ResumeEdge::Select { branch, .. } = site.edge {
                inspect(&mut book, site.condition(body, branch)?)?;
            }
        }
        (book.spill_sources.len() == plan.spills.len()).then_some(book)
    }
}

// This walks operands of already-proved effects, never arbitrarily permits
// their evaluation. Nominal match arms are proved literal by projection().
fn visit(
    p: &CheckedProject,
    e: &Expr,
    read: &mut impl FnMut(ExprId, &str) -> Option<()>,
) -> Option<()> {
    match &e.kind {
        ExprKind::Ident(name) if matches!(p.resolutions.get(e.id as usize), Some(Res::None)) => {
            read(e.id, name)?
        }
        ExprKind::Await(inner) | ExprKind::Match { subject: inner, .. } => visit(p, inner, read)?,
        ExprKind::Binary { left, right, .. } => {
            visit(p, left, read)?;
            visit(p, right, read)?;
        }
        ExprKind::Call { args, .. } => {
            let call = Call::lower(e, p.resolutions.get(e.id as usize)?)?;
            if let CallTarget::BuiltinMethod { receiver, .. } = call.target {
                visit(p, receiver, read)?;
            }
            for arg in args {
                visit(p, arg, read)?;
            }
        }
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_) => (),
        _ => return None,
    }
    Some(())
}
