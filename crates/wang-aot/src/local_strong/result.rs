//! Proof-only composition of local strong replacement and an existing Result edge.
//! Neither the helper nor a Result payload can acquire or carry an owner.
use super::*;
use wang_core::ast::UnOp;
use wang_core::ir::{ResultPropagation, ResultSuccess};
use wang_core::types::{InlineSum, InlineVariant, SumPayload};

/// Proof for two ordered propagation operands on one reachable lexical
/// chain. Crossing a branch/loop before the second site would require a
/// different path proof; the existing one-site rules remain independent.
pub(super) fn linear_pair(body: &Body) -> Option<[ExprId; 2]> {
    fn walk(
        body: &Body,
        scope: &mut Vec<usize>,
        first_scope: &mut Vec<usize>,
        found: &mut [Option<ExprId>; 2],
    ) -> Option<()> {
        for (position, inst) in body.executable_prefix().iter().enumerate() {
            if found[1].is_some() { break; }
            match &inst.op {
                Statement::PropagateResult { success: ResultSuccess::Bind(_), operand, .. } => {
                    if let Some(first) = found[0] {
                        if first == operand.id || !scope.starts_with(first_scope) { return None; }
                        found[1] = Some(operand.id);
                    } else {
                        found[0] = Some(operand.id);
                        first_scope.clone_from(scope);
                    }
                }
                Statement::Scope(child) => {
                    scope.push(position);
                    walk(child, scope, first_scope, found)?;
                    scope.pop();
                }
                Statement::Branch { .. } | Statement::While { .. } | Statement::Range { .. }
                | Statement::Spawn(_) => return None,
                _ => {}
            }
        }
        Some(())
    }

    let mut found = [None, None];
    walk(body, &mut Vec::new(), &mut Vec::new(), &mut found)?;
    Some([found[0]?, found[1]?])
}

#[derive(Clone, Copy)]
struct ForkArm {
    operand: ExprId,
    replacement: ExprId,
    scratch: ExprId,
}

#[derive(Clone, Copy)]
pub(super) struct ForkPair {
    pub(super) condition: ExprId,
    arms: [ForkArm; 2],
}

impl ForkPair {
    pub(super) fn operands(self) -> [ExprId; 2] {
        self.arms.map(|arm| arm.operand)
    }

    pub(super) fn owns_selected_slots(self, plan: &Plan) -> bool {
        let [left, right] = self.arms;
        let (Some(l), Some(r)) = (plan.writes.get(&left.replacement), plan.writes.get(&right.replacement))
            else { return false; };
        // The full scanner binds replacements to lexical declaration IDs.
        // Both actual arms must replace the very same outer slot with fresh
        // ownership, not a borrowed/possibly identical clone.
        left.replacement != right.replacement && left.scratch != right.scratch
            && l.destination == r.destination && l.clone_from.is_none() && r.clone_from.is_none()
            && [l.destination, left.scratch, right.scratch].iter().all(|id| plan.bindings.contains(id))
            && left.scratch != l.destination && right.scratch != r.destination
    }
}

/// Exactly one exhaustive top-level fork with a real normal join. Each arm
/// replaces a checked outer owner, creates local scratch, and has one direct
/// propagation site. No hidden tail/loop/transfer can serve as an Ok edge.
pub(super) fn fork_pair(body: &Body) -> Option<ForkPair> {
    fn arm(body: &Body) -> Option<ForkArm> {
        let [replacement, scratch, try_site, trailing @ ..] = body.instructions.as_ref()
            else { return None; };
        let Statement::Assign(store) = &replacement.op else { return None; };
        let Statement::Bind { init: scratch, .. } = &scratch.op else { return None; };
        let Statement::PropagateResult { success: ResultSuccess::Bind(_), operand, .. } = &try_site.op
            else { return None; };
        if trailing.iter().any(|inst| !matches!(inst.op, Statement::Evaluate(_))) {
            return None;
        }
        Some(ForkArm { operand: operand.id, replacement: store.target.id, scratch: scratch.id })
    }

    let [prefix @ .., last] = body.instructions.as_ref() else { return None; };
    if body.executable_prefix().len() != body.instructions.len()
        || !matches!(last.op, Statement::Return(Some(_)))
    {
        return None;
    }
    let mut result = None;
    for instruction in prefix {
        match &instruction.op {
            Statement::Bind { .. } if result.is_none() => {}
            Statement::Evaluate(_) => {}
            Statement::Branch { condition, if_true, if_false: Some(other) } if result.is_none() => {
                let left = arm(if_true)?;
                let right = arm(other)?;
                if left.operand == right.operand { return None; }
                result = Some(ForkPair { condition: condition.id, arms: [left, right] });
            }
            _ => return None,
        }
    }
    result
}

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
        range: RangeContext,
    ) -> Option<()> {
        let output = self.output?;
        let ResultSuccess::Bind(bound) = success else { return None };
        let ExprKind::Call { args, .. } = &source.kind else { return None };
        let [same_operand] = args.as_slice() else { return None };
        let at_checked_site = match self.result_pair {
            Some(sites) => range == RangeContext::Outside
                && sites.get(self.result_binds) == Some(&operand.id),
            None => self.result_binds == 0,
        };
        if !at_checked_site || bound != name || same_operand.id != operand.id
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
        let mut used_unsigned = false;
        for (i, (arg, (_, formal))) in call.arguments().iter().zip(&target.params).enumerate() {
            if SumPayload::from_type(formal).is_none() || self.ty(arg) != Some(formal)
                || call.borrows_argument_mutably(i)
            {
                return None;
            }
            if !self.copied(arg) {
                let RangeContext::Unsigned(loop_id) = range else { return None };
                if used_unsigned || *formal != Type::Bool || !self.unsigned.is_some_and(|proof|
                    proof.predicate(self.p, loop_id, source, operand, i, arg))
                {
                    return None;
                }
                used_unsigned = true;
            }
        }
        let body = executable_body(self.p, target).ok().flatten()?;
        if leaf_body(self.p, body, &target.params, output) != Some(true) { return None; }
        self.result_binds += 1;
        self.unsigned_checked = used_unsigned;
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

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    use cranelift_codegen::dominator_tree::DominatorTree;
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    use cranelift_codegen::flowgraph::ControlFlowGraph;
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    use cranelift_codegen::ir::{BlockArg, Function, Inst, ValueDef};

    // SSA sealing may leave an alias in an existing call operand. For a
    // real block parameter, each reachable edge must supply the same
    // original definition. Never substitute a guessed slot or a value
    // from an unvisited arm.
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fn origin(
        body: &Function,
        cfg: &ControlFlowGraph,
        dom: &DominatorTree,
        operand: Value,
        use_at: Inst,
        visiting: &mut HashSet<Value>,
    ) -> Option<Value> {
        let value = body.dfg.resolve_aliases(operand);
        if !visiting.insert(value) { return None; }
        let out = (|| {
            match body.dfg.value_def(value) {
                ValueDef::Result(inst, _) if inst != use_at
                    && dom.dominates(inst, use_at, &body.layout) => Some(value),
                ValueDef::Param(block, slot) if dom.dominates(block, use_at, &body.layout) => {
                    let mut agreed = None;
                    for pred in cfg.pred_iter(block).filter(|p| dom.is_reachable(p.block)) {
                        let mut found = false;
                        for target in body.dfg.insts[pred.inst]
                            .branch_destination(&body.dfg.jump_tables, &body.dfg.exception_tables)
                        {
                            if target.block(&body.dfg.value_lists) != block { continue; }
                            found = true;
                            let BlockArg::Value(incoming) = target.args(&body.dfg.value_lists).nth(slot)?
                                else { return None };
                            let incoming = origin(body, cfg, dom, incoming, pred.inst, visiting)?;
                            if agreed.is_some_and(|previous| previous != incoming) { return None; }
                            agreed = Some(incoming);
                        }
                        if !found { return None; }
                    }
                    agreed
                }
                _ => None,
            }
        })();
        visiting.remove(&value);
        out
    }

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
        use cranelift_codegen::ir::{ExternalName, InstructionData, Opcode};

        let build = in_memory_build(SOURCE);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let f = compiler.program.functions["m0::with_replacement"].clone();
        let (id, sig) = compiler.funcs["m0::with_replacement"].clone();
        let helper = compiler.funcs["m0::decide"].0.as_u32();
        let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut body, &mut context);
        compiler.compile_function_body(&mut builder, &mut FnState::new(), &f, None).unwrap();
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());

        let cfg = ControlFlowGraph::with_function(&body);
        let dom = DominatorTree::with_function(&body, &cfg);
        let root_value = |operand, use_at| {
            assert_eq!(body.dfg.value_type(operand), types::I64);
            origin(&body, &cfg, &dom, operand, use_at, &mut HashSet::new())
                .unwrap_or_else(|| panic!("no unique dominating owner for {operand} at {use_at}"))
        };
        let own = match compiler.runtime.own_call {
            RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap(),
            RuntimeId::Bound(id) => id,
        }.as_u32();
        let mut calls = Vec::new();
        let mut fresh = Vec::new();
        let mut clones = Vec::new();
        let mut return_drops = Vec::new();
        let mut transfer_drops = Vec::new();
        for block in body.layout.blocks() {
            if !dom.is_reachable(block) { continue; }
            let mut dropping = Vec::new();
            let mut returns = false;
            for inst in body.layout.block_insts(block) {
                if body.dfg.insts[inst].opcode() == Opcode::Return { returns = true; }
                let InstructionData::Call { func_ref, .. } = &body.dfg.insts[inst] else { continue };
                let ExternalName::User(name) = &body.dfg.ext_funcs[*func_ref].name else { continue };
                let callee = body.params.user_named_funcs()[*name].index;
                if callee == helper { calls.push(inst); }
                if callee != own { continue; }
                let args = body.dfg.inst_args(inst);
                let ValueDef::Result(def, _) = body.dfg.value_def(args[0]) else { panic!("missing op") };
                let InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } = body.dfg.insts[def]
                    else { panic!("nonconstant ownership op") };
                match imm.bits() {
                    220 => fresh.push(body.dfg.inst_results(inst)[0]),
                    221 => clones.push((inst, root_value(args[1], inst), body.dfg.inst_results(inst)[0])),
                    222 => dropping.push((inst, root_value(args[1], inst))),
                    _ => {}
                }
            }
            if dropping.is_empty() { continue; }
            if returns { return_drops.push((block, dropping)); } else { transfer_drops.extend(dropping); }
        }
        let [call] = calls.as_slice() else { panic!("expected one helper call, got {calls:?}") };
        let [(retired, previous)] = transfer_drops.as_slice()
            else { panic!("expected exactly one replaced-owner release, got {transfer_drops:?}") };
        assert_eq!((fresh.len(), clones.len()), (3, 1));
        let (retain, from, acquired) = clones[0];
        assert_eq!(from, fresh[0]);
        assert_eq!(*previous, fresh[1]);
        assert!(dom.dominates(retain, *retired, &body.layout));
        assert!(dom.dominates(*retired, *call, &body.layout));

        let branch = body.layout.last_inst(body.layout.inst_block(*call).unwrap()).unwrap();
        assert_eq!(body.dfg.insts[branch].opcode(), Opcode::Brif);
        let [err, ok] = body.dfg.insts[branch]
            .branch_destination(&body.dfg.jump_tables, &body.dfg.exception_tables)
            else { panic!("expected two Result arms") };
        assert_ne!(err.block(&body.dfg.value_lists), ok.block(&body.dfg.value_lists));
        assert_eq!(return_drops.len(), 2);
        let current = [fresh[2], acquired, fresh[0]];
        for target in [err, ok] {
            let arm = target.block(&body.dfg.value_lists);
            let mut exits = return_drops.iter().filter(|(b, _)| dom.dominates(arm, *b, &body.layout));
            let (_, releases) = exits.next().expect("actual Result arm has no cleanup exit");
            assert!(exits.next().is_none(), "more than one cleanup exit for the arm");
            assert_eq!(releases.iter().map(|(_, owner)| *owner).collect::<Vec<_>>(), current);
        }
    }

    const TWO_STAGE_SOURCE: &str = include_str!("../../../../tests/fixtures/two-stage-stock-result-cleanup.wang");

    fn stock_proof(build: &Build) -> (&CheckedProject, &FnDef, &Body) {
        let project = build.program.as_ref();
        let function = &project.functions["m0::update_stock"];
        (project, function, executable_body(project, function).unwrap().unwrap())
    }

    #[test]
    fn two_stage_result_sites_admit_one_ordered_lexical_chain() {
        let build = in_memory_build(TWO_STAGE_SOURCE);
        let (project, function, body) = stock_proof(&build);
        let [first, second] = linear_pair(body).expect("ordered lexical sites");
        let Statement::PropagateResult { operand, .. } = &body.instructions[2].op
            else { panic!("expected root preparation"); };
        assert_eq!(first, operand.id);
        let Statement::Scope(child) = &body.instructions[5].op
            else { panic!("expected owned application scope"); };
        let Statement::PropagateResult { operand, .. } = &child.instructions[1].op
            else { panic!("expected nested application"); };
        assert_eq!(second, operand.id);
        assert_ne!(first, second);

        let plan = Plan::checked(project, function, body).expect("local strong plan");
        assert_eq!(plan.bindings.len(), 2);
        assert_eq!(plan.writes.len(), 1);
        let Statement::Bind { init, .. } = &body.instructions[0].op
            else { panic!("expected initial owner"); };
        assert_eq!(plan.writes.values().next().unwrap().destination, init.id);
    }

    #[test]
    fn two_stage_result_sites_reject_unproved_paths() {
        const SECOND: &str = "        let applied = Result.Try(apply(allow_apply, stock.Get() + reservation.Get()));";
        let main_tail = "    }\n}\n\nfn outcome";
        let block_start = "    {\n        let reservation";
        assert_eq!(TWO_STAGE_SOURCE.matches(SECOND).count(), 1);
        assert_eq!(TWO_STAGE_SOURCE.matches(block_start).count(), 1);
        assert_eq!(TWO_STAGE_SOURCE.matches(main_tail).count(), 1);

        let suffix = "    }\n    return Result.Ok(prepared);\n}\n\nfn outcome";
        for source in [
            TWO_STAGE_SOURCE.replace(SECOND, &format!(
                "{SECOND}\n        let third = Result.Try(apply(allow_apply, applied));")),
            TWO_STAGE_SOURCE.replace(SECOND, "        var applied = Result.Try(apply(allow_apply, stock.Get() + reservation.Get()));"),
            TWO_STAGE_SOURCE.replace(SECOND, &format!("        return Result.Err(-31);\n{SECOND}")),
            TWO_STAGE_SOURCE.replace(block_start, "    if (allow_apply) {\n        let reservation").replace(main_tail, suffix),
            TWO_STAGE_SOURCE.replace(block_start, "    for row in 0..1 {\n        let reservation").replace(main_tail, suffix),
            TWO_STAGE_SOURCE.replace(
                "    let prepared = Result.Try(prepare(allow_prepare, stock.Get()));",
                "    {\n        let prepared = Result.Try(prepare(allow_prepare, stock.Get()));\n    }",
            ).replace("applied + (prepared - 5000000000) + 23", "applied + 23"),
            format!("fn forward(ok: bool, n: int64) -> Result<int64, int32> {{ return apply(ok, n); }}\n{}",
                TWO_STAGE_SOURCE.replace("let applied = Result.Try(apply(", "let applied = Result.Try(forward(")),
        ] {
            let build = in_memory_build(&source);
            let (project, function, body) = stock_proof(&build);
            assert!(Plan::checked(project, function, body).is_none(), "{source}");
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn two_stage_result_edges_release_exact_live_owners() {
        use cranelift_codegen::ir::{ExternalName, InstructionData, Opcode};

        let build = in_memory_build(TWO_STAGE_SOURCE);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        assert!(compiler.self_link_win64);
        let function = compiler.program.functions["m0::update_stock"].clone();
        let (id, sig) = compiler.funcs["m0::update_stock"].clone();
        let prepare = compiler.funcs["m0::prepare"].0.as_u32();
        let apply = compiler.funcs["m0::apply"].0.as_u32();
        let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut body, &mut context);
        compiler.compile_function_body(&mut builder, &mut FnState::new(), &function, None).unwrap();
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());

        let cfg = ControlFlowGraph::with_function(&body);
        let dom = DominatorTree::with_function(&body, &cfg);
        let own = match compiler.runtime.own_call {
            RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap(),
            RuntimeId::Bound(id) => id,
        }.as_u32();
        let root = |value, at| {
            origin(&body, &cfg, &dom, value, at, &mut HashSet::new()).expect("dominating owner origin")
        };
        let (mut prepares, mut applies) = (Vec::new(), Vec::new());
        let (mut fresh, mut reads) = (Vec::new(), Vec::new());
        let (mut early_drops, mut exits) = (Vec::new(), Vec::new());
        for block in body.layout.blocks().filter(|block| dom.is_reachable(*block)) {
            let mut drops = Vec::new();
            let mut returns = false;
            for inst in body.layout.block_insts(block) {
                returns |= body.dfg.insts[inst].opcode() == Opcode::Return;
                let InstructionData::Call { func_ref, .. } = &body.dfg.insts[inst] else { continue; };
                let ExternalName::User(name) = &body.dfg.ext_funcs[*func_ref].name else { continue; };
                let callee = body.params.user_named_funcs()[*name].index;
                if callee == prepare { prepares.push(inst); }
                if callee == apply { applies.push(inst); }
                if callee != own { continue; }
                let args = body.dfg.inst_args(inst);
                let ValueDef::Result(def, _) = body.dfg.value_def(args[0])
                    else { panic!("ownership op without definition"); };
                let InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } = body.dfg.insts[def]
                    else { panic!("nonconstant ownership op"); };
                match imm.bits() {
                    220 => fresh.push((inst, body.dfg.inst_results(inst)[0])),
                    222 => drops.push((inst, root(args[1], inst))),
                    227 => reads.push((inst, root(args[1], inst))),
                    _ => {}
                }
            }
            if returns { exits.push((block, drops)); }
            else { early_drops.extend(drops); }
        }

        let [prepare] = prepares.as_slice() else { panic!("prepare must be called once"); };
        let [apply] = applies.as_slice() else { panic!("apply must be called once"); };
        let [(birth, original), (replacement, current), (inner_birth, inner)] = fresh.as_slice()
            else { panic!("must have three reachable, distinct owner births"); };
        let [(replace_drop, replaced)] = early_drops.as_slice() else { panic!("one replacement drop"); };
        let [(get_first, first), (get_next, second), (get_inner, third)] = reads.as_slice()
            else { panic!("each checked payload read must occur once"); };
        assert_eq!([first, second, third, replaced], [original, current, inner, original]);
        assert!(dom.dominates(*birth, *get_first, &body.layout));
        assert!(dom.dominates(*get_first, *prepare, &body.layout));
        assert!(dom.dominates(*replacement, *replace_drop, &body.layout));
        assert!(dom.dominates(*replace_drop, *inner_birth, &body.layout));
        assert!(dom.dominates(*inner_birth, *get_next, &body.layout));
        assert!(dom.dominates(*get_next, *get_inner, &body.layout));
        assert!(dom.dominates(*get_inner, *apply, &body.layout));

        let arms = |inst| {
            let block = body.layout.inst_block(inst).unwrap();
            let branch = body.layout.last_inst(block).unwrap();
            assert_eq!(body.dfg.insts[branch].opcode(), Opcode::Brif);
            let [err, ok] = body.dfg.insts[branch]
                .branch_destination(&body.dfg.jump_tables, &body.dfg.exception_tables)
                else { panic!("expected two checked Result edges"); };
            (err.block(&body.dfg.value_lists), ok.block(&body.dfg.value_lists))
        };
        let (prepare_err, prepare_ok) = arms(*prepare);
        let (apply_err, apply_ok) = arms(*apply);
        for inst in [*replacement, *replace_drop, *inner_birth, *apply] {
            assert!(dom.dominates(prepare_ok, inst, &body.layout));
        }
        assert_eq!(exits.len(), 3);
        for (incoming, owners) in [
            (prepare_err, &[original][..]), (apply_err, &[inner, current][..]), (apply_ok, &[inner, current][..]),
        ] {
            let mut on_arm = exits.iter().filter(|(b, _)| dom.dominates(incoming, *b, &body.layout));
            let (_, drops) = on_arm.next().expect("checked Result edge must terminate");
            assert!(on_arm.next().is_none(), "unexpected duplicate cleanup exit");
            assert_eq!(drops.iter().map(|(_, owner)| owner).collect::<Vec<_>>().as_slice(), owners);
        }
    }

    const FORK_SOURCE: &str = include_str!("../../../../tests/fixtures/forked-stock-result-cleanup.wang");

    fn reservation_proof(build: &Build) -> (&CheckedProject, &FnDef, &Body) {
        let project = build.program.as_ref();
        let function = &project.functions["m0::route_reservation"];
        (project, function, executable_body(project, function).unwrap().unwrap())
    }

    #[test]
    fn forked_result_sites_bind_checked_arms_and_one_outer_owner() {
        let build = in_memory_build(FORK_SOURCE);
        let (project, function, body) = reservation_proof(&build);
        assert!(linear_pair(body).is_none());
        let fork = fork_pair(body).expect("exhaustive Result fork");
        let Statement::Branch { condition, if_true, if_false: Some(if_false) } = &body.instructions[2].op
            else { panic!("expected the checked branch"); };
        assert_eq!(fork.condition, condition.id);
        let [left, right] = fork.operands();
        assert_ne!(left, right);
        for (id, arm) in [(left, if_true), (right, if_false)] {
            let Statement::PropagateResult { operand, .. } = &arm.instructions[2].op
                else { panic!("expected checked arm Result binding"); };
            assert_eq!(id, operand.id);
        }
        let plan = Plan::checked(project, function, body).expect("checked branch ownership");
        assert_eq!(plan.bindings.len(), 3);
        assert_eq!(plan.writes.len(), 2);
        assert!(fork.owns_selected_slots(&plan));
        let Statement::Bind { init, .. } = &body.instructions[0].op
            else { panic!("expected initial outer owner"); };
        assert!(plan.writes.values().all(|write| write.destination == init.id));
    }

    #[test]
    fn forked_result_sites_reject_other_owners_and_control_shapes() {
        const LEFT_WRITE: &str = "        stock = Arc.New(7000000000);";
        const RIGHT_WRITE: &str = "        stock = Arc.New(9000000000);";
        const LEFT_CALL: &str = "        let reserved = Result.Try(reserve_local(available, stock.Get() + scratch.Get()));";
        const ASSERT_LEFT: &str = "        AssertEq(reserved, 11000000000);";
        for needle in [LEFT_WRITE, RIGHT_WRITE, LEFT_CALL, ASSERT_LEFT] {
            assert_eq!(FORK_SOURCE.matches(needle).count(), 1);
        }
        let cross_owner = FORK_SOURCE.replace(
            "    let old = stock.Downgrade();",
            "    let old = stock.Downgrade();\n    var alternate: Arc<int64> = Arc.New(8000000000);",
        ).replace(RIGHT_WRITE, "        alternate = Arc.New(9000000000);")
            .replace("reserve_batch(available, stock.Get() + scratch.Get())",
                "reserve_batch(available, alternate.Get() + scratch.Get())");
        for source in [
            cross_owner,
            FORK_SOURCE.replace(LEFT_WRITE, "        stock = stock.Clone();"),
            FORK_SOURCE.replace("let scratch: Rc<int64> = Rc.New(4000000000);", "let scratch: int64 = 4000000000;")
                .replace(LEFT_CALL, "        let reserved = Result.Try(reserve_local(available, stock.Get() + scratch));"),
            FORK_SOURCE.replace(LEFT_CALL, &format!(
                "{LEFT_CALL}\n        let extra = Result.Try(reserve_local(available, reserved));")),
            FORK_SOURCE.replace(ASSERT_LEFT, "        if (available) { AssertEq(reserved, 11000000000); }"),
            FORK_SOURCE.replace(ASSERT_LEFT, &format!("{ASSERT_LEFT}\n        return Result.Ok(stock.Get());")),
        ] {
            let build = in_memory_build(&source);
            let (project, function, body) = reservation_proof(&build);
            assert!(Plan::checked(project, function, body).is_none(), "{source}");
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn forked_result_edges_keep_selected_owner_and_exact_drop_floors() {
        use cranelift_codegen::ir::{Block, ExternalName, InstructionData, Opcode};

        let build = in_memory_build(FORK_SOURCE);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        assert!(compiler.self_link_win64);
        let function = compiler.program.functions["m0::route_reservation"].clone();
        let (id, sig) = compiler.funcs["m0::route_reservation"].clone();
        let local = compiler.funcs["m0::reserve_local"].0.as_u32();
        let batch = compiler.funcs["m0::reserve_batch"].0.as_u32();
        let mut body = Function::with_name_signature(UserFuncName::user(0, id.as_u32()), sig);
        let mut context = FunctionBuilderContext::new();
        let mut builder = FunctionBuilder::new(&mut body, &mut context);
        compiler.compile_function_body(&mut builder, &mut FnState::new(), &function, None).unwrap();
        builder.seal_all_blocks();
        builder.finalize(compiler.module.target_config());

        let cfg = ControlFlowGraph::with_function(&body);
        let dom = DominatorTree::with_function(&body, &cfg);
        let own = match compiler.runtime.own_call {
            RuntimeId::Slot(slot) => compiler.runtime.imports[slot].bound.unwrap(),
            RuntimeId::Bound(id) => id,
        }.as_u32();
        let root = |value, at| {
            origin(&body, &cfg, &dom, value, at, &mut HashSet::new()).expect("exact arm owner origin")
        };
        let mut calls = [Vec::new(), Vec::new()];
        let (mut births, mut reads, mut drops, mut returns) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut branches = Vec::new();
        for block in body.layout.blocks().filter(|b| dom.is_reachable(*b)) {
            for inst in body.layout.block_insts(block) {
                match body.dfg.insts[inst].opcode() {
                    Opcode::Brif => branches.push(inst),
                    Opcode::Return => returns.push(inst),
                    _ => {}
                }
                let InstructionData::Call { func_ref, .. } = &body.dfg.insts[inst] else { continue; };
                let ExternalName::User(name) = &body.dfg.ext_funcs[*func_ref].name else { continue; };
                let callee = body.params.user_named_funcs()[*name].index;
                if callee == local { calls[0].push(inst); }
                if callee == batch { calls[1].push(inst); }
                if callee != own { continue; }
                let args = body.dfg.inst_args(inst);
                let ValueDef::Result(def, _) = body.dfg.value_def(args[0])
                    else { panic!("ownership op without definition"); };
                let InstructionData::UnaryImm { opcode: Opcode::Iconst, imm } = body.dfg.insts[def]
                    else { panic!("nonconstant ownership op"); };
                match imm.bits() {
                    220 => births.push((inst, body.dfg.inst_results(inst)[0])),
                    222 => drops.push((inst, args[1])),
                    227 => reads.push((inst, args[1])),
                    _ => {}
                }
            }
        }

        let [local_call] = calls[0].as_slice() else { panic!("exactly one local leaf call"); };
        let [batch_call] = calls[1].as_slice() else { panic!("exactly one batch leaf call"); };
        let targets = |br| {
            let [left, right] = body.dfg.insts[br]
                .branch_destination(&body.dfg.jump_tables, &body.dfg.exception_tables)
                else { panic!("expected two physical CFG edges"); };
            (left.block(&body.dfg.value_lists), right.block(&body.dfg.value_lists))
        };
        let common_split: Vec<_> = branches.iter().copied().filter(|&br| {
            let (left, right) = targets(br);
            dom.dominates(left, *local_call, &body.layout) && dom.dominates(right, *batch_call, &body.layout)
        }).collect();
        let [fork] = common_split.as_slice() else { panic!("expected one exhaustive fork of helper calls"); };
        let (left, right) = targets(*fork);
        let in_arm = |arm: Block, inst: Inst| dom.dominates(arm, inst, &body.layout);
        let original_births: Vec<_> = births.iter().copied().filter(|(inst, _)|
            !in_arm(left, *inst) && !in_arm(right, *inst)).collect();
        let [(_, original)] = original_births.as_slice()
            else { panic!("expected one original owner before the fork"); };
        assert_eq!((births.len(), reads.len(), drops.len(), returns.len()), (5, 5, 9, 3));

        let mut current_arms = Vec::new();
        for (arm, call) in [(left, *local_call), (right, *batch_call)] {
            let local_births: Vec<_> = births.iter().copied().filter(|(inst, _)| in_arm(arm, *inst)).collect();
            let [(replace, current), (scratch_birth, scratch)] = local_births.as_slice()
                else { panic!("arm must own exactly its fresh replacement and scratch"); };
            assert!(dom.dominates(*replace, *scratch_birth, &body.layout));
            let local_reads: Vec<_> = reads.iter().copied().filter(|(inst, _)| in_arm(arm, *inst)).collect();
            let [(get_owner, arm_owner), (get_scratch, arm_scratch)] = local_reads.as_slice()
                else { panic!("once-only arm payload reads"); };
            assert_eq!([root(*arm_owner, *get_owner), root(*arm_scratch, *get_scratch)], [*current, *scratch]);
            assert!(dom.dominates(*get_owner, *get_scratch, &body.layout));
            assert!(dom.dominates(*get_scratch, call, &body.layout));

            let call_block = body.layout.inst_block(call).unwrap();
            let branch = body.layout.last_inst(call_block).unwrap();
            assert_eq!(body.dfg.insts[branch].opcode(), Opcode::Brif);
            let (err, ok) = targets(branch);
            let split_drops = |block: Block| {
                drops.iter().filter(|(inst, _)| in_arm(block, *inst))
                    .map(|(inst, arg)| (*inst, root(*arg, *inst))).collect::<Vec<_>>()
            };
            let err_drops = split_drops(err);
            let ok_drops = split_drops(ok);
            assert_eq!(err_drops.iter().map(|(_, v)| *v).collect::<Vec<_>>(), [*scratch, *current]);
            assert_eq!(ok_drops.iter().map(|(_, v)| *v).collect::<Vec<_>>(), [*scratch]);
            assert_eq!(returns.iter().filter(|&&inst| in_arm(err, inst)).count(), 1);
            assert_eq!(returns.iter().filter(|&&inst| in_arm(ok, inst)).count(), 0);

            let replacements: Vec<_> = drops.iter().copied().filter(|(inst, _)|
                in_arm(arm, *inst) && !in_arm(err, *inst) && !in_arm(ok, *inst)).collect();
            let [(retire, retired)] = replacements.as_slice() else { panic!("one old release in each chosen arm"); };
            assert_eq!(root(*retired, *retire), *original);
            assert!(dom.dominates(*replace, *retire, &body.layout));
            assert!(dom.dominates(*retire, *scratch_birth, &body.layout));
            current_arms.push((ok, *current));
        }

        let outside_arms = |inst| !in_arm(left, inst) && !in_arm(right, inst);
        let shared_reads: Vec<_> = reads.iter().copied().filter(|(inst, _)| outside_arms(*inst)).collect();
        let shared_drops: Vec<_> = drops.iter().copied().filter(|(inst, _)| outside_arms(*inst)).collect();
        let [(merged_read, read_owner)] = shared_reads.as_slice() else { panic!("normal join must read its selected owner"); };
        let [(merged_drop, drop_owner)] = shared_drops.as_slice() else { panic!("normal join releases its selected owner once"); };
        let shared_returns: Vec<_> = returns.iter().copied().filter(|inst| outside_arms(*inst)).collect();
        let [ret] = shared_returns.as_slice() else { panic!("expected one normal merged return"); };
        assert!(dom.dominates(*merged_read, *merged_drop, &body.layout));
        assert!(dom.dominates(*merged_drop, *ret, &body.layout));
        let selected = body.dfg.resolve_aliases(*read_owner);
        assert_eq!(body.dfg.resolve_aliases(*drop_owner), selected);
        let ValueDef::Param(merge, slot) = body.dfg.value_def(selected)
            else { panic!("normal owner must be fed by the two successful predecessors"); };
        assert!(dom.dominates(merge, *merged_read, &body.layout));
        let mut joined = [false, false];
        for pred in cfg.pred_iter(merge).filter(|p| dom.is_reachable(p.block)) {
            let arms: Vec<_> = current_arms.iter().enumerate().filter(|(_, (ok, _))| in_arm(*ok, pred.inst)).collect();
            let [(arm_index, (_, live))] = arms.as_slice() else { panic!("one selected success arm per normal edge"); };
            assert!(!joined[*arm_index]);
            let matching: Vec<_> = body.dfg.insts[pred.inst]
                .branch_destination(&body.dfg.jump_tables, &body.dfg.exception_tables)
                .iter().filter(|to| to.block(&body.dfg.value_lists) == merge).collect();
            let [target] = matching.as_slice() else { panic!("one physical successor into the owner join"); };
            let Some(BlockArg::Value(incoming)) = target.args(&body.dfg.value_lists).nth(slot)
                else { panic!("missing selected owner operand on this edge"); };
            assert_eq!(root(incoming, pred.inst), *live);
            joined[*arm_index] = true;
        }
        assert_eq!(joined, [true, true]);
    }
}
