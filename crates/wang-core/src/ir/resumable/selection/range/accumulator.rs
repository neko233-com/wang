//! One writable spill. A Store's checked destination is separate from its
//! value operands: even plain assignment needs the exact outer local.
use super::*;
use crate::ir::{StoreValue, Update};
use crate::types::UIntTy;

pub(super) const BYTE: Type = Type::UInt(UIntTy::U8);

#[derive(Clone, Copy)]
pub(super) enum Accumulator {
    Byte,
    Signed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Writeback {
    pub(super) target: LoopId,
    pub(super) condition: ExprId,
    pub(super) writes: Vec<Write>,
    arithmetic: Arithmetic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Write {
    pub(super) declaration: ExprId,
    pub(super) target: ExprId,
    pub(super) update: Update,
    pub(super) rhs: ExprId,
}

// Do not let a source edit change the value path under matching IDs.
// In particular the dividing helper returns zero only on its true arm.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Arithmetic {
    Byte {
        seed: u8,
        delta: u8,
        addend: u8,
        fault_index: i64,
    },
    Signed {
        addend: i64,
        stop: i64,
        print_offset: i64,
        expected: i64,
    },
}

impl Accumulator {
    pub(super) fn guard(self) -> usize {
        match self {
            Self::Byte => 7,
            Self::Signed => 5,
        }
    }

    pub(super) fn source(
        worker: &FnDef,
        src: &[Stmt],
        ordinal: usize,
        counter: &str,
        repeat: &[Stmt],
    ) -> Option<Self> {
        let (mode, locals) = match (worker.params.len(), ordinal, repeat) {
            (
                4,
                4,
                [_, _, _, Stmt::Expr(_), Stmt::Assign { .. }, Stmt::Assign { .. }, Stmt::Assign { .. }, _, Stmt::Assign { .. }, Stmt::Expr(_)],
            ) => (Self::Byte, 3),
            (3, 5, [_, _, Stmt::Expr(_), Stmt::Assign { .. }, Stmt::Expr(_), _, Stmt::Expr(_)]) => {
                (Self::Signed, 2)
            }
            _ => return None,
        };
        let Stmt::If {
            then_block,
            else_block: None,
            ..
        } = &repeat[mode.guard()]
        else {
            return None;
        };
        let (
            Stmt::Let {
                name,
                mutable: true,
                ty: None,
                ..
            },
            prefix,
        ) = src[..ordinal].split_last()?
        else {
            return None;
        };
        let mut root = worker
            .params
            .iter()
            .map(|(n, _)| n.as_str())
            .collect::<BTreeSet<_>>();
        if root.len() != worker.params.len()
            || !straight(&mut root, prefix)
            || !root.insert(name.as_str())
            || !matches!(then_block.stmts.as_slice(), [Stmt::Break(_)])
        {
            return None;
        }
        // Unlike an immutable payload, this writable binding must not be
        // shadowed by the counter, delivery, projection or temporary owner.
        let mut inner = root.clone();
        (inner.insert(counter)
            && straight(&mut inner, &repeat[..locals])
            && straight(&mut root, &src[ordinal + 1..]))
        .then_some(mode)
    }

    pub(super) fn inspect<'a>(
        self,
        p: &CheckedProject,
        worker: &FnDef,
        plan: &ContinuationPlan,
        body: &'a Body,
        stages: &mut [Trace; 3],
    ) -> Option<(ExprId, ExprId, Effects)> {
        let [first, step, last] = &plan.sites[..] else {
            return None;
        };
        let [enter, each, finish] = stages;
        let (start, prefix) = projection(p, worker, plan, first, body, enter)?;
        let (ready, iteration) = projection(p, worker, plan, step, body, each)?;
        let (done, [must, output]) = projection(p, worker, plan, last, body, finish)? else {
            return None;
        };
        let (init, prefix) = prefix.split_last()?;
        let (sum, seed) = binding(init)?;
        let index = &plan.spills[0].binding;
        let accumulator = plan.spills.last()?;
        if start != plan.spills[1].binding
            || sum != accumulator.binding
            || !accumulator.mutable
            || plan.counted_loop.as_ref()?.break_at != Some(self.guard())
        {
            return None;
        }
        let target = step.loop_break_target(body, self.guard())?;
        let Statement::Branch { condition, .. } = &step.instructions(body)?.get(self.guard())?.op
        else {
            return None;
        };
        let mut check = None;
        let mut writes = Vec::new();
        let mut write = |trace: &mut Trace, item: &'a Instruction, update| -> Option<&'a Expr> {
            let Statement::Assign(store) = &item.op else {
                return None;
            };
            let ty = &accumulator.ty;
            if store.ty != *ty
                || store.update != update
                || p.types.get(store.rhs.id as usize) != Some(ty)
                || !matches!(store.destination(), Place::Local(local) if local == sum)
            {
                return None;
            }
            trace.local(p, &store.target, ty, sum)?;
            // Compound reads happen before the RHS. Set has no implicit
            // read; its only input is the checked call below.
            let rhs = match store.value_plan() {
                StoreValue::Set(value) if update == Update::Set => value,
                StoreValue::Compound {
                    read,
                    operator,
                    rhs,
                } if read.id == store.target.id && update == Update::Compound(operator) => rhs,
                _ => return None,
            };
            writes.push(Write {
                declaration: seed.id,
                target: store.target.id,
                update,
                rhs: rhs.id,
            });
            Some(rhs)
        };
        let add = Update::Compound(BinOp::Add);
        let (index_use, arithmetic) = match (self, prefix, iteration) {
            (
                Self::Byte,
                [owner],
                [temporary, verify, delta, advance, divide, _, suffix, print],
            ) => {
                let (held, clone) = binding(owner)?;
                let (local, copy) = binding(temporary)?;
                if held != plan.spills[2].binding {
                    return None;
                }
                enter.arc(p, clone, "Clone", &worker.params.get(3)?.0)?;
                let (initial, initial_key) = enter.byte_constant(p, seed)?;
                each.arc(p, copy, "Clone", held)?;
                each.check_flag(p, eval(verify)?, ready, &mut check)?;
                let rhs = write(each, delta, add)?;
                let (increment, delta_key) = each.byte_constant(p, rhs)?;
                if initial_key == delta_key {
                    return None;
                }
                let rhs = write(each, advance, Update::Set)?;
                let addend = each.byte_advance(p, rhs, sum)?;
                let rhs = write(each, divide, Update::Compound(BinOp::Div))?;
                let fault_index = each.byte_divisor(p, rhs, local, index)?;
                let cursor = each.byte_stop(p, condition, index, local)?;
                let rhs = write(each, suffix, add)?;
                if each.byte_constant(p, rhs)? != (increment, delta_key) {
                    return None;
                }
                each.print_number(p, eval(print)?, &BYTE, sum)?;
                finish.check_booleans(p, eval(must)?, start, done, &mut check)?;
                finish.print_number(p, eval(output)?, &BYTE, sum)?;
                (
                    cursor,
                    Arithmetic::Byte {
                        seed: initial,
                        delta: increment,
                        addend,
                        fault_index,
                    },
                )
            }
            (Self::Signed, [verify, message], [test, assign, print, _, suffix]) => {
                enter.check_flag(p, eval(verify)?, start, &mut check)?;
                enter.print(p, eval(message)?)?;
                if !matches!(seed.kind, ExprKind::Int(0))
                    || !matches!(p.resolutions.get(seed.id as usize), Some(Res::None))
                    || settle_literal(p.types.get(seed.id as usize)?.clone()) != INDEX
                {
                    return None;
                }
                enter.ids.push(seed.id);
                each.check_flag(p, eval(test)?, ready, &mut check)?;
                let rhs = write(each, assign, add)?;
                let addend = each.signed_add(p, rhs, index)?;
                each.print_number(p, eval(print)?, &INDEX, index)?;
                let (cursor, stop) = each.signed_condition(p, condition, index)?;
                let print_offset = each.range_offset(p, eval(suffix)?, index, IntTy::I32)?;
                let expected = finish.check_signed_sum(p, eval(must)?, done, sum, &mut check)?;
                finish.print(p, eval(output)?)?;
                (
                    cursor,
                    Arithmetic::Signed {
                        addend,
                        stop,
                        print_offset,
                        expected,
                    },
                )
            }
            _ => return None,
        };
        Some((
            seed.id,
            index_use,
            Effects::Accumulated(Writeback {
                target,
                condition: condition.id,
                writes,
                arithmetic,
            }),
        ))
    }
}
