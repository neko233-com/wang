//! Inspection projection of the same structured statement IR consumed by
//! both execution backends. This JSON is not an execution format.
use std::collections::HashMap;

use crate::ast::{Block, Expr};
use crate::checker::{CheckedProject, Res};
use crate::ir::{Body, Jump, LoopId, Statement};
use crate::Span;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Node {
    pub op: &'static str,
    pub start: u32,
    pub end: u32,
    pub inputs: Vec<Operand>,
    pub successors: Vec<usize>,
}

#[derive(Debug, Serialize)]
pub struct Operand {
    pub expression: u32,
    pub type_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub opcode: Option<&'static str>,
    /// Decimal text avoids losing uint64 precision in JSON consumers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub constant: Option<String>,
    pub start: u32,
    pub end: u32,
}

#[derive(Debug, Serialize)]
pub struct Graph {
    pub entry: usize,
    pub blocks: Vec<Node>,
}

struct Builder<'a> {
    project: &'a CheckedProject,
    blocks: Vec<Node>,
    loop_edges: HashMap<LoopId, (usize, usize)>,
}

impl Builder<'_> {
    fn node(
        &mut self,
        op: &'static str,
        span: Span,
        inputs: &[&Expr],
        successors: Vec<usize>,
    ) -> usize {
        let id = self.blocks.len();
        let inputs = inputs
            .iter()
            .map(|expr| Operand {
                expression: expr.id,
                type_id: self.project.types[expr.id as usize].key(),
                opcode: match &self.project.resolutions[expr.id as usize] {
                    Res::Compute { op } => Some(op.opcode()),
                    Res::IntegerShift { op } => Some(op.opcode()),
                    Res::Fma32 { .. } => Some("float32.fma"),
                    Res::Simd { op } => Some(op.opcode()),
                    _ => None,
                },
                constant: match self.project.resolutions.get(expr.id as usize) {
                    Some(Res::Compute { op }) => match op.code {
                        crate::ir::Code::Constant(bits) => Some(match op.integer {
                            Some(crate::ir::Integer::Unsigned(_)) => (bits as u64).to_string(),
                            _ => bits.to_string(),
                        }),
                        _ => None,
                    },
                    _ => None,
                },
                start: expr.span.start,
                end: expr.span.end,
            })
            .collect();
        self.blocks.push(Node {
            op,
            start: span.start,
            end: span.end,
            inputs,
            successors,
        });
        id
    }

    // Reverse construction lets every normal edge point at an already-built
    // continuation. A loop reserves its condition first to allow back edges.
    fn block(&mut self, body: &Body, mut next: usize) -> usize {
        for instruction in body.instructions.iter().rev() {
            let span = instruction.span;
            next = match &instruction.op {
                Statement::Bind { init, .. } => self.node("bind", span, &[init], vec![next]),
                Statement::PropagateResult { success, operand, .. } => {
                    let passed = if success.returns() {
                        self.node("result-return-ok", span, &[], vec![])
                    } else {
                        next
                    };
                    let failure = self.node("result-return-err", span, &[], vec![]);
                    self.node("result-try", span, &[operand], vec![passed, failure])
                }
                Statement::Assign(store) => {
                    self.node("assign", span, &[&store.target, &store.rhs], vec![next])
                }
                Statement::Evaluate(expr) => self.node("eval", span, &[expr], vec![next]),
                Statement::Spawn(call) => self.node("spawn", span, &[call], vec![next]),
                Statement::Scope(child) => self.block(child, next),
                Statement::Return(value) => {
                    self.node("return", span, &value.iter().collect::<Vec<_>>(), vec![])
                }
                Statement::Jump(Jump::Break(id)) => {
                    self.node("break", span, &[], vec![self.loop_edges[id].1])
                }
                Statement::Jump(Jump::Continue(id)) => {
                    self.node("continue", span, &[], vec![self.loop_edges[id].0])
                }
                Statement::Branch {
                    condition,
                    if_true,
                    if_false,
                } => {
                    let yes = self.block(if_true, next);
                    let no = if_false.as_ref().map_or(next, |b| self.block(b, next));
                    self.node("branch", span, &[condition], vec![yes, no])
                }
                Statement::While {
                    id,
                    condition,
                    body,
                } => {
                    let head = self.node("while", span, &[condition], vec![]);
                    self.loop_edges.insert(*id, (head, next));
                    let yes = self.block(body, head);
                    self.blocks[head].successors = vec![yes, next];
                    head
                }
                Statement::Range { id, bounds, body, .. } => {
                    let head = self.node("range-test", span, &[], vec![]);
                    let step = self.node("range-step", span, &[], vec![head]);
                    self.loop_edges.insert(*id, (step, next));
                    let yes = self.block(body, step);
                    self.blocks[head].successors = vec![yes, next];
                    self.node("range-init", span, &[&bounds.start, &bounds.end], vec![head])
                }
            }
        }
        next
    }
}

pub fn lower(project: &CheckedProject, source: &Block) -> Graph {
    let body = Body::lower(project, source).expect("checked function body");
    let mut builder = Builder {
        project,
        blocks: Vec::new(),
        loop_edges: HashMap::new(),
    };
    let end = builder.node(
        "exit",
        Span {
            start: body.span.end,
            end: body.span.end,
        },
        &[],
        vec![],
    );
    let entry = builder.block(&body, end);
    Graph {
        entry,
        blocks: builder.blocks,
    }
}
