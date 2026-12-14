//! Private two-cut signed-child protocol. The existing bit-39 target
//! identifies an IR family, never an ABI nor authority to enter a worker.
use super::*;
use wang_core::ir::{ChildPolicy, ChildStart, ResumeRegion, MAX_CHILD_SPILLS, RESUME_SLOTS};

mod lower;

const _: () = assert!(MAX_CHILD_SPILLS == 10 && RESUME_SLOTS == 4);
const LOW: i64 = (1 << MAX_CHILD_SPILLS) - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SerialLayout {
    shape: [i64; 2],
    carry: i64,
    kill: i64,
    birth: i64,
    ids: i64,
}

fn bool_mask(child: &ChildStart) -> i64 {
    let mut mask = 0;
    for slot in 0..MAX_CHILD_SPILLS {
        if child.live_at(slot).is_some_and(|d| d.ty == Type::Bool) {
            mask |= 1 << slot;
        }
    }
    mask
}

fn shape(child: &ChildStart, captures: usize) -> Result<i64, String> {
    let mask = child.live_mask();
    if mask & !LOW != 0 || mask.count_ones() as usize != child.live().len() {
        return Err("invalid serial live mask".into());
    }
    let mut entries = child.live().iter();
    for i in 0..MAX_CHILD_SPILLS {
        let saved = child.live_at(i);
        if saved.is_some() != (mask & (1 << i) != 0) {
            return Err("serial live identity does not match occupied slot".into());
        }
        if let Some(def) = saved {
            if Some(def) != entries.next() || (def.ty != I32 && def.ty != Type::Bool) {
                return Err("unsupported serial scalar or definition order".into());
            }
        }
    }
    Ok(mask | (bool_mask(child) << 10) | ((captures as i64) << 20))
}

impl AotCompiler<'_> {
    pub(crate) fn serial_layout(
        &self,
        worker: &FnDef,
        plan: &ContinuationPlan,
    ) -> Result<SerialLayout, String> {
        let [a, b] = plan.sites.as_slice() else {
            return Err("serial observer requires exactly two child sites".into());
        };
        let first = plan.child_site(a.pc).ok_or("missing first serial site")?;
        let second = plan.child_site(b.pc).ok_or("missing second serial site")?;
        let edge = plan.child_edge(a.pc, b.pc).ok_or("missing serial edge")?;
        let captures = match (worker.params.as_slice(), plan.slots.as_slice()) {
            ([(_, input)], [ResumeSlot::Scalar]) if *input == I32 => 1,
            (
                [(_, input), (_, Type::Channel(inner))],
                [ResumeSlot::Scalar, ResumeSlot::Channel],
            ) if *input == I32 && **inner == I32 => 2,
            _ => return Err("unsupported serial captures".into()),
        };
        if !TYPED_ASYNC_ENABLED
            || !worker.is_async
            || worker.ret != Type::Void
            || !self.program.may_unwind_fallible_task(&worker.key)
            || plan.child_start.as_ref() != Some(first)
            || !first.matches(self.program, worker, plan)
            || !second.matches(self.program, worker, plan)
            || plan.unit_await.is_some()
            || plan.counted_loop.is_some()
            || plan.deadline_start.is_some()
            || a.pc != ResumePc::FIRST
            || b.pc.number() != 2
            || !matches!(a.edge,ResumeEdge::Jump(pc) if pc==b.pc)
            || !matches!(b.edge, ResumeEdge::Stop)
            || !matches!(edge.policy, ChildPolicy::AfterExhaustiveMatch)
            || first.await_id == second.await_id
            || a.await_id != first.await_id
            || b.await_id != second.await_id
            || plan.packed_targets() != RESUME_PRODUCED_I32
            || plan.packed_edges() != 2
            || plan.sites.iter().any(|s| {
                s.region != ResumeRegion::ROOT
                    || s.alternate_task.is_some()
                    || s.writeback_mask != 0
            })
        {
            return Err("invalid checked serial continuation".into());
        }

        let shape = [shape(first, captures)?, shape(second, captures)?];
        let (carry, kill, birth) = (edge.carry_mask, edge.kill_mask, edge.birth_mask);
        if carry & (kill | birth) != 0
            || (carry | kill) != first.live_mask()
            || (carry | birth) != second.live_mask()
            || a.incoming_mask != first.live_mask()
            || a.outgoing_mask != second.live_mask()
            || a.new_spill_mask != birth
            || b.incoming_mask != second.live_mask()
            || b.outgoing_mask != second.live_mask()
            || b.new_spill_mask != 0
        {
            return Err("serial carry/kill/birth or site mask mismatch".into());
        }
        for slot in 0..MAX_CHILD_SPILLS {
            let same = first
                .live_at(slot)
                .is_some_and(|d| Some(d) == second.live_at(slot));
            if same != (carry & (1 << slot) != 0) {
                return Err("serial edge changed a carried definition".into());
            }
        }
        let body = executable_body(self.program, worker)
            .map_err(|e| e.to_string())?
            .ok_or("missing serial observer body")?;
        first.prefix(body).ok_or("missing first serial prefix")?;
        for child in [first, second] {
            let arg = child.argument(body).ok_or("missing serial operand")?;
            let op = body
                .instructions
                .get(child.ordinal())
                .ok_or("serial producer outside body")?;
            let Statement::Bind { name, init } = &op.op else {
                return Err("serial producer is not bound".into());
            };
            let call = self.call_plan(init)?;
            let CallTarget::Function {
                module,
                name: callee,
                is_extern: false,
            } = call.target
            else {
                return Err("serial target must be a checked private function".into());
            };
            let start = self
                .program
                .async_start(init.id)
                .ok_or("unknown serial start")?;
            let leaf = self
                .program
                .functions
                .get(&child.target)
                .ok_or("unknown serial leaf")?;
            if name != &child.binding
                || init.id != child.producer
                || !matches!(call.arguments(),[actual] if actual.id==arg.id)
                || self.expr_type(arg.id)? != I32
                || child.target != format!("m{module}::{callee}")
                || start.result != AsyncOutput::Int32
                || start.target != child.target
                || !self.program.is_async_producer(&leaf.key)
                || !leaf.is_async
                || leaf.ret != I32
                || !matches!(leaf.params.as_slice(),[(_,t)] if *t==I32)
                || !self.program.may_unwind_fallible_task(&leaf.key)
            {
                return Err("serial producer target, identity or signature mismatch".into());
            }
        }
        Ok(SerialLayout {
            shape,
            carry,
            kill,
            birth,
            ids: (first.await_id as i64) | ((second.await_id as i64) << 32),
        })
    }

    pub(crate) fn emit_serial_start(
        &mut self,
        b: &mut FunctionBuilder,
        key: &str,
        layout: SerialLayout,
        a0: Value,
        a1: Value,
    ) -> Result<Value, String> {
        let id = self.serial_thunk(key)?;
        let callback = self.module.declare_func_in_func(id, b.func);
        let entry = b.ins().func_addr(types::I64, callback);
        let [s1, s2, carry, kill, birth, ids] = [
            layout.shape[0],
            layout.shape[1],
            layout.carry,
            layout.kill,
            layout.birth,
            layout.ids,
        ]
        .map(|v| b.ins().iconst(types::I64, v));
        self.call_runtime(
            b,
            self.runtime.task_start_serial,
            &[entry, s1, s2, carry, kill, birth, a0, a1, ids],
        )
        .ok_or_else(|| "missing serial registration result".into())
    }
}
