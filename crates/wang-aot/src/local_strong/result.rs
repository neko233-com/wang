//! Proof-only composition of local strong replacement and an existing Result edge.
//! Neither the helper nor a Result payload can acquire or carry an owner.
use super::*;
use wang_core::ast::UnOp;
use wang_core::ir::{ResultPropagation, ResultSuccess};
use wang_core::types::{InlineSum, InlineVariant, SumPayload};

pub(super) fn layout(ty: &Type) -> Option<InlineSum> {
    ty.direct_inline_sum().filter(|sum| matches!(sum, InlineSum::Result(..)))
}

fn constructor<'a>(p: &'a CheckedProject, value: &'a Expr, output: InlineSum) -> Option<&'a Expr> {
    let call = Call::lower(value, p.resolutions.get(value.id as usize)?)?;
    let CallTarget::InlineSum { layout, variant } = call.target else { return None };
    let [payload] = call.arguments() else { return None };
    if layout != output || !matches!(variant, InlineVariant::Ok | InlineVariant::Err)
        || p.types.get(value.id as usize) != Some(&layout.ty())
    {
        return None;
    }
    let payload_ty = layout.payload_type(variant)?;
    (p.types.get(payload.id as usize) == Some(&payload_ty)).then_some(payload)
}

// The helper's local input identity must resolve to a formal in its own
// scope. This leaf grammar adds no locals or arbitrary scalar operations.
fn leaf_scalar(p: &CheckedProject, e: &Expr, formals: &[(String, Type)]) -> bool {
    let Some(ty) = p.types.get(e.id as usize) else { return false };
    if SumPayload::from_type(ty).is_none() {
        return false;
    }
    match &e.kind {
        ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::WideInt(_) => true,
        ExprKind::Unary { op: UnOp::Neg, expr } =>
            matches!(ty, Type::Int(_)) && matches!(expr.kind, ExprKind::Int(_) | ExprKind::WideInt(_)),
        ExprKind::Ident(n) => matches!(p.resolutions.get(e.id as usize), Some(Res::None))
            && formals.iter().any(|(name, formal)| name == n && formal == ty),
        _ => false,
    }
}

// Every leaf path must return a resolved scalar constructor. A nonempty
// suffix after transfer isn't proof, and no call/handler/loop is admitted.
fn leaf_body(
    p: &CheckedProject,
    body: &Body,
    formals: &[(String, Type)],
    output: InlineSum,
) -> Option<bool> {
    let mut returned = false;
    for inst in body.instructions.iter() {
        if returned { return None; }
        returned = match &inst.op {
            Statement::Return(Some(value)) => {
                let payload = constructor(p, value, output)?;
                if !leaf_scalar(p, payload, formals) { return None; }
                true
            }
            Statement::Branch { condition, if_true, if_false } => {
                if p.types.get(condition.id as usize) != Some(&Type::Bool)
                    || !leaf_scalar(p, condition, formals)
                {
                    return None;
                }
                let yes = leaf_body(p, if_true, formals, output)?;
                let no = match if_false {
                    Some(other) => leaf_body(p, other, formals, output)?,
                    None => false,
                };
                yes && no
            }
            _ => return None,
        };
    }
    Some(returned)
}

impl Scan<'_> {
    pub(super) fn live_result_bind(
        &mut self,
        source: &Expr,
        name: &str,
        success: &ResultSuccess,
        operand: &Expr,
        plan: ResultPropagation,
    ) -> Option<()> {
        let output = self.output?;
        let ResultSuccess::Bind(bound) = success else { return None };
        let ExprKind::Call { args, .. } = &source.kind else { return None };
        let [same_operand] = args.as_slice() else { return None };
        if self.result_binds != 0 || bound != name || same_operand.id != operand.id
            || self.locals.iter().any(|(live, _, _)| *live == name)
            || self.ty(source) != Some(&plan.success().ty())
            || !matches!(self.p.resolutions.get(source.id as usize),
                Some(Res::ResultPropagation { plan: checked }) if *checked == plan)
            || plan.input() != output || plan.output() != output
            || self.ty(operand) != Some(&output.ty())
        {
            return None;
        }
        let call = self.call(operand)?;
        let CallTarget::Function { module, name: helper, is_extern: false } = call.target
            else { return None };
        if module != self.module || call.transfers() { return None; }
        let key = format!("m{module}::{helper}");
        let target = self.p.functions.get(&key)?;
        if target.module != module || target.name != helper || target.key != key
            || target.is_pub || target.is_extern || target.is_async || target.dll.is_some()
            || is_method_key(&target.key) || !target.annotations.is_empty()
            || !target.type_params.is_empty() || target.generic_instance.is_some()
            || !target.take_params.is_empty() || !target.mutable_params.is_empty()
            || self.p.may_unwind_fallible_task(&key) || self.p.continuation(&key).is_some()
            || target.ret.direct_inline_sum() != Some(output)
            || target.params.len() != call.arguments().len()
        {
            return None;
        }
        for (i, (arg, (_, formal))) in call.arguments().iter().zip(&target.params).enumerate() {
            if SumPayload::from_type(formal).is_none() || self.ty(arg) != Some(formal)
                || call.borrows_argument_mutably(i) || !self.copied(arg)
            {
                return None;
            }
        }
        let body = executable_body(self.p, target).ok().flatten()?;
        if leaf_body(self.p, body, &target.params, output) != Some(true) { return None; }
        self.result_binds = 1;
        Some(())
    }

    pub(super) fn return_value(&self, value: &Expr) -> bool {
        if let Some(output) = self.output {
            return constructor(self.p, value, output).is_some_and(|payload| self.copied(payload));
        }
        self.copied(value) || self.downgrade(value)
            || (self.local(value) && self.ty(value).is_some_and(weak))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::in_memory_build;

    const SOURCE: &str = include_str!("../../../../tests/f2-result-local-strong.test.wang");

    fn checked(build: &Build) -> Option<Box<Plan>> {
        let p = build.program.as_ref();
        let f = &p.functions["m0::with_replacement"];
        Plan::checked(p, f, executable_body(p, f).unwrap().unwrap())
    }

    #[test]
    fn result_binding_keeps_exact_live_owner_plan() {
        let build = in_memory_build(SOURCE);
        let plan = checked(&build).unwrap();
        assert_eq!(plan.bindings.len(), 3);
        assert_eq!(plan.writes.len(), 1);
        assert!(plan.writes.values().next().unwrap().clone_from.is_some());
    }

    #[test]
    fn result_plan_does_not_accept_mutable_bindings_or_other_effects() {
        const CALL: &str = "decide(flag, live.Get() + nested.Get())";
        let forwarding = "fn forward(flag: bool, n: int64) -> Result<int64, int32> { return decide(flag, n); }\n";
        let borrow = "fn borrow(flag: bool, r: Arc<int64>, n: int64) -> Result<int64, int32> { return decide(flag, r.Get() + n); }\n";
        assert!(SOURCE.contains(CALL) && SOURCE.contains("let copied = Result.Try("));
        for source in [
            SOURCE.replace("let copied = Result.Try(", "var copied = Result.Try("),
            format!("{forwarding}{}", SOURCE.replace(CALL, "forward(flag, live.Get() + nested.Get())")),
            format!("{borrow}{}", SOURCE.replace(CALL, "borrow(flag, live, nested.Get())")),
            format!("let default_error: int32 = -23;\n{}", SOURCE.replace("Result.Err(-23)", "Result.Err(default_error)")),
        ] {
            let build = in_memory_build(&source);
            assert!(checked(&build).is_none(), "{source}");
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn result_edges_release_new_live_slot_after_one_helper_call() {
        use cranelift_codegen::ir::{ExternalName, InstructionData, Opcode, ValueDef};

        let build = in_memory_build(SOURCE);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let f = compiler.program.functions["m0::with_replacement"].clone();
        let (id, sig) = compiler.funcs["m0::with_replacement"].clone();
        let helper = compiler.funcs["m0::decide"].0.as_u32();
        let mut body = cranelift_codegen::ir::Function::with_name_signature(
            UserFuncName::user(0, id.as_u32()), sig,
        );
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut body, &mut context);
        compiler.compile_function_body(&mut builder, &mut FnState::new(), &f, None).unwrap();
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());

        let own = match compiler.runtime.own_call {
            RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap(),
            RuntimeId::Bound(id) => id,
        }.as_u32();
        let mut calls = 0;
        let mut fresh = Vec::new();
        let mut clones = Vec::new();
        let mut return_drops = Vec::new();
        let mut transfer_drops = Vec::new();
        for block in body.layout.blocks() {
            let mut dropping = Vec::new();
            let mut returns = false;
            for inst in body.layout.block_insts(block) {
                if body.dfg.insts[inst].opcode() == Opcode::Return { returns = true; }
                let InstructionData::Call { func_ref, .. } = &body.dfg.insts[inst] else { continue };
                let ExternalName::User(name) = &body.dfg.ext_funcs[*func_ref].name else { continue };
                let callee = body.params.user_named_funcs()[*name].index;
                if callee == helper { calls += 1; }
                if callee != own { continue; }
                let args = body.dfg.inst_args(inst);
                let ValueDef::Result(def, _) = body.dfg.value_def(args[0]) else { panic!("missing op") };
                let InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } = body.dfg.insts[def]
                    else { panic!("nonconstant ownership op") };
                match imm.bits() {
                    220 => fresh.push(body.dfg.inst_results(inst)[0]),
                    221 => clones.push((args[1], body.dfg.inst_results(inst)[0])),
                    222 => dropping.push(args[1]),
                    _ => {}
                }
            }
            if dropping.is_empty() { continue; }
            if returns { return_drops.push(dropping); } else { transfer_drops.extend(dropping); }
        }
        assert_eq!(calls, 1);
        assert_eq!((fresh.len(), clones.len()), (3, 1));
        assert_eq!(clones[0].0, fresh[0]); // acquire peer
        assert_eq!(transfer_drops, [fresh[1]]); // retire the previous value once
        let current = [fresh[2], clones[0].1, fresh[0]];
        assert_eq!(return_drops, [current.to_vec(), current.to_vec()]);
    }
}
