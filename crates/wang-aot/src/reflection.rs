//! Cranelift emission of shared metadata projections.
use super::*;
use wang_core::reflection::{Answer, Projection};

mod nominal;
#[cfg(test)]
mod field_target_tests;
#[cfg(test)]
mod class_target_tests;

// Binary format shared with wang_meta_find in runtime_types.c:
// width, normalize-key, then rows of width length-prefixed strings and
// one length-prefixed answer. A list payload is a sequence of such strings.
fn field(out: &mut Vec<u8>, bytes: &[u8]) -> Result<(), String> {
    let len = u32::try_from(bytes.len()).map_err(|_| "AOT reflection field exceeds 4 GiB")?;
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(bytes);
    Ok(())
}

fn encode(plan: &Projection) -> Result<Vec<u8>, String> {
    let mut bytes = vec![plan.dynamic.len() as u8, u8::from(plan.normalize_last)];
    for row in &plan.rows {
        for name in &row.selectors {
            field(&mut bytes, name.as_bytes())?;
        }
        match &row.answer {
            Answer::Text(s) => field(&mut bytes, s.as_bytes())?,
            Answer::Flag(true) => field(&mut bytes, &[])?,
            Answer::Flag(false) => return Err("unexpected false reflection row".into()),
            Answer::Names(names) => {
                let mut payload = Vec::new();
                for name in names { field(&mut payload, name.as_bytes())?; }
                field(&mut bytes, &payload)?;
            }
        }
    }
    Ok(bytes)
}

impl AotCompiler<'_> {
    pub(super) fn require_metadata(&self, module: usize, key: &str, op: &str, target: &Expr)
        -> Result<(), String>
    {
        if let Some(excluded) = self.pruned_modules.get(&module) {
            return Err(format!(
                "E_TRIM_REFLECTION: {op} at bytes {}..{} requires {key} in pruned module `{excluded}`",
                target.span.start, target.span.end
            ));
        }
        Ok(())
    }

    fn static_answer(&mut self, builder: &mut FunctionBuilder, answer: &Answer) -> Result<Value, String> {
        match answer {
            Answer::Text(text) => self.make_string(builder, text.as_bytes()),
            Answer::Flag(value) => Ok(builder.ins().iconst(types::I8, i64::from(*value))),
            Answer::Names(names) => {
                let list = self.call_runtime(builder, self.runtime.list_new, &[])
                    .ok_or("AOT list_new returned no handle")?;
                for name in names {
                    let text = self.make_string(builder, name.as_bytes())?;
                    self.call_runtime(builder, self.runtime.list_push, &[list, text]);
                }
                Ok(list)
            }
        }
    }

    pub(super) fn metadata_call(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        op: &str,
        args: &[Expr],
        plan: Projection,
    ) -> Result<Value, String> {
        for source in &plan.sources {
            self.require_metadata(source.module, &source.key, op, &args[0])?;
            self.metadata.targets.insert(format!("{}:{}", source.kind, source.key));
        }
        let mut values = Vec::with_capacity(4);
        for &index in &plan.dynamic {
            values.push(self.expr(builder, state, &args[index])?);
        }
        if let Some(answer) = plan.constant() {
            self.metadata.folded_calls += 1;
            return self.static_answer(builder, answer);
        }

        self.metadata.dynamic_calls += 1;
        if !plan.ambiguous_targets.is_empty() {
            // The first selector alone determines class ambiguity, after
            // evaluating every dynamic operand once, in source order.
            let message = if op.starts_with("Reflect.Field") {
                wang_core::reflection::AMBIGUOUS_FIELD_TARGET
            } else {
                wang_core::reflection::AMBIGUOUS_CLASS_TARGET
            };
            if plan.dynamic.first() != Some(&0) {
                return Err(message.into());
            }
            let mut bytes = vec![1, 0]; // one column, no numeric normalization
            for alias in &plan.ambiguous_targets {
                field(&mut bytes, alias.as_bytes())?;
                field(&mut bytes, &[])?;
            }
            let hit = self.metadata_find(builder, bytes, plan.ambiguous_targets.len(), vec![values[0]])?;
            let conflict = builder.ins().icmp_imm_s(IntCC::NotEqual, hit, 0);
            let failed = builder.create_block();
            let next = builder.create_block();
            builder.ins().brif(conflict, failed, &[], next, &[]);
            builder.switch_to_block(failed);
            self.emit_checked_task_failure(builder, state, message)?;
            self.emit_fail(builder, message)?;
            self.emit_test_failure_check(builder, state)?;
            builder.ins().trap(cranelift_codegen::ir::TrapCode::user(1).expect("valid trap code"));
            builder.switch_to_block(next);
            if plan.rows.is_empty() {
                return self.static_answer(builder, &plan.fallback);
            }
        }
        let hit = self.metadata_find(builder, encode(&plan)?, plan.rows.len(), values)?;
        let decode = match plan.fallback {
            Answer::Flag(_) => return Ok(builder.ins().icmp_imm_s(IntCC::NotEqual, hit, 0)),
            Answer::Text(_) => self.runtime.meta_text,
            Answer::Names(_) => self.runtime.meta_names,
        };
        self.call_runtime(builder, decode, &[hit]).ok_or_else(|| "AOT metadata decode failed".into())
    }

    fn metadata_find(
        &mut self,
        builder: &mut FunctionBuilder,
        bytes: Vec<u8>,
        rows: usize,
        mut values: Vec<Value>,
    ) -> Result<Value, String> {
        let len = bytes.len();
        let id = if let Some(&id) = self.meta_tables.get(&bytes) {
            id
        } else {
            let name = format!(".wang.meta.{}", self.meta_tables.len());
            let id = self.module.declare_data(&name, Linkage::Local, false, false)
                .map_err(|e| format!("cannot declare metadata projection: {e}"))?;
            let mut data = DataDescription::new();
            data.define(bytes.clone().into_boxed_slice());
            self.module.define_data(id, &data)
                .map_err(|e| format!("cannot emit metadata projection: {e}"))?;
            self.meta_tables.insert(bytes, id);
            self.metadata.table_bytes += len;
            self.metadata.rows += rows;
            id
        };
        let global = self.module.declare_data_in_func(id, builder.func);
        let ptr = self.module.target_config().pointer_type();
        let table = builder.ins().symbol_value(ptr, global);
        let size = builder.ins().iconst(types::I64, len as i64);
        values.resize_with(4, || builder.ins().iconst(ptr, 0));
        self.call_runtime(builder, self.runtime.meta_find,
            &[table, size, values[0], values[1], values[2], values[3]])
            .ok_or_else(|| "AOT metadata lookup returned no value".into())
    }
}
