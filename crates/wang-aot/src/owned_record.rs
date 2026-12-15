//! Owned records never use the POD copy path. The private carrier has
//! [tag, 0, strong.low, strong.high]. Only checked local sites can unpack it.
use super::*;
use wang_core::ir::{OwnedInput, OwnedProjection, OwnedTransfer};

#[derive(Clone, Copy)]
pub(super) enum Cleanup {
    Fixed(Value, i64),
    // A replacement can occur on just one CFG edge. Read the current value at
    // the exit, never the SSA value that happened to initialize this binding.
    Record { declaration: u32, variable: Variable },
}

impl FnState {
    fn record_variable(&self, expression: &Expr, id: u32) -> Result<Variable, String> {
        let ExprKind::Ident(name) = &expression.kind else {
            return Err("owning record expected a local".into());
        };
        let var = self.lookup(name).ok_or("unbound owning record")?;
        if !self.drops.iter().any(|entry| {
            matches!(entry, Cleanup::Record { declaration, variable }
                if *declaration == id && *variable == var)
        }) {
            return Err("stale owning record binding".into());
        }
        Ok(var)
    }
}

fn handle(builder: &mut FunctionBuilder, packed: Value) -> Value {
    let low = builder.ins().extractlane(packed, 2);
    let high = builder.ins().extractlane(packed, 3);
    let low = builder.ins().uextend(types::I64, low);
    let high = builder.ins().uextend(types::I64, high);
    let shift = builder.ins().iconst(types::I64, 32);
    let upper = builder.ins().ishl(high, shift);
    builder.ins().bor(upper, low)
}

impl AotCompiler<'_> {
    pub(super) fn cleanup(&mut self, builder: &mut FunctionBuilder, state: &FnState, start: usize) {
        for &entry in state.drops[start..].iter().rev() {
            let (value, op) = match entry {
                Cleanup::Fixed(value, op) => (value, op),
                Cleanup::Record { variable, .. } => {
                    let current = builder.use_var(variable);
                    (handle(builder, current), 222)
                }
            };
            self.own(builder, op, value, None);
        }
    }

    pub(super) fn read_owned_record(
        &self,
        builder: &mut FunctionBuilder,
        state: &FnState,
        receiver: &Expr,
        plan: OwnedProjection,
    ) -> Result<Value, String> {
        let id = match plan {
            OwnedProjection::BorrowArc(id) | OwnedProjection::Tag(id) => id,
        };
        let raw = builder.use_var(state.record_variable(receiver, id)?);
        Ok(match plan {
            OwnedProjection::BorrowArc(_) => handle(builder, raw),
            OwnedProjection::Tag(_) => {
                let tag = builder.ins().extractlane(raw, 0);
                builder.ins().uextend(types::I64, tag)
            }
        })
    }

    fn acquire_record(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        rhs: &Expr,
        plan: OwnedTransfer<'_>,
    ) -> Result<Value, String> {
        match plan.input {
            OwnedInput::Copy { source } => {
                let raw = builder.use_var(state.record_variable(rhs, source)?);
                let owner = handle(builder, raw);
                self.own(builder, 221, owner, None);
                Ok(raw)
            }
            OwnedInput::New { tag, owner, retained } => {
                // Keep the old cleanup active across every fallible expression.
                // Once the new strong is acquired, only infallible packing remains.
                let n = self.expr(builder, state, tag)?;
                let raw = self.expr(builder, state, owner)?;
                if builder.func.dfg.value_type(n) != types::I64
                    || builder.func.dfg.value_type(raw) != types::I64
                {
                    return Err("invalid owning record input carrier".into());
                }
                let ptr = if retained.is_some() {
                    self.own(builder, 221, raw, None)
                } else {
                    raw
                };
                let shift = builder.ins().iconst(types::I64, 32);
                let high = builder.ins().ushr(ptr, shift);
                let low = builder.ins().ireduce(types::I32, ptr);
                let high = builder.ins().ireduce(types::I32, high);
                let id = builder.ins().ireduce(types::I32, n);
                let packed = zero_value(builder, types::I32X4);
                let packed = builder.ins().insertlane(packed, id, 0);
                let packed = builder.ins().insertlane(packed, low, 2);
                Ok(builder.ins().insertlane(packed, high, 3))
            }
        }
    }

    pub(super) fn bind_owned_record(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        name: &str,
        init: &Expr,
        plan: OwnedTransfer<'_>,
    ) -> Result<(), String> {
        let declaration = plan.destination;
        let value = self.acquire_record(builder, state, init, plan)?;
        let variable = state.bind_typed(builder, name, ClTy::I32x4, self.expr_type(init.id)?);
        builder.def_var(variable, value);
        state.drops.push(Cleanup::Record { declaration, variable });
        Ok(())
    }

    pub(super) fn replace_owned_record(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        store: &Store,
        plan: OwnedTransfer<'_>,
    ) -> Result<(), String> {
        let var = state.record_variable(&store.target, plan.destination)?;
        let next = self.acquire_record(builder, state, &store.rhs, plan)?;
        let previous = builder.use_var(var);
        let owner = handle(builder, previous);
        builder.def_var(var, next);
        self.own(builder, 222, owner, None);
        Ok(())
    }
}
