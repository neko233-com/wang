//! Execute verified register instructions, not checked expression trees.
use super::*;
use crate::ir::register::{Op, Program, Reg};

impl<H: Host> Vm<H> {
    pub(super) fn eligible_register_program<'a>(
        &self,
        f: &'a FnDef,
        args: &[Value],
    ) -> Option<&'a Program> {
        // Watcher/reload publication and scoped schedulers have their own
        // checked epoch and statement rules. Retain their existing executor.
        if !matches!(
            self.publication_phase,
            PublicationPhase::Idle | PublicationPhase::RestartableMain
        ) || Arc::strong_count(&self.reload_slot) != 1
            || self.current_task.is_some()
            || self.cancel_flag.is_some()
            || self.fallible_task
        {
            return None;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.in_worker {
            return None;
        }
        let program = crate::ir::register_program(self.project.as_deref()?, f)?;
        if args.len() != program.params
            || program
                .kinds
                .iter()
                .zip(args)
                .any(|(kind, value)| kind.bits(value).is_none())
        {
            return None;
        }
        Some(program)
    }

    pub(super) fn invoke_register(
        &mut self,
        module: usize,
        program: &Program,
        args: &[Value],
    ) -> Result<Value, RuntimeError> {
        let frame = self.register_words.len();
        self.register_words.resize(frame + program.kinds.len(), 0);
        for (index, value) in args.iter().enumerate() {
            self.register_words[frame + index] = program.kinds[index]
                .bits(value)
                .expect("admitted scalar argument");
        }
        let outcome = self.run_register(module, program, frame);
        // Includes failures in a numeric instruction or a bridged call.
        self.register_words.truncate(frame);
        outcome
    }

    fn run_register(
        &mut self,
        module: usize,
        program: &Program,
        frame: usize,
    ) -> Result<Value, RuntimeError> {
        let mut pc = 0;
        loop {
            let op = &program.ops[pc];
            pc += 1;
            let value = |reg: Reg, span: Span| {
                program.kinds[reg.index()]
                    .value(self.register_words[frame + reg.index()])
                    .ok_or_else(|| {
                        RuntimeError::new(module, span, "invalid checked scalar register word")
                    })
            };
            match *op {
                Op::Statement(span) => self.check_cancelled(module, span)?,
                Op::EndStatement => self.observe_statement(),
                Op::Const(dst, bits) => self.register_words[frame + dst.index()] = bits,
                Op::Copy(dst, src) => {
                    self.register_words[frame + dst.index()] =
                        self.register_words[frame + src.index()]
                }
                Op::Unary {
                    dst,
                    operator,
                    input,
                } => {
                    let bits = self.register_words[frame + input.index()];
                    self.register_words[frame + dst.index()] = match operator {
                        UnOp::Neg => bits.wrapping_neg(),
                        UnOp::Not => i64::from(bits == 0),
                    };
                }
                Op::Binary {
                    dst,
                    operator,
                    left,
                    right,
                    width,
                    span,
                } => {
                    let (a, b) = (value(left, span)?, value(right, span)?);
                    let kind = program.kinds[dst.index()];
                    let ty = width.map_or_else(|| kind.ty(), crate::ir::Integer::ty);
                    // Share existing scalar arithmetic and trap handling
                    // (including signed MIN/-1). No AST dispatch or boxed slots.
                    let result = self.binary_values(module, span, operator, a, b, &ty)?;
                    self.register_words[frame + dst.index()] =
                        kind.bits(&result).ok_or_else(|| {
                            RuntimeError::new(
                                module,
                                span,
                                "checked register operation returned the wrong scalar",
                            )
                        })?;
                }
                Op::If {
                    input,
                    equals,
                    target,
                } => {
                    if (self.register_words[frame + input.index()] != 0) == equals {
                        pc = target;
                    }
                }
                Op::Jump(target) => pc = target,
                Op::RangeStart {
                    cursor,
                    limit,
                    start,
                    end,
                } => {
                    let first = self.register_words[frame + start.index()];
                    let last = self.register_words[frame + end.index()];
                    self.register_words[frame + cursor.index()] = first;
                    self.register_words[frame + limit.index()] = last;
                }
                Op::RangeCheck {
                    cursor,
                    limit,
                    exit,
                    span,
                } => {
                    if self.register_words[frame + cursor.index()]
                        < self.register_words[frame + limit.index()]
                    {
                        self.check_cancelled(module, span)?;
                    } else {
                        pc = exit;
                    }
                }
                Op::WhileHead { span, .. } => self.check_cancelled(module, span)?,
                Op::WhileCheck { header, input } => {
                    if self.register_words[frame + input.index()] == 0 {
                        let Op::WhileHead { exit, .. } = program.ops[header] else {
                            unreachable!("verified while guard")
                        };
                        pc = exit;
                    }
                }
                Op::LoopNext { header } => {
                    match program.ops[header] {
                        Op::RangeCheck { cursor, .. } => {
                            let slot = &mut self.register_words[frame + cursor.index()];
                            // This path passed the signed exclusive test. The cursor
                            // is protected and cannot be written by the body.
                            *slot = slot.wrapping_add(1);
                        }
                        Op::WhileHead { .. } => {}
                        _ => unreachable!("verified loop latch"),
                    }
                    pc = header;
                }
                Op::Call {
                    dst,
                    module: target,
                    ref name,
                    ref args,
                    span,
                } => {
                    let args = args
                        .iter()
                        .map(|&reg| value(reg, span))
                        .collect::<Result<Vec<_>, _>>()?;
                    let result = self.call_function(target, name, args, span)?;
                    self.register_words[frame + dst.index()] =
                        program.kinds[dst.index()].bits(&result).ok_or_else(|| {
                            RuntimeError::new(
                                module,
                                span,
                                "checked register call returned the wrong scalar",
                            )
                        })?;
                }
                Op::Return(reg) => return value(reg, Span::default()),
            }
        }
    }
}
