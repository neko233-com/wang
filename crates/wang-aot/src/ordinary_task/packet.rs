//! Private versioned handoff. No CLI/environment switch; only a fresh,
//! explicitly configured self-linked Win64 native test compiler can bind it.
use super::{packet_sites::PacketRoots, InvocationPlan};
use cranelift_module::Module;
use crate::{types, AotCompiler, FuncId, FunctionBuilder, FnState, InstBuilder, IntCC, RuntimeId, Value};
use std::collections::HashMap;
use wang_core::checker::CheckedProject;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Thunk {
    Raw,
    PacketV1,
}

#[derive(Clone, Copy)]
pub(crate) struct Imports {
    allocate: RuntimeId,
    consume: RuntimeId,
    // Per-call site, never cached in the worker trampoline.
    case_kind: Option<i64>,
    worker_error: Option<RuntimeId>,
}

impl Imports {
    pub(crate) fn takes_token(self) -> bool { self.case_kind == Some(1) }
}

pub(crate) struct Packets {
    roots: PacketRoots,
    #[cfg(test)]
    pub(super) cases: Option<super::case_domain::CaseRoots>,
    imports: Option<Imports>,
    // A worker may also be launched through an unproved site in this object.
    // A (ptr, i32) entry must never alias its existing (ptr) trampoline.
    pub(crate) thunks: HashMap<String, FuncId>,
}

impl Packets {
    pub(crate) fn bound(&self) -> bool {
        self.imports.is_some()
    }

    pub(crate) fn new(program: &CheckedProject, entries: &[(String, String)]) -> Result<Box<Self>, String> {
        Ok(Box::new(Self {
            roots: PacketRoots::checked(program, entries)?,
            #[cfg(test)]
            cases: None,
            imports: None,
            thunks: HashMap::new(),
        }))
    }
}

impl AotCompiler<'_> {
    pub(crate) fn packet_imports(
        &mut self,
        plan: &InvocationPlan<'_>,
    ) -> Result<Option<Imports>, String> {
        let Some(packets) = &self.packets else { return Ok(None) };
        #[cfg(test)]
        let certified = if let Some(cases) = &packets.cases {
            if let Some((consume, kind, worker_error)) = cases.route(self.program, plan)? {
                return Ok(Some(Imports {
                    allocate: self.hosted_import("wang_task_packet_new_v1", &[types::I64; 6], &[types::I64])?,
                    consume, case_kind: Some(kind), worker_error,
                }));
            }
            true
        } else { false };
        #[cfg(not(test))]
        let certified = false;
        if !certified && !packets.roots.admits(self.program, plan) {
            return Ok(None);
        }
        if let Some(imports) = packets.imports {
            return Ok(Some(imports));
        }
        let imports = Imports {
            allocate: self.hosted_import("wang_task_packet_new_v1", &[types::I64; 6], &[types::I64])?,
            consume: self.hosted_import("wang_task_consume_v1", &[types::I64], &[types::I64])?,
            case_kind: None, worker_error: None,
        };
        self.packets.as_mut().unwrap().imports = Some(imports);
        Ok(Some(imports))
    }

    pub(super) fn require_packet_value(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &FnState,
        value: Value,
        message: &str,
        worker_error: Option<RuntimeId>,
    ) -> Result<(), String> {
        let exit = state.cancel_block.or(state.test_init_exit).ok_or("missing packet test exit")?;
        let missing = builder.ins().icmp_imm_s(IntCC::Equal, value, 0);
        let failed = builder.create_block();
        let valid = builder.create_block();
        builder.ins().brif(missing, failed, &[], valid, &[]);
        builder.switch_to_block(failed);
        if let Some(hook) = worker_error {
            // Scoped launch inside a checked parent. Never enter wang_fail:
            // this is a worker failure or a closure refusal, not a root error.
            self.call_runtime(builder, hook, &[]);
        } else {
            self.emit_fail(builder, message)?;
        }
        self.cleanup(builder, state, 0);
        builder.ins().jump(exit, &[]);
        builder.switch_to_block(valid);
        Ok(())
    }

    pub(crate) fn stage_packet_arc(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        claim: Value,
    ) -> Result<(), String> {
        self.require_packet_value(builder, state, claim, "cannot acquire Task invocation argument", None)?;
        state.drops.push((claim, 222));
        Ok(())
    }

    pub(crate) fn consume_packet(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        imports: Imports,
        key: &str,
        mut args: Vec<Value>,
        prefix: usize,
        token: Option<Value>,
    ) -> Result<Value, String> {
        let thunk = self.task_thunk(key, Thunk::PacketV1)?;
        let local = self.module.declare_func_in_func(thunk, builder.func);
        let entry = builder.ins().func_addr(types::I64, local);
        args.push(entry); // count, four fixed slots, generated (packet, run) entry
        let packet = self.call_runtime(builder, imports.allocate, &args)
            .ok_or("missing invocation packet allocation result")?;
        self.require_packet_value(builder, state, packet, "cannot allocate Task invocation packet", imports.worker_error)?;

        // Nothing that can fail at runtime intervenes. The worker may complete
        // before consume returns, even when the caller has not seen a receipt.
        state.drops.truncate(prefix);
        let task = if let Some(kind) = imports.case_kind {
            let mode = builder.ins().iconst(types::I64, kind);
            let tok = token.unwrap_or_else(|| builder.ins().iconst(types::I64, 0));
            self.call_runtime(builder, imports.consume, &[packet, mode, tok])
        } else {
            self.call_runtime(builder, imports.consume, &[packet])
        }.ok_or("missing invocation handoff result")?;
        self.require_packet_value(builder, state, task, "cannot allocate Task receipt", imports.worker_error)?;
        Ok(task)
    }
}
