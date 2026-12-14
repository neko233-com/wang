//! Lower match to branches, not select: guards, calls and indexed reads can
//! have effects and an unmatched list may be shorter than either end pattern.
use super::*;
use cranelift_codegen::ir::TrapCode;
use wang_core::ir::{PatternIndex, PatternLength, PatternPlan};
use wang_core::value::BoolOption;

fn require(builder: &mut FunctionBuilder, test: Value, miss: Block) {
    let pass = builder.create_block();
    builder.ins().brif(test, pass, &[], miss, &[]);
    builder.switch_to_block(pass);
}

impl AotCompiler<'_> {
    fn pattern_test(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState,
        subject: Value, ty: &Type, pattern: PatternPlan<'_>, miss: Block,
    ) -> Result<(), String> {
        match pattern {
            PatternPlan::Any => {}
            PatternPlan::OptionNone | PatternPlan::OptionSome(_) => {
                if *ty != Type::OptionBool { return Err("AOT invalid checked Option pattern".into()); }
                let op = if matches!(pattern, PatternPlan::OptionNone) { IntCC::Equal } else { IntCC::NotEqual };
                let matched = builder.ins().icmp_imm_s(op, subject, BoolOption::None as i64);
                require(builder, matched, miss);
            }
            PatternPlan::Constant(e) => {
                let expected = self.expr(builder, state, e)?;
                let equal = self.binary(builder, state, subject, ty, BinOp::Eq, expected, ty, false)?;
                if state.temps.remove(&expected) {
                    self.free_rt(builder, expected);
                }
                require(builder, equal, miss);
            }
            PatternPlan::Sequence(sequence) => {
                let elem = match ty {
                    Type::Array(t) | Type::List(t) | Type::ReadOnlyList(t) => t.as_ref(),
                    other => return Err(format!("AOT cannot match a list pattern against {other}")),
                };
                let len = self.call_runtime(builder, self.runtime.list_len, &[subject])
                    .ok_or("AOT list_len returned no length")?;
                let (comparison, count) = match sequence.length() {
                    PatternLength::Exactly(count) => (IntCC::Equal, count),
                    PatternLength::AtLeast(count) => (IntCC::UnsignedGreaterThanOrEqual, count),
                };
                let fits = builder.ins().icmp_imm_s(comparison, len, count as i64);
                require(builder, fits, miss);
                for (index, part) in sequence.parts() {
                    let index = match index {
                        PatternIndex::FromStart(index) => builder.ins().iconst(types::I64, index as i64),
                        PatternIndex::FromEnd(offset) => builder.ins().iadd_imm_s(len, -(offset as i64)),
                    };
                    let slot = self.call_runtime(builder, self.runtime.list_get, &[subject, index])
                        .ok_or("AOT list_get returned no slot")?;
                    let item = self.value_from_slot(builder, slot, elem);
                    self.pattern_test(builder, state, item, elem, part, miss)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn match_value(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState,
        plan: MatchPlan<'_>, result_ty: &Type,
    ) -> Result<Value, String> {
        let ct = self.register_type(result_ty)?.ok_or("AOT match requires a result value")?;
        let subject = plan.subject;
        let ty = self.expr_type(subject.id)?;
        let input = self.expr(builder, state, subject)?;
        let join = builder.create_block();
        builder.append_block_param(join, ct.ir());
        let mut fresh = matches!(result_ty, Type::Str);
        let mut fallback = false;
        for arm in plan.arms() {
            let miss = builder.create_block();
            self.pattern_test(builder, state, input, &ty, arm.pattern, miss)?;
            let bound = if let PatternPlan::OptionSome(Some(name)) = arm.pattern {
                state.push_scope();
                let mask = builder.ins().iconst(types::I64, i64::from(BoolOption::PAYLOAD_MASK));
                let payload = builder.ins().band(input, mask);
                let payload = builder.ins().ireduce(types::I8, payload);
                let slot = state.bind_typed(builder, name, ClTy::I8, Type::Bool);
                builder.def_var(slot, payload);
                true
            } else {
                false
            };
            if let Some(guard) = arm.guard {
                let condition = self.expr(builder, state, guard)?;
                let pass = self.as_bool(builder, condition);
                require(builder, pass, miss);
            }
            let raw = self.expr(builder, state, arm.result)?;
            if bound { state.pop_scope(); }
            fresh &= state.temps.remove(&raw);
            let result = if let Some(op) = drop_op(result_ty) {
                self.own_result(builder, arm.result, raw, op)?
            } else if ct == ClTy::F64 {
                self.adapt_typed_operand(builder, arm.result, raw, ct.ir())?
            } else {
                self.coerce(builder, raw, ct)
            };
            builder.ins().jump(join, &[BlockArg::Value(result)]);
            if arm.is_fallback() {
                fallback = true;
                break;
            }
            builder.switch_to_block(miss);
        }
        if !fallback {
            // Checked finite domains cannot miss. Never execute the last
            // result unconditionally if a foreign value violates that invariant.
            builder.ins().trap(TrapCode::unwrap_user(1));
        }
        builder.switch_to_block(join);
        if state.temps.remove(&input) { self.free_rt(builder, input); }
        if let Some(op) = drop_op(&ty) {
            if matches!(subject.kind, ExprKind::Call { .. } | ExprKind::Match { .. }) {
                self.own(builder, op, input, None);
            }
        }
        let result = builder.block_params(join)[0];
        if fresh { state.temps.insert(result); }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bool_option_calls_are_scalar_local_symbols_without_boxing_imports() {
        let build = crate::tests::in_memory_build(r#"
            pub fn relay(value: Option<bool>) -> Option<bool> { return value; }
            fn choose(x: bool) -> Option<bool> {
                if (x) { return Option.Some(false); }
                return Option.None();
            }
            fn main() -> int32 {
                return match (relay(choose(true))) {
                    Option.Some(payload) if (!payload) => 0,
                    Option.Some(_) => 1,
                    Option.None() => 2,
                };
            }
        "#);
        let compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let (func, signature) = &compiler.funcs["m0::relay"];
        assert_eq!(signature.params[0].value_type, types::I64);
        assert_eq!(signature.returns[0].value_type, types::I64);
        assert_eq!(compiler.module.declarations().get_function_decl(*func).linkage, Linkage::Local);
        let (object, _, _) = compiler.compile().unwrap();
        for name in ["malloc", "wang_obj_new", "wang_obj_set", "wang_list_new", "wang_ownership"] {
            assert!(!object.windows(name.len()).any(|part| part == name.as_bytes()), "{name}");
        }
    }
}
