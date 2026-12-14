//! Closed private profiles. The same selector and guard bit can describe
//! a read-only loop; neither grants permission to mutate even one word.
use super::*;
use wang_core::{ir::Update, types::UIntTy};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Writer {
    None,
    I32,
    U8,
}

impl Writer {
    pub(super) fn marker(self) -> i64 {
        match self {
            Self::None => 0,
            Self::I32 => 1 << 46,
            Self::U8 => 3 << 46,
        }
    }
    pub(super) fn mask(self) -> i64 {
        match self {
            Self::None => 0,
            Self::I32 => 4,
            Self::U8 => 8,
        }
    }

    // The shared proof binds each expression and helper. Independently
    // check which lowered stores execute before and after the break.
    pub(super) fn matches(self, plan: &ContinuationPlan, iteration: &Body) -> bool {
        let (slot, ty, expected): (usize, Type, &[(usize, Update)]) = match self {
            Self::None => {
                return !iteration
                    .instructions
                    .iter()
                    .any(|op| matches!(op.op, Statement::Assign(_)))
            }
            Self::I32 => (
                2,
                Type::Int(IntTy::I32),
                &[(3, Update::Compound(BinOp::Add))],
            ),
            Self::U8 => (
                3,
                Type::UInt(UIntTy::U8),
                &[
                    (4, Update::Compound(BinOp::Add)),
                    (5, Update::Set),
                    (6, Update::Compound(BinOp::Div)),
                    (8, Update::Compound(BinOp::Add)),
                ],
            ),
        };
        let Some(sum) = plan.spills.get(slot) else {
            return false;
        };
        if sum.ty != ty || sum.binding == plan.spills[0].binding {
            return false;
        }
        let mut stores = expected.iter();
        for (ordinal, op) in iteration.instructions.iter().enumerate() {
            match &op.op {
                Statement::Assign(store)
                    if store.ty == ty
                        && matches!(store.destination(),Place::Local(name) if name==sum.binding)
                        && stores.next() == Some(&(ordinal, store.update)) => {}
                Statement::Assign(_) => return false,
                Statement::Bind { name, .. } if name == &sum.binding => return false,
                _ => {}
            }
        }
        stores.next().is_none()
    }
}

#[cfg(all(
    test,
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
))]
#[test]
#[ignore = "requires WANG_P01_TYPED_ASYNC=1 when building the compiler"]
fn checked_store_width_and_only_one_root_commit() {
    assert!(wang_core::ir::TYPED_ASYNC_ENABLED);
    for (source, name, trips, guard, slot, field) in [
        (
            include_str!("../../../../wang-core/tests/support/typed_unit_accumulator.wang.txt"),
            "tally",
            4_i64,
            7_usize,
            3_usize,
            3_i64,
        ),
        (
            include_str!("../../../../wang-core/tests/support/typed_unit_loop_workers.wang.txt"),
            "counted",
            3,
            5,
            2,
            1,
        ),
    ] {
        let build = crate::tests::in_memory_build(source);
        let mut compiler = AotCompiler::new(&build, false, None, Vec::new(), false).unwrap();
        let p = compiler.program;
        let key = format!("m{}::{name}", p.entry);
        let worker = &p.functions[&key];
        let plan = p.continuation(&key).unwrap();
        assert!(conditional(p, &key));
        assert!(p.may_unwind_fallible_task(&key));
        assert!(compiler.task_thunk(&key).is_err());
        assert_eq!(
            compiler
                .module
                .declarations()
                .get_function_decl(compiler.funcs[&key].0)
                .linkage,
            Linkage::Local
        );
        if slot == 3 {
            assert!(p.is_async_driver(&format!("m{}::drive", p.entry)));
        }
        let raw = 0x70024 | (trips << 20);
        assert_eq!(plan.packed_targets(), raw);
        assert_eq!(plan.packed_edges(), 0x602);
        let route = compiler.checked_unit_targets(worker, plan).unwrap();
        assert_eq!(
            route,
            raw | UNIT_FLAG | (((slot - 1) as i64) << 41) | (1_i64 << 45) | (field << 46)
        );
        assert!(typed_scope::child_marker(true, plan, route).is_err());
        assert_eq!(plan.slots.len(), slot + 1);
        assert_eq!(plan.spills.len(), slot + 1);
        assert_eq!(plan.counted_loop.as_ref().unwrap().break_at, Some(guard));
        assert_eq!(plan.sites[1].writeback_mask, 1_i64 << slot);
        let reject = |bad: &ContinuationPlan| {
            assert!(targets(p, worker, bad).is_err());
            assert!(compiler.checked_unit_targets(worker, bad).is_err());
        };
        for i in 0..3 {
            let mut bad = plan.clone();
            bad.sites[i].writeback_mask ^= 1 << slot;
            reject(&bad);
            let mut bad = plan.clone();
            bad.sites[i].incoming_mask ^= 4;
            reject(&bad);
        }
        for i in 0..=slot {
            let mut bad = plan.clone();
            bad.spills[i].mutable = !plan.spills[i].mutable;
            reject(&bad);
        }
        for value in [None, Some(3), Some(guard - 1), Some(12 - guard)] {
            let mut bad = plan.clone();
            bad.counted_loop.as_mut().unwrap().break_at = value;
            assert_eq!(bad.packed_targets(), raw);
            reject(&bad);
        }
        let mut bad = plan.clone();
        bad.spills[slot].ty = if slot == 2 {
            Type::UInt(UIntTy::U8)
        } else {
            Type::Int(IntTy::I32)
        };
        reject(&bad);
        let mut bad = plan.clone();
        bad.spills[slot].binding = plan.spills[0].binding.clone();
        reject(&bad);
        let mut bad = plan.clone();
        bad.sites[1].writeback_mask |= 2;
        reject(&bad);
        let mut bad = plan.clone();
        if slot == 3 {
            bad.slots.pop();
        } else {
            bad.slots.push(ResumeSlot::RetainedArc);
        }
        reject(&bad);
        assert!(compiler.resume_thunk(&key).is_ok());
    }
}
