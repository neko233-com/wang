//! Lower named query callbacks to direct calls, without boxing function values.
use super::*;

/// Emit a counted loop; a nonempty result from the body is its early-exit flag.
fn indices(
    b: &mut FunctionBuilder,
    len: Value,
    body: impl FnOnce(&mut FunctionBuilder, Value, Block) -> Result<Option<Value>, String>,
) -> Result<(), String> {
    let header = b.create_block();
    let visit = b.create_block();
    let done = b.create_block();
    b.append_block_param(header, types::I64);
    let zero = b.ins().iconst(types::I64, 0);
    b.ins().jump(header, &[BlockArg::Value(zero)]);
    b.switch_to_block(header);
    let index = b.block_params(header)[0];
    let more = b.ins().icmp(IntCC::UnsignedLessThan, index, len);
    b.ins().brif(more, visit, &[], done, &[]);
    b.switch_to_block(visit);
    let stop = body(b, index, done)?;
    let one = b.ins().iconst(types::I64, 1);
    let next = b.ins().iadd(index, one);
    if let Some(stop) = stop {
        b.ins()
            .brif(stop, done, &[], header, &[BlockArg::Value(next)]);
    } else {
        b.ins().jump(header, &[BlockArg::Value(next)]);
    }
    b.switch_to_block(done);
    Ok(())
}

impl AotCompiler<'_> {
    pub(super) fn linq_method(
        &mut self,
        b: &mut FunctionBuilder,
        name: &str,
        receiver: Value,
        recv_ty: &Type,
        args: &[Expr],
    ) -> Result<Value, String> {
        let (Type::List(inner) | Type::ReadOnlyList(inner) | Type::Array(inner)) = recv_ty else {
            return Err(format!("AOT invalid sequence receiver `{recv_ty}`"));
        };
        let len = self
            .call_runtime(b, self.runtime.list_len, &[receiver])
            .unwrap();
        if args.is_empty() && name == "Count" {
            return Ok(len);
        }
        let zero = b.ins().iconst(types::I64, 0);
        if args.is_empty() && name == "First" {
            let empty = b.ins().icmp(IntCC::Equal, len, zero);
            let fail = b.create_block();
            let get = b.create_block();
            let done = b.create_block();
            b.append_block_param(done, types::I64);
            b.ins().brif(empty, fail, &[], get, &[]);
            b.switch_to_block(fail);
            self.emit_fail(b, "`first` on an empty list")?;
            b.ins().jump(done, &[BlockArg::Value(zero)]);
            b.switch_to_block(get);
            let slot = self
                .call_runtime(b, self.runtime.list_get, &[receiver, zero])
                .unwrap();
            b.ins().jump(done, &[BlockArg::Value(slot)]);
            b.switch_to_block(done);
            let result = b.block_params(done)[0];
            return Ok(self.value_from_slot(b, result, inner));
        }
        let key = args
            .first()
            .and_then(|arg| self.fn_key_of(arg))
            .ok_or_else(|| format!("AOT `{name}` requires a named function"))?;
        let (id, sig) = self
            .funcs
            .get(&key)
            .cloned()
            .ok_or_else(|| format!("AOT callback `{key}` was not compiled"))?;
        if sig.params.len() != 1 || sig.returns.len() != 1 {
            return Err(format!(
                "AOT callback `{key}` must take and return one value"
            ));
        }
        let callee = self.module.declare_func_in_func(id, b.func);

        // The VM takes a shallow snapshot before invoking callbacks, including
        // callbacks which mutate the original collection through a global alias.
        let width = b.ins().iconst(types::I64, 8);
        let size = b.ins().imul(len, width);
        let nonempty = b.ins().icmp(IntCC::NotEqual, len, zero);
        let size = b.ins().select(nonempty, size, width);
        let snapshot = self
            .call_runtime(b, self.runtime.ptr_alloc, &[size])
            .unwrap();
        indices(b, len, |b, index, _| {
            let slot = self
                .call_runtime(b, self.runtime.list_get, &[receiver, index])
                .unwrap();
            let offset = b.ins().imul(index, width);
            let address = b.ins().iadd(snapshot, offset);
            b.ins().store(MemFlagsData::trusted(), slot, address, 0);
            Ok(None)
        })?;

        let output = b.declare_var(types::I64);
        let initial = match name {
            "Where" | "Map" => self.call_runtime(b, self.runtime.list_new, &[]).unwrap(),
            "All" => b.ins().iconst(types::I64, 1),
            _ => zero,
        };
        b.def_var(output, initial);
        let found = b.declare_var(types::I8);
        let no = b.ins().iconst(types::I8, 0);
        b.def_var(found, no);
        indices(b, len, |b, index, done| {
            let offset = b.ins().imul(index, width);
            let address = b.ins().iadd(snapshot, offset);
            let slot = b
                .ins()
                .load(types::I64, MemFlagsData::trusted(), address, 0);
            let arg = self.coerce_sig_arg(b, slot, sig.params[0].value_type);
            let call = b.ins().call(callee, &[arg]);
            let result = b.inst_results(call)[0];
            if self.test_mode {
                // A failed callback must neither publish a placeholder nor run
                // another callback. Leave via the common snapshot release;
                // the enclosing call checks the case flag after this method.
                let failed = self.call_runtime(b, self.runtime.test_failure_pending, &[])
                    .ok_or("missing native query failure status")?;
                let consume = b.create_block();
                b.ins().brif(failed, done, &[], consume, &[]);
                b.switch_to_block(consume);
            }
            match name {
                "Map" => {
                    let mapped = self.coerce_sig_arg(b, result, types::I64);
                    self.call_runtime(b, self.runtime.list_push, &[initial, mapped]);
                }
                "Where" => {
                    let push = b.create_block();
                    let next = b.create_block();
                    b.ins().brif(result, push, &[], next, &[]);
                    b.switch_to_block(push);
                    self.call_runtime(b, self.runtime.list_push, &[initial, slot]);
                    b.ins().jump(next, &[]);
                    b.switch_to_block(next);
                }
                "Count" => {
                    let count = b.use_var(output);
                    let increment = self.bool_widen(b, result);
                    let count = b.ins().iadd(count, increment);
                    b.def_var(output, count);
                }
                "Any" | "All" => {
                    let flag = self.bool_widen(b, result);
                    b.def_var(output, flag);
                    return Ok(Some(if name == "Any" {
                        result
                    } else {
                        b.ins().icmp_imm_s(IntCC::Equal, result, 0)
                    }));
                }
                "First" => {
                    b.def_var(output, slot);
                    b.def_var(found, result);
                    return Ok(Some(result));
                }
                _ => unreachable!(),
            }
            Ok(None)
        })?;
        self.call_runtime(b, self.runtime.ptr_free, &[snapshot]);
        let value = b.use_var(output);
        match name {
            "First" => {
                let matched = b.use_var(found);
                let valid = b.create_block();
                let fail = b.create_block();
                b.ins().brif(matched, valid, &[], fail, &[]);
                b.switch_to_block(fail);
                self.emit_fail(b, "`first` found no matching element")?;
                b.ins().jump(valid, &[]);
                b.switch_to_block(valid);
                Ok(self.value_from_slot(b, value, inner))
            }
            "Any" | "All" => Ok(self.as_bool(b, value)),
            _ => Ok(value),
        }
    }

    pub(super) fn sequence_string(
        &mut self,
        b: &mut FunctionBuilder,
        receiver: Value,
        inner: &Type,
    ) -> Result<Value, String> {
        let len = self
            .call_runtime(b, self.runtime.list_len, &[receiver])
            .unwrap();
        let text = b.declare_var(types::I64);
        let prefix = self.make_string(b, b"[")?;
        let separator = self.make_string(b, b", ")?;
        b.def_var(text, prefix);
        indices(b, len, |b, index, _| {
            let comma = b.create_block();
            let item = b.create_block();
            let first = b.ins().icmp_imm_s(IntCC::Equal, index, 0);
            b.ins().brif(first, item, &[], comma, &[]);
            b.switch_to_block(comma);
            let acc = b.use_var(text);
            let acc = self.string_binary(b, acc, BinOp::Add, separator, true)?;
            b.def_var(text, acc);
            b.ins().jump(item, &[]);
            b.switch_to_block(item);
            let slot = self
                .call_runtime(b, self.runtime.list_get, &[receiver, index])
                .unwrap();
            let value = self.value_from_slot(b, slot, inner);
            let part = self.to_string(b, value, inner)?;
            let acc = b.use_var(text);
            let acc = self.string_binary(b, acc, BinOp::Add, part, true)?;
            b.def_var(text, acc);
            self.free_rt(b, part);
            Ok(None)
        })?;
        self.free_rt(b, separator);
        let acc = b.use_var(text);
        let suffix = self.make_string(b, b"]")?;
        let result = self.string_binary(b, acc, BinOp::Add, suffix, true)?;
        self.free_rt(b, suffix);
        Ok(result)
    }
}
