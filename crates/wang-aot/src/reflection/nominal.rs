//! Native nominal probes consume constructor evidence, never create it.
use super::*;
use wang_core::reflection::NominalProbe;

impl AotCompiler<'_> {
    pub(crate) fn nominal_probe(
        &mut self,
        builder: &mut FunctionBuilder,
        state: &mut FnState,
        args: &[Expr],
    ) -> Result<Value, String> {
        let [operand, selector] = args else {
            return Err("E_NATIVE_IS_TYPE: Reflect.IsType expects two arguments".into());
        };
        let unsupported = || format!(
            "E_NATIVE_IS_TYPE: Reflect.IsType needs a proven local class construction at bytes {}..{} \
             and a unique literal class or interface at bytes {}..{}; use the VM for dynamic probes",
            operand.span.start, operand.span.end, selector.span.start, selector.span.end,
        );

        // Emit the first operand once even for a known false result. This
        // includes constructor effects; only a pure literal selector can fold.
        let raw = self.expr(builder, state, operand)?;
        let direct = match &operand.kind {
            ExprKind::Ident(name) => state.lookup(name).is_some(),
            ExprKind::StructLit { .. } => true,
            ExprKind::Call { .. } => matches!(
                self.program.resolutions.get(operand.id as usize),
                Some(Res::Builtin { name }) if name == "Reflect.New"
            ),
            _ => false,
        };
        if !direct || builder.func.dfg.value_type(raw) != types::I64 {
            return Err(unsupported());
        }
        let key = state.class_origins.get(&raw).ok_or_else(unsupported)?;
        let probe = NominalProbe::project(self.program, key, selector)?.ok_or_else(unsupported)?;
        self.require_metadata(probe.origin.module, &probe.origin.key, "Reflect.IsType", operand)?;
        self.require_metadata(probe.target_module, probe.target_key, "Reflect.IsType", selector)?;

        // A matching declaration still needs a real instance: obj_new can
        // return zero. This comparison neither reads a header nor grants casts.
        Ok(if probe.matches {
            builder.ins().icmp_imm_s(IntCC::NotEqual, raw, 0)
        } else {
            builder.ins().iconst(types::I8, 0)
        })
    }
}

#[cfg(test)]
mod tests;
