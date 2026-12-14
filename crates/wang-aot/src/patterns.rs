//! Lower match to branches, not select: guards, calls and indexed reads can
//! have effects and an unmatched list may be shorter than either end pattern.
use super::*;
use cranelift_codegen::ir::TrapCode;
use wang_core::ast::{MatchArm, MatchPattern};

fn require(builder: &mut FunctionBuilder, test: Value, miss: Block) {
    let pass = builder.create_block();
    builder.ins().brif(test, pass, &[], miss, &[]);
    builder.switch_to_block(pass);
}

impl AotCompiler<'_> {
    fn pattern_test(
        &mut self, builder: &mut FunctionBuilder, state: &mut FnState,
        subject: Value, ty: &Type, pattern: &MatchPattern, miss: Block,
    ) -> Result<(), String> {
        match pattern {
            MatchPattern::Any => {}
            MatchPattern::Constant(e) => {
                let expected = self.expr(builder, state, e)?;
                let equal = self.binary(builder, subject, ty, BinOp::Eq, expected, ty, false)?;
                if state.temps.remove(&expected) {
                    self.free_rt(builder, expected);
                }
                require(builder, equal, miss);
            }
            MatchPattern::Sequence { items, rest } => {
                let elem = match ty {
                    Type::Array(t) | Type::List(t) | Type::ReadOnlyList(t) => t.as_ref(),
                    other => return Err(format!("AOT cannot match a list pattern against {other}")),
                };
                let len = self.call_runtime(builder, self.runtime.list_len, &[subject])
                    .ok_or("AOT list_len returned no length")?;
                let cmp = if rest.is_some() { IntCC::UnsignedGreaterThanOrEqual } else { IntCC::Equal };
                let want = builder.ins().iconst(types::I64, items.len() as i64);
                let fits = builder.ins().icmp(cmp, len, want);
                require(builder, fits, miss);
                for (i, part) in items.iter().enumerate() {
                    if matches!(part, MatchPattern::Any) { continue; }
                    let index = if rest.is_some_and(|split| i >= split) {
                        let back = builder.ins().iconst(types::I64, (items.len() - i) as i64);
                        builder.ins().isub(len, back)
                    } else {
                        builder.ins().iconst(types::I64, i as i64)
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
        subject: &Expr, arms: &[MatchArm], result_ty: &Type,
    ) -> Result<Value, String> {
        let ct = self.register_type(result_ty)?.ok_or("AOT match requires a result value")?;
        let ty = self.expr_type(subject.id)?;
        let input = self.expr(builder, state, subject)?;
        let join = builder.create_block();
        builder.append_block_param(join, ct.ir());
        let mut fresh = matches!(result_ty, Type::Str);
        let mut fallback = false;
        for arm in arms {
            let miss = builder.create_block();
            self.pattern_test(builder, state, input, &ty, &arm.pattern, miss)?;
            if let Some(guard) = &arm.guard {
                let condition = self.expr(builder, state, guard)?;
                let pass = self.as_bool(builder, condition);
                require(builder, pass, miss);
            }
            let raw = self.expr(builder, state, &arm.result)?;
            fresh &= state.temps.remove(&raw);
            let result = if let Some(op) = drop_op(result_ty) {
                self.own_result(builder, &arm.result, raw, op)?
            } else if ct == ClTy::F64 && matches!(arm.result.kind, ExprKind::Int(_)) {
                builder.ins().fcvt_from_sint(types::F64, raw)
            } else {
                self.coerce(builder, raw, ct)
            };
            builder.ins().jump(join, &[BlockArg::Value(result)]);
            if matches!(arm.pattern, MatchPattern::Any) && arm.guard.is_none() {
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
