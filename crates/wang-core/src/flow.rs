//! Inspection IR: one typed statement or control decision per block.
//! Expressions remain checked expression IDs. This is not SSA or executable bytecode.
use crate::ast::{Block, Expr, Stmt};
use crate::checker::{CheckedProject, Res};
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
    fn block(
        &mut self,
        body: &Block,
        mut next: usize,
        loop_edges: Option<(usize, usize)>,
    ) -> usize {
        for stmt in body.stmts.iter().rev() {
            next = match stmt {
                Stmt::Let { init, span, .. } => self.node("bind", *span, &[init], vec![next]),
                Stmt::Assign {
                    target,
                    value,
                    span,
                    ..
                } => self.node("assign", *span, &[target, value], vec![next]),
                Stmt::Expr(e) => self.node("eval", e.span, &[e], vec![next]),
                Stmt::Spawn { call, span } => self.node("spawn", *span, &[call], vec![next]),
                Stmt::Block(child) => self.block(child, next, loop_edges),
                Stmt::Return { value, span } => {
                    self.node("return", *span, &value.iter().collect::<Vec<_>>(), vec![])
                }
                Stmt::Break(span) => self.node(
                    "break",
                    *span,
                    &[],
                    vec![loop_edges.expect("checked break").1],
                ),
                Stmt::Continue(span) => self.node(
                    "continue",
                    *span,
                    &[],
                    vec![loop_edges.expect("checked continue").0],
                ),
                Stmt::If {
                    cond,
                    then_block,
                    else_block,
                    span,
                } => {
                    let yes = self.block(then_block, next, loop_edges);
                    let no = else_block
                        .as_ref()
                        .map_or(next, |b| self.block(b, next, loop_edges));
                    self.node("branch", *span, &[cond], vec![yes, no])
                }
                Stmt::While { cond, body, span } => {
                    let head = self.node("while", *span, &[cond], vec![]);
                    let yes = self.block(body, head, Some((head, next)));
                    self.blocks[head].successors = vec![yes, next];
                    head
                }
                Stmt::For {
                    start,
                    end,
                    body,
                    span,
                    ..
                } => {
                    let head = self.node("range-test", *span, &[], vec![]);
                    let step = self.node("range-step", *span, &[], vec![head]);
                    let yes = self.block(body, step, Some((step, next)));
                    self.blocks[head].successors = vec![yes, next];
                    self.node("range-init", *span, &[start, end], vec![head])
                }
            }
        }
        next
    }
}

pub fn lower(project: &CheckedProject, body: &Block) -> Graph {
    let mut builder = Builder {
        project,
        blocks: Vec::new(),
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
    let entry = builder.block(body, end, None);
    Graph {
        entry,
        blocks: builder.blocks,
    }
}
