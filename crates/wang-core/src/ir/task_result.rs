//! Checked typed task routes. No representation in the legacy status call ABI.
use crate::{
    ast::{BinOp, Expr, ExprId, ExprKind, Stmt, StrSeg, UnOp},
    checker::{CheckedProject, FnDef, Res},
    types::{IntTy, Type},
};
use super::{executable_body, Call, CallTarget, Code, Inputs, Integer, Statement, TaskJoinForm};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TypedTaskKind { Int32, Int64Capture, Int64, TextCapture, Record }

/// UTF-8 bytes per owned stock typed text capture, not Unicode scalar count.
pub(crate) const STOCK_TYPED_TEXT_BYTES: usize = 4096;
pub(crate) const STOCK_TYPED_RECORD_KEY_BYTES: usize = 256;

impl TypedTaskKind {
    pub fn value_type(self) -> Type {
        if self == Self::Record { return Type::Error; } // nominal type comes from the checked site
        Type::Int(if self.has_wide_result() { IntTy::I64 } else { IntTy::I32 })
    }

    pub(crate) fn has_wide_result(self) -> bool { self == Self::Int64 }
    pub fn task_type(self) -> Type { Type::TaskResult(Box::new(self.value_type())) }

    pub fn capture_type(self) -> Type {
        match self {
            Self::Int32 | Self::Record => Type::Int(IntTy::I32),
            Self::Int64Capture | Self::Int64 => Type::Int(IntTy::I64),
            Self::TextCapture => Type::Str,
        }
    }
}

/// Owned integer transport; never an erased VM or public task value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TypedTaskCapture { Int32(i32), Int64(i64) }

impl TypedTaskCapture {
    pub(crate) fn checked(kind: TypedTaskKind, bits: i64) -> Option<Self> {
        match kind {
            TypedTaskKind::Int32 => Some(Self::Int32(i32::try_from(bits).ok()?)),
            TypedTaskKind::Int64Capture | TypedTaskKind::Int64 => Some(Self::Int64(bits)),
            TypedTaskKind::TextCapture => None,
            TypedTaskKind::Record => Some(Self::Int32(i32::try_from(bits).ok()?)),
        }
    }

    pub fn int32_bits(self) -> Option<i32> {
        match self { Self::Int32(n) => Some(n), Self::Int64(_) => None }
    }

    pub(crate) fn into_bits(self) -> i64 {
        match self { Self::Int32(n) => i64::from(n), Self::Int64(n) => n }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedTypedLaunch {
    pub site: ExprId,
    pub owner_entry: String,
    pub worker: String,
    pub capture: ExprId,
    pub result: TypedTaskKind,
    pub(crate) record_key: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedTypedAwait {
    pub site: ExprId,
    pub owner_entry: String,
    pub launch: ExprId,
    pub task_use: ExprId,
    pub result: TypedTaskKind,
    pub(crate) record_key: Option<String>,
    pub(crate) mode: TypedObservation,
}

/// One compound lexical terminal, not two pairs sharing an ExprId.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CheckedTaskJoinAll {
    pub(crate) site: ExprId,
    pub(crate) uses: [ExprId; 2],
    pub(crate) launches: [CheckedTypedLaunch; 2],
}

impl CheckedTaskJoinAll {
    pub(crate) fn result_type() -> Type {
        Type::ReadOnlyList(Box::new(TypedTaskKind::Int32.value_type()))
    }

    pub(crate) fn binds(&self, project: &CheckedProject, expr: &Expr) -> bool {
        let Some(args) = typed_join_all_operands(expr) else { return false; };
        self.site == expr.id
            && project.types.get(expr.id as usize) == Some(&Self::result_type())
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && args.into_iter().zip(self.uses).all(|(arg, id)| arg.id == id
                && project.types.get(id as usize) == Some(&TypedTaskKind::Int32.task_type())
                && matches!(project.resolutions.get(id as usize), Some(Res::None)))
    }
}

pub(crate) fn typed_join_all_operands(expr: &Expr) -> Option<[&Expr; 2]> {
    let ExprKind::Call { callee, args } = &expr.kind else { return None; };
    let ExprKind::Field { base, name } = &callee.kind else { return None; };
    let [left, right] = args.as_slice() else { return None; };
    (name == "JoinAll" && matches!(&base.kind, ExprKind::Ident(ns) if ns == "Task"))
        .then_some([left, right])
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TypedObservation { Await, JoinResult, CancelAndJoin }

impl TypedObservation {
    pub(crate) fn requires_stock(self) -> bool { self != Self::Await }

    pub(crate) fn value_type(self, payload: Type, kind: TypedTaskKind) -> Option<Type> {
        Some(match self {
            Self::Await => payload,
            Self::JoinResult => TypedResultShape::for_kind(kind)?.layout().ty(),
            Self::CancelAndJoin if kind == TypedTaskKind::Int32 => Type::Bool,
            Self::CancelAndJoin => return None,
        })
    }
}

// This maps admitted checked worker kinds, not a caller-provided layout or
// bit width. It is also the required nominal decoded packet shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TypedResultShape { I32, I64 }

impl TypedResultShape {
    pub(crate) fn for_kind(kind: TypedTaskKind) -> Option<Self> {
        match kind {
            TypedTaskKind::Int32 => Some(Self::I32),
            TypedTaskKind::Int64 => Some(Self::I64),
            _ => None,
        }
    }

    pub(crate) fn kind(self) -> TypedTaskKind {
        match self { Self::I32 => TypedTaskKind::Int32, Self::I64 => TypedTaskKind::Int64 }
    }

    pub(crate) fn layout(self) -> crate::types::InlineSum {
        use crate::types::{InlineSum, SumPayload::Signed, SumWidth};
        let ok = match self { Self::I32 => SumWidth::W32, Self::I64 => SumWidth::W64 };
        InlineSum::Result(Signed(ok), Signed(SumWidth::W32))
    }

    fn capture_ready(self, project: &CheckedProject, expr: &Expr) -> bool {
        if project.types.get(expr.id as usize) != Some(&self.kind().capture_type()) {
            return false;
        }
        match (&expr.kind, self) {
            (ExprKind::Ident(_), _) => matches!(project.resolutions.get(expr.id as usize), Some(Res::None)),
            (_, Self::I32) => matches!(checked_int32_leaf(project, expr, "", 2, &mut 2),
                Some(Int32LeafValue::Constant(_))),
            (ExprKind::Int(_), Self::I64) => matches!(project.resolutions.get(expr.id as usize), Some(Res::None)),
            _ => false,
        }
    }
}

pub(crate) fn typed_wait_operand(expr: &Expr) -> Option<(&Expr, TypedObservation)> {
    match &expr.kind {
        ExprKind::Await(task) => Some((task, TypedObservation::Await)),
        ExprKind::Call { callee, args } => {
            let ExprKind::Field { base, name } = &callee.kind else { return None; };
            let [task] = args.as_slice() else { return None; };
            if !matches!(&base.kind, ExprKind::Ident(ns) if ns == "Task") { return None; }
            Some((task, match name.as_str() {
                "JoinResult" => TypedObservation::JoinResult,
                "CancelAndJoin" => TypedObservation::CancelAndJoin,
                _ => return None,
            }))
        }
        _ => None,
    }
}

/// Layout of a checked typed value, not a target's call-register width or a
/// public serialization format. Storage widths are bound separately.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TypedTaskValueLayout {
    pub bytes: u8,
    pub alignment: u8,
}

impl TypedTaskKind {
    fn capture_layout(self) -> Option<TypedTaskValueLayout> {
        Some(match self {
            Self::Int32 => TypedTaskValueLayout { bytes: 4, alignment: 4 },
            Self::Int64Capture | Self::Int64 => TypedTaskValueLayout { bytes: 8, alignment: 8 },
            Self::TextCapture | Self::Record => return None,
        })
    }
}

/// Shared VM/AOT proof of one checked typed handoff in the original generation.
/// It is not an admission ticket, generic Task handle, scheduler frame or ABI.
pub struct CheckedTypedHandoff<'p> {
    generation: &'p CheckedProject,
    launch: &'p CheckedTypedLaunch,
    wait: &'p CheckedTypedAwait,
    worker: &'p FnDef,
    capture: &'p Expr,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    original: [&'p Expr; 2],
}

impl<'p> CheckedTypedHandoff<'p> {
    pub fn checked(
        project: &'p CheckedProject, owner: &'p FnDef,
        launch_expr: &'p Expr, await_expr: &'p Expr,
    ) -> Option<Self> {
        if project.typed_task_group { return None; }
        let proved = Self::checked_stock_root(project, owner, launch_expr, await_expr)?;
        // The reusable/native handoff describes fixed scalar storage only.
        (!proved.wait.mode.requires_stock() && !matches!(proved.launch.result, TypedTaskKind::TextCapture | TypedTaskKind::Record)).then_some(proved)
    }

    pub(crate) fn checked_stock_root(
        project: &'p CheckedProject, owner: &'p FnDef,
        launch_expr: &'p Expr, await_expr: &'p Expr,
    ) -> Option<Self> {
        if project.main_key().as_deref() != Some(owner.key.as_str()) { return None; }
        Self::checked_owner(project, owner, launch_expr, await_expr)
    }

    fn checked_owner(
        project: &'p CheckedProject, owner: &'p FnDef, launch_expr: &'p Expr, await_expr: &'p Expr,
    ) -> Option<Self> {
        if owner.module != project.entry || !std::ptr::eq(project.functions.get(&owner.key)?, owner) {
            return None;
        }
        let body = executable_body(project, owner).ok()??;
        let mut binding = None;
        let mut observation = None;
        for (position, instruction) in body.executable_prefix().iter().enumerate() {
            let Statement::Bind { name, init } = &instruction.op else { continue; };
            if std::ptr::eq(init, launch_expr) { binding = Some((position, name)); }
            if std::ptr::eq(init, await_expr) { observation = Some((position, name)); }
        }
        let (before, binding) = binding?;
        let (after, observed) = observation?;
        if before >= after { return None; }
        Self::checked_ordered_bindings(project, owner, (binding, launch_expr), (observed, await_expr))
    }

    // Both consumers obtained these exact binding references in executable
    // order from this owner; the rest of the checked handoff is shared.
    fn checked_ordered_bindings(
        project: &'p CheckedProject, owner: &'p FnDef,
        (binding, launch_expr): (&str, &'p Expr), (observed, await_expr): (&str, &'p Expr),
    ) -> Option<Self> {
        // Never make a statement cache or a duplicate numerical ExprId from a
        // different checked generation a substitute for the original source.
        if owner.module != project.entry || !std::ptr::eq(project.functions.get(&owner.key)?, owner) {
            return None;
        }
        let launch = project.typed_task_launch(launch_expr)?;
        let wait = project.typed_task_await(await_expr)?;
        Self::checked_rows(project, owner, (binding, launch_expr), (observed, await_expr), launch, wait)
    }

    fn checked_rows(
        project: &'p CheckedProject, owner: &'p FnDef,
        (binding, launch_expr): (&str, &'p Expr), (observed, await_expr): (&str, &'p Expr),
        launch: &'p CheckedTypedLaunch, wait: &'p CheckedTypedAwait,
    ) -> Option<Self> {
        if !std::ptr::eq(project.functions.get(&owner.key)?, owner) || owner.module != project.entry
            || !launch.binds(project, launch_expr) || !wait.binds(project, await_expr)
        { return None; }
        let (operand, mode) = typed_wait_operand(await_expr)?;
        if mode != wait.mode { return None; }
        if launch.owner_entry != owner.key || wait.owner_entry != owner.key
            || wait.launch != launch.site || wait.result != launch.result || wait.record_key != launch.record_key || binding == observed
            || !matches!(&operand.kind, ExprKind::Ident(name) if name == binding)
        {
            return None;
        }
        let (target, capture) = launch_operands(launch_expr)?;
        let ids = [launch.site, target.id, capture.id, wait.site, wait.task_use];
        if ids.iter().enumerate().any(|(at, id)| ids[..at].contains(id)) {
            return None;
        }
        let capture_type = launch.result.capture_type();
        let result_type = launch.value_type();
        if !matches!(project.types.get(target.id as usize), Some(Type::Fn(params, ret))
            if matches!(params.as_slice(), [input] if input == &capture_type) && ret.as_ref() == &result_type)
        {
            return None;
        }
        let worker = project.functions.get(&launch.worker)?;
        if worker.module != owner.module || worker.key == owner.key || worker.dll.is_some()
            || !launch.matches_worker(worker)
        {
            return None;
        }
        Some(Self { generation: project, launch, wait, worker, capture,
            #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            original: [launch_expr, await_expr],
        })
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fn recoverable_pair(
        project: &'p CheckedProject, owner: &'p FnDef, launch: (&str, &'p Expr),
        wait: (&str, &'p Expr), nested: bool,
    ) -> Option<Self> {
        let site = Self::checked_ordered_bindings(project, owner, launch, wait)?;
        if (nested && !site.wait().mode.requires_stock())
            || (site.wait().result == TypedTaskKind::Int64 && site.wait().mode != TypedObservation::JoinResult)
        { return None; }
        Some(site)
    }

    pub fn matches_generation(&self, project: &CheckedProject) -> bool {
        std::ptr::eq(self.generation, project)
    }

    pub fn launch(&self) -> &'p CheckedTypedLaunch { self.launch }
    pub fn wait(&self) -> &'p CheckedTypedAwait { self.wait }
    pub fn worker(&self) -> &'p FnDef { self.worker }
    pub fn capture(&self) -> &'p Expr { self.capture }
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn original_sites(&self) -> [&'p Expr; 2] { self.original }
    pub fn capture_layout(&self) -> TypedTaskValueLayout {
        // Public construction refuses text; the private stock ownership
        // path borrows only launch/wait, never a native capture layout.
        self.launch.result.capture_layout().expect("fixed-width handoff")
    }
    pub fn result_layout(&self) -> TypedTaskValueLayout {
        let bytes = if self.wait.result.has_wide_result() { 8 } else { 4 };
        TypedTaskValueLayout { bytes, alignment: bytes }
    }
}

/// A single ordinary function identity taken from the original checked
/// project, never an arbitrary callable. Code proof alone has no owner/pool.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct CheckedLinkedI32Root<'p> {
    project: &'p CheckedProject,
    pub(crate) main: &'p FnDef,
    pub(crate) root: CheckedTypedHandoff<'p>,
    pub(crate) child: CheckedTypedHandoff<'p>,
    pub(crate) resume: &'p super::Instruction,
    pub(crate) returned: &'p Expr,
    pub(crate) local: &'p str,
    pub(crate) input: i32,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl<'p> CheckedLinkedI32Root<'p> {
    pub(crate) fn matches(&self, project: &CheckedProject) -> bool {
        std::ptr::eq(self.project, project)
    }

    pub(crate) fn checked(project: &'p CheckedProject) -> Option<Self> {
        Self::checked_entry(project, false)
    }

    /// Checker-only proof for the filesystem package entry before encoding.
    /// The stock cold opener and every runtime grant use the non-package
    /// proof on the separately checked virtual entry, not this proof.
    pub(crate) fn checked_cold_pack_source(project: &'p CheckedProject) -> Option<Self> {
        Self::checked_entry(project, true)
    }

    fn checked_entry(project: &'p CheckedProject, package_source: bool) -> Option<Self> {
        let (offer, wait) = project.linked_i32_parent.as_ref()?;
        let [module] = project.modules.as_slice() else { return None; };
        if module.id != project.entry || module.is_dep != package_source || !module.aliases.is_empty()
            || !module.package_imports.is_empty() || !module.source_file_aliases.is_empty()
            || module.ambiguous_link_target || !project.globals.is_empty()
            || project.functions.len() != 3 || project.typed_task_pairs().count() != 1
            || project.typed_task_group || project.has_stock_typed_observation()
            || project.typed_task_join().is_some() || project.has_typed_helpers()
        { return None; }
        fn body<'p>(project: &'p CheckedProject, owner: &'p FnDef) -> Option<(
            (&'p str, &'p Expr), (&'p str, &'p Expr), &'p super::Instruction, &'p Expr,
        )> {
            let [start, observed, suffix] = executable_body(project, owner).ok()??.instructions.as_ref()
                else { return None; };
            let [Stmt::Let { name: raw_start, init: raw_offer, mutable: false, .. },
                Stmt::Let { name: raw_next, init: raw_wait, mutable: false, .. },
                Stmt::Return { value: Some(raw_return), .. }] = owner.body.as_ref()?.stmts.as_slice()
                else { return None; };
            let Statement::Bind { name: ticket, init: launch } = &start.op else { return None; };
            let Statement::Bind { name: local, init: await_expr } = &observed.op else { return None; };
            let Statement::Return(Some(value)) = &suffix.op else { return None; };
            if raw_start != ticket || raw_next != local || raw_offer.id != launch.id
                || raw_wait.id != await_expr.id || raw_return.id != value.id { return None; }
            Some(((ticket, launch), (local, await_expr), suffix, value))
        }
        let main = project.functions.get(&project.main_key()?)?;
        let int32 = TypedTaskKind::Int32.value_type();
        if main.module != project.entry || main.is_async || main.is_extern || main.dll.is_some()
            || !main.params.is_empty() || !main.type_params.is_empty() || !main.annotations.is_empty()
            || main.generic_instance.is_some() || main.ret != int32 { return None; }
        let (start, observed, _, main_returned) = body(project, main)?;
        let root = CheckedTypedHandoff::checked_ordered_bindings(project, main, start, observed)?;
        let parent = root.worker();
        if root.launch().result != TypedTaskKind::Int32 || root.wait().mode != TypedObservation::Await
            || parent.is_pub || !matches!((&main_returned.kind, project.resolutions.get(main_returned.id as usize)),
               (ExprKind::Ident(name), Some(Res::None)) if name == observed.0)
            || project.types.get(main_returned.id as usize) != Some(&int32)
        { return None; }
        let ExprKind::Int(bits) = &root.capture().kind else { return None; };
        let input = i32::try_from(*bits).ok()?;
        let (parent_start, parent_observed, resume, returned) = body(project, parent)?;
        let child = CheckedTypedHandoff::checked_rows(project, parent, parent_start, parent_observed, offer, wait)?;
        let [(parameter, _)] = parent.params.as_slice() else { return None; };
        let work = child.worker();
        if child.launch().result != TypedTaskKind::Int32 || child.wait().mode != TypedObservation::Await
            || work.is_pub || std::ptr::eq(work, main)
            || !leaf(project, work, TypedTaskKind::Int32)
            || parent_start.0 == parameter || parent_observed.0 == parameter
            || !matches!((&child.capture().kind, project.resolutions.get(child.capture().id as usize)),
                (ExprKind::Ident(name), Some(Res::None)) if name == parameter)
        { return None; }
        checked_int32_leaf(project, returned, parent_observed.0, LEAF_EXPR_DEPTH, &mut { LEAF_EXPR_NODES })?;
        let mut ids = [root.launch().site, root.wait().site, child.launch().site, child.wait().site,
            root.capture().id, child.capture().id, main_returned.id, returned.id];
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) { return None; }
        Some(Self { project, main, root, child, resume, returned, local: parent_observed.0, input })
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) enum CheckedHelperPlan<'p> {
    Plain(CheckedTypedHandoff<'p>),
    Recoverable(Vec<CheckedOwnerAction<'p>>),
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CheckedHelperInput {
    Literal(i32),
    Retired(usize),
    RootRetired(ExprId),
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct CheckedHelperInvocation<'p> {
    pub(crate) original: &'p Expr,
    pub(crate) input: CheckedHelperInput,
    pub(crate) owner: usize,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct CheckedTypedHelperCall<'p> {
    pub(crate) plans: Vec<(&'p FnDef, CheckedHelperPlan<'p>)>,
    pub(crate) calls: Vec<CheckedHelperInvocation<'p>>,
    pub(crate) entry: Vec<CheckedOwnerAction<'p>>,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl<'p> CheckedTypedHelperCall<'p> {
    pub(crate) fn checked(project: &'p CheckedProject) -> Option<Self> {
        if !project.globals.is_empty() { return None; }
        let main = project.functions.get(&project.main_key()?)?;
        let owners = project.typed_helper_keys().map(|key| project.functions.get(key))
            .collect::<Option<Vec<_>>>()?;
        if owners.is_empty() || project.typed_task_group || project.typed_task_join().is_some()
            || project.typed_task_pairs().any(|(launch, wait)| {
                launch.owner_entry != wait.owner_entry || (launch.owner_entry != main.key
                    && !owners.iter().any(|owner| owner.key == launch.owner_entry))
            })
        { return None; }
        let int = Type::Int(IntTy::I32);
        let plain = |f: &FnDef| f.module == project.entry && !f.is_async && !f.is_extern
            && f.dll.is_none() && f.type_params.is_empty() && f.annotations.is_empty()
            && f.generic_instance.is_none() && f.ret == int
            && f.take_params.is_empty() && f.mutable_params.is_empty()
            && f.key == format!("m{}::{}", f.module, f.name);
        if !plain(main) || !main.params.is_empty() { return None; }
        for helper in &owners {
            if !plain(helper) || helper.is_pub || std::ptr::eq(main, *helper)
                || !matches!(helper.params.as_slice(), [(_, ty)] if ty == &int)
            { return None; }
        }
        let (calls, entry) = Self::checked_window(project, main, &owners, &int)?;
        let mut plans = Vec::with_capacity(owners.len());
        for (index, helper) in owners.into_iter().enumerate() {
            if !calls.iter().any(|call| call.owner == index) { return None; }
            let plan = if project.typed_task_pairs().any(|(launch, wait)|
                launch.owner_entry == helper.key && wait.mode.requires_stock())
            {
                let actions = CheckedRootTasks::recoverable_plan(project, helper)?;
                if !actions.iter().all(|a| a.matches_leaves(&|site|
                    site.matches_generation(project) && leaf(project, site.worker(), site.launch().result)))
                { return None; }
                CheckedHelperPlan::Recoverable(actions)
            } else {
                // The legacy plain-await helper retains its exact single-call
                // contract, and cannot borrow another function's structured grant.
                if calls.len() != 1 || project.typed_task_pairs().count() != 1 { return None; }
                CheckedHelperPlan::Plain(Self::checked_plain(project, helper, &int)?)
            };
            plans.push((helper, plan));
        }
        Some(Self { plans, calls, entry })
    }

    fn checked_plain(project: &'p CheckedProject, helper: &'p FnDef, int: &Type)
        -> Option<CheckedTypedHandoff<'p>>
    {
        let [(parameter, _)] = helper.params.as_slice() else { return None; };
        let helper_body = executable_body(project, helper).ok()??;
        let [start, observe, ret] = helper_body.instructions.as_ref() else { return None; };
        let Statement::Bind { init: launch, .. } = &start.op else { return None; };
        let Statement::Bind { name: observed, init: wait } = &observe.op else { return None; };
        let Statement::Return(Some(result)) = &ret.op else { return None; };
        let handoff = CheckedTypedHandoff::checked_owner(project, helper, launch, wait)?;
        let local = |expr: &Expr, expected: &str| {
            matches!(&expr.kind, ExprKind::Ident(name) if name == expected)
                && project.types.get(expr.id as usize) == Some(int)
                && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
        };
        if handoff.launch().result != TypedTaskKind::Int32
            || !local(handoff.capture(), parameter) || !local(result, observed)
            || !leaf(project, handoff.worker(), TypedTaskKind::Int32)
        { return None; }
        Some(handoff)
    }

    fn checked_window(
        project: &'p CheckedProject, main: &'p FnDef, owners: &[&'p FnDef], int: &Type,
    ) -> Option<(Vec<CheckedHelperInvocation<'p>>, Vec<CheckedOwnerAction<'p>>)> {
        let main_body = executable_body(project, main).ok()??;
        let (last, prefix) = main_body.instructions.split_last()?;
        let Statement::Return(Some(returned)) = &last.op else { return None; };
        let checked_local = |expr: &Expr| project.types.get(expr.id as usize) == Some(int)
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None));
        let recognize = |source: &'p Expr, prior: &[(&str, CheckedHelperInput)]| {
            let ExprKind::Call { callee, .. } = &source.kind else { return None; };
            if project.types.get(source.id as usize) != Some(int) { return None; }
            let call = Call::lower(source, project.resolutions.get(source.id as usize)?)?;
            let (CallTarget::Function { module, name, is_extern: false }, [input]) =
                (call.target, call.arguments()) else { return None; };
            let target = project.functions.get(&format!("m{module}::{name}"))?;
            let owner = owners.iter().position(|f| std::ptr::eq(*f, target))?;
            if !matches!(&callee.kind, ExprKind::Ident(name) if name == &target.name)
                || !checked_local(input)
            { return None; }
            let input = match &input.kind {
                ExprKind::Int(bits) => CheckedHelperInput::Literal(i32::try_from(*bits).ok()?),
                ExprKind::Ident(name) => prior.iter().find(|(seen, _)| *seen == name.as_str())?.1,
                _ => return None,
            };
            Some(CheckedHelperInvocation { original: source, input, owner })
        };
        let root_rows = project.typed_task_pairs().filter(|(launch, _)| launch.owner_entry == main.key).count();
        if prefix.is_empty() {
            return (root_rows == 0).then_some((vec![recognize(returned, &[])?], vec![CheckedOwnerAction::Call(0)]));
        }
        if !project.has_stock_typed_observation() || root_rows > crate::checker::MAX_STOCK_TYPED_PAIRS {
            return None;
        }
        // Lowering removes mutability. Pair with the original checked lexical
        // declaration as well. Only closed root pairs and exact calls write
        // these results; no user assignments or aliases. A chosen branch
        // has its own lexical receipts and exports no local result.
        let (_, source_prefix) = main.body.as_ref()?.stmts.split_last()?;
        if prefix.len() != source_prefix.len() { return None; }
        let mut walk = EntryWindow {
            project, main, recognize: &recognize, calls: Vec::new(), proved_root: 0,
            ids: Default::default(),
        };
        let mut scope = EntryReceipts::default();
        let actions = walk.block(prefix, source_prefix, &mut scope, 0)?;
        if walk.proved_root != root_rows || walk.calls.is_empty()
            || (root_rows == 0 && walk.calls.len() < 2)
            || CheckedOwnerAction::min_pairs(&actions) == 0 || !checked_local(returned)
            || !matches!(&returned.kind, ExprKind::Ident(name)
                if Some(name.as_str()) == scope.prior.last().map(|row| row.0))
        { return None; }
        Some((walk.calls, actions))
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
fn checked_local_scalar(project: &CheckedProject, expr: &Expr, depth: usize, local: &impl Fn(&str) -> bool) -> bool {
    if depth == 0 { return false; }
    let Some(ty) = project.types.get(expr.id as usize) else { return false; };
    if !matches!(ty, Type::Int(_) | Type::Bool)
        && ![TypedResultShape::I32, TypedResultShape::I64].iter().any(|shape| ty == &shape.layout().ty())
    {
        return false;
    }
    let inner = |e: &Expr| checked_local_scalar(project, e, depth - 1, local);
    match &expr.kind {
        ExprKind::Int(_) | ExprKind::Bool(_) =>
            matches!(project.resolutions.get(expr.id as usize), Some(Res::None)),
        ExprKind::Ident(name) => local(name) && matches!(project.resolutions.get(expr.id as usize), Some(Res::None)),
        ExprKind::Unary { expr, .. } | ExprKind::Cast { expr, .. } => inner(expr),
        ExprKind::Binary { left, right, .. } => inner(left) && inner(right),
        ExprKind::Match { subject, arms } => inner(subject) && arms.iter().all(|arm|
            matches!(&arm.pattern, crate::ast::MatchPattern::InlineSum { .. })
                && arm.guard.as_ref().is_none_or(inner) && inner(&arm.result)),
        _ => false,
    }
}

/// Only original immutable bindings can supply a retired scalar. Clone the
/// incoming scope for each arm and discard its additions at the merge.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Clone, Default)]
struct EntryReceipts<'p> {
    prior: Vec<(&'p str, CheckedHelperInput)>,
    names: std::collections::BTreeSet<&'p str>,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
struct EntryWindow<'p, 'r, F> {
    project: &'p CheckedProject,
    main: &'p FnDef,
    recognize: &'r F,
    calls: Vec<CheckedHelperInvocation<'p>>,
    proved_root: usize,
    ids: std::collections::BTreeSet<ExprId>,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl<'p, 'r, F> EntryWindow<'p, 'r, F>
where F: Fn(&'p Expr, &[(&'p str, CheckedHelperInput)]) -> Option<CheckedHelperInvocation<'p>>
{
    fn block(
        &mut self, rows: &'p [super::Instruction], source_rows: &'p [Stmt],
        scope: &mut EntryReceipts<'p>, depth: usize,
    ) -> Option<Vec<CheckedOwnerAction<'p>>> {
        if depth > 32 || rows.len() != source_rows.len() { return None; }
        let mut actions = Vec::new();
        let mut pending = None;
        for (row, source) in rows.iter().zip(source_rows) {
            match (&row.op, source) {
                (Statement::Bind { name, init }, Stmt::Let { name: written, init: original, mutable: false, .. }) => {
                    if written != name || original.id != init.id
                        || !scope.names.insert(name.as_str()) || !self.ids.insert(init.id)
                    { return None; }
                    if let Some(launch) = self.project.typed_task_launch(init) {
                        let (_, capture) = launch_operands(init)?;
                        if depth != 0 || launch.result != TypedTaskKind::Int32
                            || !TypedResultShape::I32.capture_ready(self.project, capture)
                            || matches!(&capture.kind, ExprKind::Ident(name)
                                if !scope.prior.iter().any(|(local, _)| *local == name.as_str()))
                            || pending.replace((name.as_str(), init)).is_some()
                        { return None; }
                        continue;
                    }
                    if self.project.typed_task_await(init).is_some() {
                        let site = CheckedTypedHandoff::recoverable_pair(self.project, self.main,
                            pending.take()?, (name, init), false)?;
                        if depth != 0 || site.wait().mode != TypedObservation::Await
                            || site.wait().result != TypedTaskKind::Int32
                            || !leaf(self.project, site.worker(), site.launch().result)
                        { return None; }
                        scope.prior.push((name.as_str(), CheckedHelperInput::RootRetired(site.wait().site)));
                        actions.push(CheckedOwnerAction::Pair(site));
                        self.proved_root += 1;
                        continue;
                    }
                    if pending.is_some() || self.calls.len() == crate::checker::MAX_STOCK_HELPER_CALLS { return None; }
                    let call = (self.recognize)(init, &scope.prior)?;
                    scope.prior.push((name.as_str(), CheckedHelperInput::Retired(self.calls.len())));
                    actions.push(CheckedOwnerAction::Call(self.calls.len()));
                    self.calls.push(call);
                }
                (Statement::Branch { condition, if_true, if_false }, Stmt::If { cond, then_block, else_block, .. }) => {
                    if pending.is_some() || condition.id != cond.id || !self.ids.insert(condition.id)
                        || self.project.types.get(condition.id as usize) != Some(&Type::Bool)
                        || !checked_local_scalar(self.project, condition, 32,
                            &|name| scope.prior.iter().any(|(local, _)| *local == name))
                    { return None; }
                    let yes = self.block(&if_true.instructions, &then_block.stmts, &mut scope.clone(), depth + 1)?;
                    let no = match (if_false, else_block) {
                        (None, None) => Vec::new(),
                        (Some(body), Some(source)) =>
                            self.block(&body.instructions, &source.stmts, &mut scope.clone(), depth + 1)?,
                        _ => return None,
                    };
                    actions.push(CheckedOwnerAction::Choose { condition, yes, no });
                }
                (Statement::Scope(body), Stmt::Block(source)) => {
                    if pending.is_some() { return None; }
                    actions.extend(self.block(&body.instructions, &source.stmts, &mut scope.clone(), depth + 1)?);
                }
                _ => return None,
            }
        }
        pending.is_none().then_some(actions)
    }
}

// An offer site may run only after its capture is ready. A wait is bound
// to the same original receipt, never to a Wang-level Task value.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct CheckedGroupSlot<'p> {
    pub(crate) handoff: CheckedTypedHandoff<'p>,
    pub(crate) offer: usize,
    pub(crate) observe: usize,
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) struct CheckedJoinAll<'p> {
    pub(crate) row: &'p CheckedTaskJoinAll,
    pub(crate) originals: [&'p Expr; 3],
}

// A recoverable scope can choose an original lowered branch while idle.
// Neither unselected rows nor their authority enter a mandatory queue.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) enum CheckedOwnerAction<'p> {
    Pair(CheckedTypedHandoff<'p>),
    Call(usize),
    Choose { condition: &'p Expr, yes: Vec<Self>, no: Vec<Self> },
    Repeat { id: super::LoopId, bounds: &'p super::RangeBounds, body: Vec<Self> },
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl<'p> CheckedOwnerAction<'p> {
    fn min_pairs(actions: &[Self]) -> usize {
        actions.iter().map(|action| match action {
            Self::Pair(_) | Self::Call(_) => 1,
            Self::Choose { yes, no, .. } => Self::min_pairs(yes).min(Self::min_pairs(no)),
            Self::Repeat { .. } => 0, // The dynamic range may have zero turns.
        }).sum()
    }

    fn matches_leaves(&self, check: &impl Fn(&CheckedTypedHandoff<'p>) -> bool) -> bool {
        match self {
            Self::Pair(site) => check(site),
            Self::Call(_) => true, // Its separate checked owner plan proves the leaves.
            Self::Choose { yes, no, .. } => yes.iter().chain(no).all(|action| action.matches_leaves(check)),
            Self::Repeat { body, .. } => body.iter().all(|action| action.matches_leaves(check)),
        }
    }
}

/// Internal checked topology, not an ownership grant or continuation.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
pub(crate) enum CheckedRootTasks<'p> {
    Single(CheckedTypedHandoff<'p>),
    Serial(Vec<CheckedTypedHandoff<'p>>),
    Conditional(Vec<CheckedOwnerAction<'p>>),
    Group(Vec<CheckedGroupSlot<'p>>),
    JoinAll(CheckedJoinAll<'p>),
    Join([CheckedTypedHandoff<'p>; 2]),
    Helper(CheckedTypedHelperCall<'p>),
}

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl<'p> CheckedRootTasks<'p> {
    // Pure source rebind; the real VM separately proves root eligibility and
    // takes the scheduler owner. No source or backend capability is minted.
    pub(crate) fn ordinary(project: &'p CheckedProject, main: &'p FnDef) -> Option<Self> {
        Self::check_root(project, main)?;
        if project.typed_task_join_all.is_some() {
            return Some(Self::JoinAll(Self::join_all(project, main, false)?));
        }
        if project.has_typed_helpers() {
            return Some(Self::Helper(CheckedTypedHelperCall::checked(project)?));
        }
        let shape = if project.typed_task_group {
            Self::group(project, main, false)?
        } else if project.has_stock_typed_observation() {
            Self::recoverable_regions(project, main)?
        } else {
            Self::main_pairs(project, main)?
        };
        let exact_leaf = |site: &CheckedTypedHandoff<'_>| {
            site.matches_generation(project) && leaf(project, site.worker(), site.launch().result)
        };
        match &shape {
            Self::Single(site) if exact_leaf(site) => Some(shape),
            Self::Group(sites) if sites.iter().all(|s| exact_leaf(&s.handoff)) => Some(shape),
            Self::Serial(sites) if sites.iter().all(exact_leaf) => Some(shape),
            Self::Conditional(actions) if actions.iter().all(|a| a.matches_leaves(&exact_leaf)) => Some(shape),
            Self::Join([yes, _]) if exact_leaf(yes) => Some(shape),
            _ => None,
        }
    }

    // Checker-only: a real package entry keeps its package visibility even
    // when the explicit cold encoder nominates it. Archive reopen and stock
    // VM execution still reprove the canonical virtual, non-dependency root.
    pub(crate) fn cold_join_all_for_check(project: &'p CheckedProject, main: &'p FnDef) -> Option<CheckedJoinAll<'p>> {
        Self::check_root(project, main)?;
        let [module] = project.modules.as_slice() else { return None; };
        if module.id != project.entry || main.module != project.entry
            || module.ambiguous_link_target || !module.source_file_aliases.is_empty()
        { return None; }
        Self::join_all(project, main, true)
    }

    // Filesystem packaging presents the selected entry with its normal
    // package visibility. Only the checker may admit that dependent form.
    pub(crate) fn cold_cancel_first_for_check(project: &'p CheckedProject, main: &'p FnDef) -> Option<()> {
        Self::cold_cancel_first(project, main, true)
    }

    // Reopen and stock execution must bind a canonical virtual root. The
    // normal Group proof alone never authorizes a cold stock terminal.
    pub(crate) fn cold_cancel_first_for_run(project: &'p CheckedProject, main: &'p FnDef) -> Option<()> {
        Self::cold_cancel_first(project, main, false)
    }

    fn cold_cancel_first(project: &'p CheckedProject, main: &'p FnDef, cold_entry_check: bool) -> Option<()> {
        Self::check_root(project, main)?;
        let [module] = project.modules.as_slice() else { return None; };
        if module.id != project.entry || main.module != project.entry
            || module.ambiguous_link_target || !module.source_file_aliases.is_empty()
            || !project.typed_task_group || !project.has_stock_typed_observation()
            || project.has_typed_helpers() || project.typed_task_join_all.is_some()
        { return None; }
        let Self::Group(slots) = Self::group(project, main, cold_entry_check)? else { return None; };
        let [first, second] = slots.as_slice() else { return None; };
        ((first.offer, first.observe, first.handoff.wait().mode) == (0, 2, TypedObservation::CancelAndJoin)
            && (second.offer, second.observe, second.handoff.wait().mode) == (1, 3, TypedObservation::Await)
            && slots.iter().all(|slot| slot.handoff.matches_generation(project)
                && leaf(project, slot.handoff.worker(), TypedTaskKind::Int32)))
            .then_some(())
    }

    // Filesystem packaging may prove its selected dependent entry; virtual
    // reopen and the stock terminal must prove the canonical non-dependent root.
    pub(crate) fn cold_join_result_for_check(project: &'p CheckedProject, main: &'p FnDef) -> Option<()> {
        Self::cold_join_result(project, main, true)
    }

    pub(crate) fn cold_join_result_for_run(project: &'p CheckedProject, main: &'p FnDef) -> Option<()> {
        Self::cold_join_result(project, main, false)
    }

    fn cold_join_result(project: &'p CheckedProject, main: &'p FnDef, cold_entry_check: bool) -> Option<()> {
        Self::check_root(project, main)?;
        let [module] = project.modules.as_slice() else { return None; };
        if module.id != project.entry || main.module != project.entry
            || module.ambiguous_link_target || !module.source_file_aliases.is_empty()
            || project.typed_task_group || !project.has_stock_typed_observation()
            || project.has_typed_helpers() || project.typed_task_join_all.is_some()
        { return None; }
        let body = Self::group_body(project, main, cold_entry_check)?;
        let [begin, observe, finish] = body.instructions.as_ref() else { return None; };
        let Statement::Bind { name: ticket, init: launch } = &begin.op else { return None; };
        let Statement::Bind { name: observed, init: join } = &observe.op else { return None; };
        let Statement::Return(Some(result)) = &finish.op else { return None; };
        let handoff = CheckedTypedHandoff::checked_ordered_bindings(project, main,
            (ticket, launch), (observed, join))?;
        let mut rows = project.typed_task_pairs();
        let (recorded_launch, recorded_wait) = rows.next()?;
        let shape = TypedResultShape::for_kind(handoff.wait().result)?;
        if rows.next().is_some() || !std::ptr::eq(handoff.launch(), recorded_launch)
            || !std::ptr::eq(handoff.wait(), recorded_wait)
            || handoff.wait().mode != TypedObservation::JoinResult
            || !handoff.matches_generation(project)
            || !leaf(project, handoff.worker(), shape.kind())
        { return None; }
        let (target, capture) = launch_operands(launch)?;
        let mut ids = vec![launch.id, target.id, capture.id, join.id, handoff.wait().task_use];
        match shape {
            TypedResultShape::I32 => {
                if !matches!(checked_int32_leaf(project, capture, "", 2, &mut 2)?,
                    Int32LeafValue::Constant(_))
                { return None; }
                Self::cold_join_result_suffix(project, result, ticket, observed, &mut ids)
            }
            TypedResultShape::I64 => {
                if !matches!(capture.kind, ExprKind::Int(_))
                    || !shape.capture_ready(project, capture)
                { return None; }
                Self::cold_wide_join_result_suffix(project, result, ticket, observed, &mut ids)
            }
        }
    }

    fn cold_wide_join_result_suffix(
        project: &CheckedProject, expr: &Expr, ticket: &str,
        observed: &str, ids: &mut Vec<ExprId>,
    ) -> Option<()> {
        use crate::types::InlineVariant::{Err, Ok};
        let plan = super::MatchPlan::checked(expr, &project.resolutions)?;
        let subject = plan.subject;
        if !matches!(&subject.kind, ExprKind::Ident(name) if name == observed)
            || project.types.get(subject.id as usize) != Some(&TypedResultShape::I64.layout().ty())
            || !matches!(project.resolutions.get(subject.id as usize), Some(Res::None))
            || ids.contains(&subject.id) || ids.contains(&expr.id) || subject.id == expr.id
            || project.types.get(expr.id as usize) != Some(&Type::Int(IntTy::I32))
        { return None; }
        ids.extend([expr.id, subject.id]);

        // Still returns only a small int32 status; the wide value may be
        // observed once in a proved equality, never cast, returned or kept.
        let mut arms = plan.arms();
        let [Some(hit), Some(miss), Some(error), None] =
            [arms.next(), arms.next(), arms.next(), arms.next()] else { return None; };
        let super::PatternPlan::InlineSum(Ok, Some(wide)) = hit.pattern else { return None; };
        let super::PatternPlan::InlineSum(Ok, _) = miss.pattern else { return None; };
        let super::PatternPlan::InlineSum(Err, Some(code)) = error.pattern else { return None; };
        if wide == ticket || wide == observed || code == ticket || code == observed
            || miss.guard.is_some() || error.guard.is_some()
        { return None; }
        let guard = hit.guard?;
        let Some(Res::Compute { op }) = project.resolutions.get(guard.id as usize) else { return None; };
        let Inputs::Binary(BinOp::Eq, value, literal) = op.bind(guard).ok()? else { return None; };
        if op.code != Code::Binary(BinOp::Eq) || op.integer.is_some()
            || project.types.get(guard.id as usize) != Some(&Type::Bool)
            || !matches!(&value.kind, ExprKind::Ident(name) if name == wide)
            || !matches!(&literal.kind, ExprKind::Int(_))
        { return None; }
        for operand in [value, literal] {
            if project.types.get(operand.id as usize) != Some(&Type::Int(IntTy::I64))
                || !matches!(project.resolutions.get(operand.id as usize), Some(Res::None))
            { return None; }
        }
        for id in [guard.id, value.id, literal.id] {
            if ids.contains(&id) { return None; }
            ids.push(id);
        }
        for status in [hit.result, miss.result] {
            if !matches!(status.kind, ExprKind::Int(_))
                || Self::group_result(project, status, &[], ids, 1, true)? != 0
            { return None; }
        }
        (Self::group_result(project, error.result, &[code], ids, 2, true)? == 1).then_some(())
    }

    fn cold_join_result_suffix(project: &CheckedProject, expr: &Expr, ticket: &str,
        observed: &str, ids: &mut Vec<ExprId>,
    ) -> Option<()> {
        use crate::types::InlineVariant::{Err, Ok};
        let plan = super::MatchPlan::checked(expr, &project.resolutions)?;
        let subject = plan.subject;
        if !matches!(&subject.kind, ExprKind::Ident(name) if name == observed)
            || project.types.get(subject.id as usize) != Some(&TypedResultShape::I32.layout().ty())
            || !matches!(project.resolutions.get(subject.id as usize), Some(Res::None))
            || ids.contains(&subject.id) || ids.contains(&expr.id) || subject.id == expr.id
            || project.types.get(expr.id as usize) != Some(&Type::Int(IntTy::I32))
        { return None; }
        ids.extend([expr.id, subject.id]);
        let mut covered = 0;
        for arm in plan.arms() {
            let super::PatternPlan::InlineSum(variant, Some(binding)) = arm.pattern else { return None; };
            let bit = match variant { Ok => 1, Err => 2, _ => return None };
            if covered & bit != 0 || arm.guard.is_some() || binding == ticket || binding == observed
                || Self::group_result(project, arm.result, &[binding], ids, 2, true)? != 1
            { return None; }
            covered |= bit;
        }
        (covered == 3).then_some(())
    }

    pub(crate) fn deadline(project: &'p CheckedProject, main: &'p FnDef)
        -> Option<CheckedTypedHandoff<'p>>
    {
        Self::check_root(project, main)?;
        let Self::Single(site) = Self::main_pairs(project, main)? else { return None; };
        if site.wait().mode.requires_stock() { return None; }
        site.launch().deadline_proof(project)?;
        Some(site)
    }

    fn check_root(project: &CheckedProject, main: &FnDef) -> Option<()> {
        (project.globals.is_empty()
            && project.main_key().as_deref() == Some(main.key.as_str())
            && std::ptr::eq(project.functions.get(&main.key)?, main)).then_some(())
    }

    fn main_pairs(project: &'p CheckedProject, main: &'p FnDef) -> Option<Self> {
        if project.has_typed_helpers() { return None; }
        if project.typed_task_group || project.has_stock_typed_observation() { return None; }
        let serial = project.uses_serial_typed_pair();
        let body = executable_body(project, main).ok()??;
        let (mut pending, mut joined) = (None, None);
        let mut sites = Vec::new();
        let mut expected = project.typed_task_pairs();
        for instruction in body.executable_prefix() {
            if let Statement::Branch { condition, if_true, if_false } = &instruction.op {
                if let Some((join_condition, alternative)) = project.typed_task_join()
                    .filter(|(join_condition, _)| *join_condition == condition.id)
                {
                    if serial || !sites.is_empty() || joined.is_some()
                        || project.types.get(*join_condition as usize) != Some(&Type::Bool)
                    { return None; }
                    let launch = pending.take()?;
                    let yes = Self::arm_pair(project, main, launch, if_true)?;
                    let no = Self::arm_pair(project, main, launch, if_false.as_ref()?)?;
                    if yes.launch().result != TypedTaskKind::Int32
                        || !std::ptr::eq(yes.launch(), no.launch()) || no.wait() != alternative
                        || yes.wait().site == no.wait().site || yes.wait().task_use == no.wait().task_use
                    { return None; }
                    joined = Some([yes, no]);
                }
            }
            let Statement::Bind { name, init } = &instruction.op else { continue; };
            if let Some(launch) = project.typed_task_launch(init) {
                if sites.len() >= crate::checker::MAX_STOCK_TYPED_PAIRS
                    || joined.is_some() || (!sites.is_empty() && !serial)
                    || (serial && matches!(launch.result, TypedTaskKind::TextCapture | TypedTaskKind::Record))
                    || pending.replace((name.as_str(), init)).is_some()
                { return None; }
            } else if project.typed_task_await(init).is_some() {
                let site = CheckedTypedHandoff::checked_ordered_bindings(
                    project, main, pending.take()?, (name.as_str(), init),
                )?;
                // Match the complete original checker order; never infer a
                // shorter sequence from a truncated executable prefix.
                let (launch, wait) = expected.next()?;
                if !std::ptr::eq(site.launch(), launch) || !std::ptr::eq(site.wait(), wait) {
                    return None;
                }
                sites.push(site);
            }
        }
        if pending.is_some() { return None; }
        if joined.is_none() && expected.next().is_some() { return None; }
        match (serial, sites.len(), joined, project.typed_task_join().is_some()) {
            (false, 1, None, false) => Some(Self::Single(sites.pop()?)),
            (true, 2.., None, false) => Some(Self::Serial(sites)),
            (false, 0, Some(arms), true) => Some(Self::Join(arms)),
            _ => None,
        }
    }

    // Analyze linear execution per lexical region, not global row order.
    // Both arms join only at empty ownership, and only their selected
    // future actions will be handed to runtime.
    fn recoverable_plan(project: &'p CheckedProject, owner: &'p FnDef) -> Option<Vec<CheckedOwnerAction<'p>>> {
        let [module] = project.modules.as_slice() else { return None; };
        let i32_ty = TypedTaskKind::Int32.value_type();
        let root = std::ptr::eq(project.functions.get(&project.main_key()?)?, owner);
        // The helper wrapper separately proves the exact ordinary call, its
        // single parameter and original FnDef. The same body scanner proves
        // its closed ranges, branches and pairs from that owner's rows.
        if !module.aliases.is_empty() || !module.package_imports.is_empty() || module.is_dep
            || owner.ret != i32_ty || owner.is_async || owner.is_extern || owner.dll.is_some()
            || (root && !owner.params.is_empty()) || !owner.type_params.is_empty()
            || !owner.annotations.is_empty() || owner.generic_instance.is_some()
            || project.typed_task_group || project.typed_task_join().is_some()
        { return None; }

        // Repeatable bodies may do only checked scalar/inline Result local
        // work between offers. No arbitrary calls or heap writes may hide
        // runaway work or effects behind the bounded root backedge.
        struct OwnerRegions<'a> {
            project: &'a CheckedProject,
            owner: &'a FnDef,
            seen: std::collections::BTreeSet<ExprId>,
            waits: std::collections::BTreeSet<ExprId>,
            rows: usize,
        }
        impl<'a> OwnerRegions<'a> {
            fn block(&mut self, body: &'a super::Body, depth: usize, can_return: bool, repeating: bool,
                actions: &mut Vec<CheckedOwnerAction<'a>>,
            ) -> Option<()> {
                if depth > 32 { return None; }
                let mut pending = None;
                for instruction in body.executable_prefix() {
                    match &instruction.op {
                        Statement::Bind { name, init } => {
                            if let Some(row) = self.project.typed_task_launch(init) {
                                let shape = TypedResultShape::for_kind(row.result)?;
                                let (_, capture) = launch_operands(init)?;
                                if !shape.capture_ready(self.project, capture)
                                    || pending.replace((name.as_str(), init)).is_some()
                                { return None; }
                                continue;
                            }
                            if self.project.typed_task_await(init).is_some() {
                                let site = CheckedTypedHandoff::recoverable_pair(self.project,
                                    self.owner, pending.take()?, (name, init), depth > 0)?;
                                if !self.seen.insert(site.launch().site) || !self.waits.insert(site.wait().site)
                                { return None; }
                                actions.push(CheckedOwnerAction::Pair(site));
                                continue;
                            }
                        }
                        Statement::Scope(child) => {
                            if pending.is_some() { return None; }
                            self.block(child, depth + 1, false, repeating, actions)?;
                            continue;
                        }
                        Statement::Branch { condition, if_true, if_false } => {
                            if pending.is_some()
                                || self.project.types.get(condition.id as usize) != Some(&Type::Bool)
                                || (repeating && !checked_local_scalar(self.project, condition, 32, &|_| true))
                            { return None; }
                            // Preserve ordinary terminal conditional returns
                            // only if no path-local or later task row remains.
                            let allow_return = can_return && self.seen.len() == self.rows;
                            let mut yes = Vec::new();
                            let mut no = Vec::new();
                            self.block(if_true, depth + 1, allow_return, repeating, &mut yes)?;
                            if let Some(child) = if_false { self.block(child, depth + 1, allow_return, repeating, &mut no)?; }
                            if !yes.is_empty() || !no.is_empty() {
                                actions.push(CheckedOwnerAction::Choose { condition, yes, no });
                            }
                            continue;
                        }
                        Statement::Range { id, bounds, body, .. } => {
                            // Existing evaluated-once, signed, half-open
                            // range only. No live slot crosses the backedge.
                            if pending.is_some() || !matches!(bounds.integer, Integer::Signed(_)) {
                                return None;
                            }
                            let mut turn = Vec::new();
                            if !checked_local_scalar(self.project, &bounds.start, 32, &|_| true) || !checked_local_scalar(self.project, &bounds.end, 32, &|_| true) {
                                return None;
                            }
                            self.block(body, depth + 1, false, true, &mut turn)?;
                            if turn.is_empty() { return None; }
                            actions.push(CheckedOwnerAction::Repeat { id: *id, bounds, body: turn });
                            continue;
                        }
                        _ => {}
                    }
                    if pending.is_some() { return None; }
                    match &instruction.op {
                        Statement::Bind { init, .. } | Statement::Evaluate(init)
                            if !repeating || checked_local_scalar(self.project, init, 32, &|_| true) => {}
                        Statement::Assign(store) if !repeating ||
                            (matches!(store.destination(), super::Place::Local(_))
                                && store.operands().all(|e| checked_local_scalar(self.project, e, 32, &|_| true))) => {}
                        Statement::Return(Some(_)) if can_return && self.seen.len() == self.rows => {}
                        _ => return None,
                    }
                }
                pending.is_none().then_some(())
            }
        }
        let rows = project.typed_task_pairs().filter(|(launch, _)| launch.owner_entry == owner.key).count();
        if rows == 0 || rows > crate::checker::MAX_STOCK_TYPED_PAIRS
            || project.typed_task_pairs().any(|(launch, wait)|
                (root && launch.owner_entry != owner.key) || launch.owner_entry != wait.owner_entry)
        { return None; }
        let mut regions = OwnerRegions { project, owner, rows, seen: Default::default(), waits: Default::default() };
        let mut actions = Vec::new();
        regions.block(executable_body(project, owner).ok()??, 0, true, false, &mut actions)?;
        (regions.seen.len() == rows && CheckedOwnerAction::min_pairs(&actions) != 0).then_some(actions)
    }

    fn recoverable_regions(project: &'p CheckedProject, main: &'p FnDef) -> Option<Self> {
        let actions = Self::recoverable_plan(project, main)?;
        if actions.iter().any(|a| !matches!(a, CheckedOwnerAction::Pair(_))) {
            return Some(Self::Conditional(actions));
        }
        let mut sites: Vec<_> = actions.into_iter().map(|action| match action {
            CheckedOwnerAction::Pair(site) => Some(site),
            _ => None,
        }).collect::<Option<_>>()?;
        if sites.len() == 1 { Some(Self::Single(sites.pop()?)) }
        else { Some(Self::Serial(sites)) }
    }

    // Closed source boundary shared by the group and cold JoinResult proofs.
    fn group_body(project: &'p CheckedProject, main: &'p FnDef, cold_entry_check: bool) -> Option<&'p super::Body> {
        let int = Type::Int(IntTy::I32);
        let [module] = project.modules.as_slice() else { return None; };
        if project.typed_task_join().is_some() || !module.aliases.is_empty()
            || !module.package_imports.is_empty() || (module.is_dep && !cold_entry_check)
            || main.ret != int || main.is_async || main.is_extern || main.dll.is_some()
            || !main.params.is_empty() || !main.type_params.is_empty()
            || !main.annotations.is_empty() || main.generic_instance.is_some()
        { return None; }
        executable_body(project, main).ok()?
    }

    fn join_all(project: &'p CheckedProject, main: &'p FnDef, cold_entry_check: bool) -> Option<CheckedJoinAll<'p>> {
        if !project.typed_task_group || project.has_typed_helpers() || project.typed_task_pairs().next().is_some() {
            return None;
        }
        let row = project.typed_task_join_all.as_ref()?;
        let body = Self::group_body(project, main, cold_entry_check)?;
        let [a, b, close, suffix] = body.instructions.as_ref() else { return None; };
        let Statement::Bind { name: left, init: a } = &a.op else { return None; };
        let Statement::Bind { name: right, init: b } = &b.op else { return None; };
        let Statement::Bind { name, init } = &close.op else { return None; };
        let Statement::Return(Some(returned)) = &suffix.op else { return None; };
        if left == right || name == left || name == right || !row.binds(project, init) { return None; }
        let uses = typed_join_all_operands(init)?;
        let mut seen = std::collections::BTreeSet::from([init.id]);
        for ((expr, binding), (entry, operand)) in
            [(a, left), (b, right)].into_iter().zip(row.launches.iter().zip(uses))
        {
            let (target, capture) = launch_operands(expr)?;
            let worker = project.functions.get(&entry.worker)?;
            if !std::ptr::eq(project.typed_task_launch(expr)?, entry)
                || entry.owner_entry != main.key || entry.result != TypedTaskKind::Int32
                || worker.module != project.entry || !entry.matches_worker(worker)
                || !leaf(project, worker, entry.result)
                || !matches!(&operand.kind, ExprKind::Ident(ticket) if ticket == binding)
                || !matches!(checked_int32_leaf(project, capture, "", 2, &mut 2)?, Int32LeafValue::Constant(_))
                || [expr.id, target.id, capture.id, operand.id].into_iter().any(|id| !seen.insert(id))
            { return None; }
        }
        // Only two exact checked projections of this immutable result may
        // reach the bounded final scalar expression; no escape or coercion.
        let int = TypedTaskKind::Int32.value_type();
        if project.types.get(returned.id as usize) != Some(&int) || !seen.insert(returned.id) {
            return None;
        }
        let Res::Compute { op } = project.resolutions.get(returned.id as usize)? else { return None; };
        if op.integer != Some(Integer::Signed(IntTy::I32)) { return None; }
        let Inputs::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul, lhs, rhs) = op.bind(returned).ok()?
            else { return None; };
        let mut projection_mask = 0;
        for value in [lhs, rhs] {
            let plan = super::IndexPlan::lower(value, &project.types)?;
            let ExprKind::Int(ordinal @ (0 | 1)) = &plan.index.kind else { return None; };
            if project.types.get(value.id as usize) != Some(&int)
                || project.types.get(plan.base.id as usize) != Some(&CheckedTaskJoinAll::result_type())
                || !matches!(&plan.base.kind, ExprKind::Ident(local) if local == name)
                || !matches!(project.resolutions.get(plan.base.id as usize), Some(Res::None))
                || !matches!(project.resolutions.get(plan.index.id as usize), Some(Res::None))
                || [value.id, plan.base.id, plan.index.id].into_iter().any(|id| !seen.insert(id))
            { return None; }
            projection_mask |= 1 << *ordinal;
        }
        (projection_mask == 0b11).then_some(CheckedJoinAll { row, originals: [a, b, init] })
    }

    // A closed, bounded window. Rebind all launches and waits, including
    // their *original* checker table rows. A serial prefix, alias or dead
    // extra statement cannot qualify as a smaller group.
    fn group(project: &'p CheckedProject, main: &'p FnDef, cold_entry_check: bool) -> Option<Self> {
        let body = Self::group_body(project, main, cold_entry_check)?;
        let (suffix, bindings) = body.instructions.split_last()?;
        let width = bindings.len() / 2;
        if bindings.len() != width * 2 || !(2..=crate::checker::MAX_STOCK_TYPED_GROUP).contains(&width) {
            return None;
        }
        let cancelling = project.has_stock_typed_observation();
        if cancelling && width != 2 { return None; }
        let mut pending = std::collections::VecDeque::new();
        let mut rows = project.typed_task_pairs();
        let mut ids = Vec::with_capacity(width * 5);
        let mut names = Vec::with_capacity(width * 2);
        let mut observed = Vec::with_capacity(width);
        let mut cancelled = None;
        let mut sites = Vec::with_capacity(width);
        for (position, instruction) in bindings.iter().enumerate() {
            let Statement::Bind { name, init } = &instruction.op else { return None; };
            if names.contains(&name.as_str()) { return None; }
            names.push(name.as_str());
            if let Some(launch) = project.typed_task_launch(init) {
                if position != 0 && pending.is_empty() { return None; }
                let (row, wait) = rows.next()?;
                let (target, capture) = launch_operands(init)?;
                if !std::ptr::eq(launch, row) || launch.result != TypedTaskKind::Int32 { return None; }
                let capture_ready = match &capture.kind {
                    ExprKind::Ident(local) => observed.contains(&local.as_str())
                        && matches!(project.resolutions.get(capture.id as usize), Some(Res::None)),
                    ExprKind::Int(_) | ExprKind::Unary { op: UnOp::Neg, .. } =>
                        matches!(checked_int32_leaf(project, capture, "", 2, &mut 2)?, Int32LeafValue::Constant(_)),
                    _ => false,
                };
                if !capture_ready { return None; }
                for id in [launch.site, target.id, capture.id, wait.site, wait.task_use] {
                    if ids.contains(&id) { return None; }
                    ids.push(id);
                }
                pending.push_back((position, name.as_str(), init, launch, wait));
            } else {
                let (offer, ticket, start, launch, wait) = pending.pop_front()?;
                let handoff = CheckedTypedHandoff::checked_ordered_bindings(project, main,
                    (ticket, start), (name, init))?;
                if !std::ptr::eq(handoff.launch(), launch) || !std::ptr::eq(handoff.wait(), wait) {
                    return None;
                }
                match wait.mode {
                    TypedObservation::Await if !cancelling || (offer, position) == (1, 3) => {
                        // Cancellation is a Bool and cannot introduce a later capture.
                        observed.push(name.as_str());
                    }
                    TypedObservation::CancelAndJoin if cancelling && (offer, position) == (0, 2)
                        && pending.len() == 1 =>
                    {
                        cancelled = Some(name.as_str());
                    }
                    _ => return None,
                }
                sites.push(CheckedGroupSlot { handoff, offer, observe: position });
            }
        }
        if !pending.is_empty() || rows.next().is_some() || sites.len() != width { return None; }
        let Statement::Return(Some(result)) = &suffix.op else { return None; };
        if cancelling {
            Self::group_cancel_result(project, result, cancelled?, &observed, &mut ids)?;
        } else {
            Self::group_result(project, result, &observed, &mut ids, width, false)?;
        }
        Some(Self::Group(sites))
    }

    // This suffix has no scheduling authority: both slots are consumed
    // before the ordinary VM evaluates the Bool and the selected scalar arm.
    fn group_cancel_result(project: &CheckedProject, expr: &Expr, cancelled: &str,
        observed: &[&str], visited: &mut Vec<ExprId>,
    ) -> Option<()> {
        let plan = super::MatchPlan::checked(expr, &project.resolutions)?;
        let subject = plan.subject;
        if !matches!(&subject.kind, ExprKind::Ident(name) if name == cancelled)
            || project.types.get(subject.id as usize) != Some(&Type::Bool)
            || !matches!(project.resolutions.get(subject.id as usize), Some(Res::None))
            || visited.contains(&subject.id) || visited.contains(&expr.id) || subject.id == expr.id
            || project.types.get(expr.id as usize) != Some(&Type::Int(IntTy::I32))
        {
            return None;
        }
        visited.extend([expr.id, subject.id]);
        let mut count = 0;
        for arm in plan.arms() {
            let super::PatternPlan::Constant(literal) = arm.pattern else { return None; };
            if count >= 2 || arm.guard.is_some() || !matches!(&literal.kind, ExprKind::Bool(_))
                || !matches!(project.resolutions.get(literal.id as usize), Some(Res::None))
                || visited.contains(&literal.id)
            { return None; }
            count += 1;
            visited.push(literal.id);
            if Self::group_result(project, arm.result, observed, visited, 2, true)? == 0 { return None; }
        }
        if count != 2 { return None; }
        // Shared pattern proof checks both exact Bool literals and exhaustive
        // coverage. The ordinary VM still evaluates the written match.
        plan.exact_scalar(&project.types, &Type::Int(IntTy::I32))?;
        Some(())
    }

    // Finite arithmetic over distinct observed locals. A proved terminal arm
    // can also combine its bound scalar with an exact checked int32 literal.
    fn group_result(project: &CheckedProject, expr: &Expr, observed: &[&str],
        visited: &mut Vec<ExprId>, budget: usize, literals: bool,
    ) -> Option<usize> {
        if budget == 0 || visited.contains(&expr.id)
            || project.types.get(expr.id as usize) != Some(&Type::Int(IntTy::I32))
        { return None; }
        visited.push(expr.id);
        match (&expr.kind, project.resolutions.get(expr.id as usize)?) {
            (ExprKind::Ident(name), Res::None) =>
                observed.iter().position(|local| name.as_str() == *local).map(|slot| 1 << slot),
            (ExprKind::Int(bits), Res::None) if literals && i32::try_from(*bits).is_ok() => Some(0),
            (_, Res::Compute { op }) if budget > 1 && op.integer == Some(Integer::Signed(IntTy::I32)) => {
                let Inputs::Binary(BinOp::Add | BinOp::Sub | BinOp::Mul, lhs, rhs) = op.bind(expr).ok()?
                    else { return None; };
                let left = Self::group_result(project, lhs, observed, visited, budget - 1, literals)?;
                let right = Self::group_result(project, rhs, observed, visited, budget - 1, literals)?;
                (left & right == 0).then_some(left | right)
            }
            _ => None,
        }
    }

    fn arm_pair(project: &'p CheckedProject, main: &'p FnDef, launch: (&str, &'p Expr),
        arm: &'p super::Body) -> Option<CheckedTypedHandoff<'p>>
    {
        let Statement::Bind { name, init } = &arm.executable_prefix().first()?.op else { return None; };
        CheckedTypedHandoff::checked_ordered_bindings(project, main, launch, (name.as_str(), init))
    }
}

pub(crate) fn launch_operands(expr: &Expr) -> Option<(&Expr, &Expr)> {
    let ExprKind::Call { callee, args } = &expr.kind else { return None };
    let ExprKind::Field { base, name } = &callee.kind else { return None };
    let [worker, capture] = args.as_slice() else { return None };
    (name == "Launch" && matches!(&base.kind, ExprKind::Ident(ns) if ns == "Task"))
        .then_some((worker, capture))
}


fn result_type(kind: TypedTaskKind, record: Option<&String>) -> Type {
    match (kind, record) {
        (TypedTaskKind::Record, Some(key)) => Type::Struct(key.clone()),
        (TypedTaskKind::Record, None) | (_, Some(_)) => Type::Error,
        _ => kind.value_type(),
    }
}

impl CheckedTypedLaunch {
    pub(crate) fn value_type(&self) -> Type { result_type(self.result, self.record_key.as_ref()) }

    pub(crate) fn matches_worker(&self, worker: &FnDef) -> bool {
        if self.result == TypedTaskKind::Record {
            worker.ret == self.value_type() && worker_shape(worker, Type::Int(IntTy::I32)) && !worker.is_pub
        } else {
            self.record_key.is_none() && signature(worker, self.result)
        }
    }

    pub(crate) fn binds(&self, project: &CheckedProject, expr: &Expr) -> bool {
        let Some((target, capture)) = launch_operands(expr) else { return false };
        self.site == expr.id && self.capture == capture.id
            && project.types.get(expr.id as usize) == Some(&Type::TaskResult(Box::new(self.value_type())))
            && project.types.get(capture.id as usize) == Some(&self.result.capture_type())
            && matches!(project.resolutions.get(expr.id as usize), Some(Res::None))
            && matches!((&target.kind, project.resolutions.get(target.id as usize)),
                (ExprKind::Ident(written), Some(Res::FnRef { module, name }))
                    if written == name && self.worker == format!("m{module}::{name}"))
    }
}

/// One staged scalar continuation, not a checker grant or a legacy Task
/// status operand. VM/native admission may only consume a fresh proof of
/// this exact source once both checked execution paths are available.
#[allow(dead_code)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CheckedTypedDeadline {
    pub(crate) owner_entry: String,
    pub(crate) worker: String,
    pub(crate) launch: ExprId,
    pub(crate) target: ExprId,
    pub(crate) capture: ExprId,
    pub(crate) root_await: ExprId,
    pub(crate) producer: ExprId,
    pub(crate) duration: ExprId,
    pub(crate) worker_await: ExprId,
    pub(crate) join: ExprId,
    pub(crate) receiver: ExprId,
    pub(crate) assertion: ExprId,
    pub(crate) condition: ExprId,
    pub(crate) returned: ExprId,
}

impl CheckedTypedLaunch {
    #[allow(dead_code)]
    pub(crate) fn deadline_proof(&self, project: &CheckedProject) -> Option<CheckedTypedDeadline> {
        if self.result != TypedTaskKind::Int32 || project.modules.len() != 1
            || project.main_key().as_deref() != Some(self.owner_entry.as_str())
        {
            return None;
        }
        let worker = project.functions.get(&self.worker)?;
        if worker.module != project.entry || worker.is_pub || !signature(worker, self.result) {
            return None;
        }
        let root = project.functions.get(&self.owner_entry)?.body.as_ref()?;
        let launch = root.stmts.iter().find_map(|stmt| {
            if let Stmt::Let { init, mutable: false, .. } = stmt {
                (project.typed_task_launch(init) == Some(self)).then_some(init)
            } else {
                None
            }
        })?;
        let (target, _) = launch_operands(launch)?;
        let root_await = root.stmts.iter().find_map(|stmt| {
            let Stmt::Let { mutable: false, init, .. } = stmt else { return None };
            let await_site = project.typed_task_await(init)?;
            (await_site.launch == self.site).then_some(init.id)
        })?;
        // This continuation never participates in normal async dispatch,
        // callable aliasing, extension dispatch, or another producer route.
        for (index, res) in project.resolutions.iter().enumerate() {
            let (module, name) = match res {
                Res::FnRef { module, name } if index != target.id as usize => (module, name),
                Res::Fn { module, name, .. } | Res::Extension { module, name } => (module, name),
                _ => continue,
            };
            if *module == worker.module && name == &worker.name {
                return None;
            }
        }

        let parameter = &worker.params[0].0;
        let stmts = &worker.body.as_ref()?.stmts;
        let [
            Stmt::Let { name: deadline, mutable: false, init: producer, .. },
            Stmt::Let { name: ready, mutable: false, init: pending, .. },
            Stmt::Expr(assertion),
            Stmt::Return { value: Some(returned), .. },
        ] = stmts.as_slice() else {
            return None;
        };
        if deadline == ready || deadline == parameter || ready == parameter {
            return None;
        }
        let resolution = |expr: &Expr| project.resolutions.get(expr.id as usize);
        let ty = |expr: &Expr| project.types.get(expr.id as usize);
        let local = |expr: &Expr, binding: &str, want: &Type| {
            matches!(&expr.kind, ExprKind::Ident(name) if name == binding)
                && matches!(resolution(expr), Some(Res::None))
                && ty(expr) == Some(want)
        };
        let int32 = self.result.value_type();
        if ty(producer) != Some(&Type::Task) || !local(returned, parameter, &int32) {
            return None;
        }
        let ExprKind::Call { callee, .. } = &producer.kind else { return None };
        let ExprKind::Field { base, name } = &callee.kind else { return None };
        if name != "AfterMs" || !matches!(&base.kind, ExprKind::Ident(ns) if ns == "Task") {
            return None;
        }
        let producer_call = Call::lower(producer, resolution(producer)?)?;
        let (CallTarget::Builtin("Task.AfterMs"), [duration]) =
            (producer_call.target, producer_call.arguments()) else { return None };
        if !local(duration, parameter, &int32) {
            return None;
        }

        let ExprKind::Await(join) = &pending.kind else { return None };
        if ty(pending) != Some(&Type::Bool) || ty(join) != Some(&Type::Bool) {
            return None;
        }
        let Res::Compute { op } = resolution(pending)? else { return None };
        if op.code != Code::AwaitTaskJoin(TaskJoinForm::MethodReceiver) {
            return None;
        }
        let Inputs::AwaitTaskJoin(join_operand) = op.bind(pending).ok()? else { return None };
        let join_call = Call::lower(join, resolution(join)?)?;
        let (CallTarget::BuiltinMethod { name: "Join", receiver }, []) =
            (join_call.target, join_call.arguments()) else { return None };
        if receiver.id != join_operand.task.id || !local(receiver, deadline, &Type::Task) {
            return None;
        }

        let ExprKind::Call { callee, .. } = &assertion.kind else { return None };
        if !matches!(&callee.kind, ExprKind::Ident(name) if name == "Assert") {
            return None;
        }
        let assert_call = Call::lower(assertion, resolution(assertion)?)?;
        let (CallTarget::Builtin("Assert"), [condition]) =
            (assert_call.target, assert_call.arguments()) else { return None };
        if !local(condition, ready, &Type::Bool) {
            return None;
        }

        // Seal the same four source roots in the executable body, not
        // merely spellings in the raw syntax or an unrelated call plan.
        let body = executable_body(project, worker).ok()??;
        let [bind_timer, bind_ready, check_ready, return_value] = body.instructions.as_ref()
            else { return None };
        if !matches!(&bind_timer.op, Statement::Bind { name, init }
            if name == deadline && init.id == producer.id)
            || !matches!(&bind_ready.op, Statement::Bind { name, init }
                if name == ready && init.id == pending.id)
            || !matches!(&check_ready.op, Statement::Evaluate(expr) if expr.id == assertion.id)
            || !matches!(&return_value.op, Statement::Return(Some(expr)) if expr.id == returned.id)
        {
            return None;
        }
        Some(CheckedTypedDeadline {
            owner_entry: self.owner_entry.clone(),
            worker: self.worker.clone(),
            launch: self.site,
            target: target.id,
            capture: self.capture,
            root_await,
            producer: producer.id,
            duration: duration.id,
            worker_await: pending.id,
            join: join.id,
            receiver: receiver.id,
            assertion: assertion.id,
            condition: condition.id,
            returned: returned.id,
        })
    }
}

impl CheckedTypedAwait {
    pub(crate) fn binds(&self, project: &CheckedProject, expr: &Expr) -> bool {
        let Some((task, mode)) = typed_wait_operand(expr) else { return false; };
        if mode != self.mode { return false; }
        let payload = result_type(self.result, self.record_key.as_ref());
        let Some(result) = mode.value_type(payload.clone(), self.result) else { return false; };
        self.site == expr.id && self.task_use == task.id
            && matches!(&task.kind, ExprKind::Ident(_))

            && project.types.get(expr.id as usize) == Some(&result)
            && project.types.get(task.id as usize) == Some(&Type::TaskResult(Box::new(payload)))
            && matches!(project.resolutions.get(task.id as usize), Some(Res::None))
    }
}

pub(crate) fn signature(worker: &FnDef, kind: TypedTaskKind) -> bool {

    kind != TypedTaskKind::Record && worker.ret == kind.value_type() && worker_shape(worker, kind.capture_type())
}

fn worker_shape(worker: &FnDef, capture: Type) -> bool {
    matches!(worker.params.as_slice(), [(_, arg)] if arg == &capture)
        && worker.is_async && !worker.is_extern && worker.type_params.is_empty()
        && worker.generic_instance.is_none() && !worker.is_specialization_template()
        && worker.mutable_params.is_empty() && worker.take_params.is_empty()
        && worker.annotations.is_empty() && worker.key == format!("m{}::{}", worker.module, worker.name)
}

// This proof is shared by the checked VM and the sealed FS codegen. A
// valid expression can either be known or depend on the one immutable
// parameter. VM canonicalizes per operation; the typed-only native path
// does the same. No other native function uses this width policy.
#[derive(Clone, Copy)]
enum Int32LeafValue {
    ParameterDependent,
    Constant(i32),
}

const LEAF_EXPR_DEPTH: u8 = 8;
const LEAF_EXPR_NODES: u8 = 31;

fn checked_int32_leaf(
    project: &CheckedProject, expr: &Expr, parameter: &str, depth: u8, nodes: &mut u8,
) -> Option<Int32LeafValue> {
    use Int32LeafValue::{Constant, ParameterDependent};

    if depth == 0 || *nodes == 0 { return None; }
    *nodes -= 1;
    let nominal = Type::Int(IntTy::I32);
    if project.types.get(expr.id as usize) != Some(&nominal) { return None; }
    let res = project.resolutions.get(expr.id as usize)?;
    match (&expr.kind, res) {
        (ExprKind::Ident(name), Res::None) if name == parameter => Some(ParameterDependent),
        (ExprKind::Int(n), Res::None) => Some(Constant(i32::try_from(*n).ok()?)),
        (ExprKind::Unary { op: UnOp::Neg, expr: inner }, Res::Compute { op }) => {
            if op.code != Code::Unary(UnOp::Neg) { return None; }
            if let (ExprKind::Int(magnitude), None) = (&inner.kind, op.integer) {
                // The checker models a negative token pair as one signed
                // literal, including MIN. Only this synthetic literal may
                // carry its positive magnitude through the wider type.
                if depth <= 1 || *nodes == 0
                    || project.types.get(inner.id as usize) != Some(&Type::Int(IntTy::I64))
                    || !matches!(project.resolutions.get(inner.id as usize), Some(Res::None))
                    || *magnitude < 0
                {
                    return None;
                }
                *nodes -= 1;
                let signed = i32::try_from(magnitude.checked_neg()?).ok()?;
                Some(Constant(signed))
            } else {
                if op.integer != Some(Integer::Signed(IntTy::I32)) { return None; }
                Some(match checked_int32_leaf(project, inner, parameter, depth - 1, nodes)? {
                    Constant(n) => Constant(n.wrapping_neg()),
                    ParameterDependent => ParameterDependent,
                })
            }
        }
        (ExprKind::Binary { op: binary, left, right }, Res::Compute { op }) => {
            if !matches!(binary, BinOp::Add | BinOp::Sub | BinOp::Mul)
                || op.integer != Some(Integer::Signed(IntTy::I32))
            {
                return None;
            }
            let a = checked_int32_leaf(project, left, parameter, depth - 1, nodes)?;
            let b = checked_int32_leaf(project, right, parameter, depth - 1, nodes)?;
            let value = match (a, b) {
                (Constant(a), Constant(b)) => Constant(match binary {
                    BinOp::Add => a.wrapping_add(b),
                    BinOp::Sub => a.wrapping_sub(b),
                    BinOp::Mul => a.wrapping_mul(b),
                    _ => return None,
                }),
                _ => ParameterDependent,
            };
            match op.code {
                Code::Binary(checked) if checked == *binary => Some(value),
                // Even a folded op must have allowed source operands and
                // the exact canonical signed bits.
                Code::Constant(bits)
                    if matches!(value, Constant(expected) if i64::from(expected) == bits) =>
                {
                    Some(value)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

fn checked_int32_assertion(project: &CheckedProject, condition: &Expr, parameter: &str) -> bool {
    if project.types.get(condition.id as usize) != Some(&Type::Bool) {
        return false;
    }
    let res = project.resolutions.get(condition.id as usize);
    if matches!((&condition.kind, res), (ExprKind::Bool(false), Some(Res::None))) {
        return true;
    }
    let (ExprKind::Binary { op, left, right }, Some(Res::Compute { op: checked })) =
        (&condition.kind, res)
    else {
        return false;
    };
    if !matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
        || checked.code != Code::Binary(*op)
        || checked.integer.is_some()
        || left.id == right.id || left.id == condition.id || right.id == condition.id
    {
        return false;
    }

    let operand = |value: &Expr| {
        // Only the immutable parameter and a signed literal can reach the
        // existing VM/native comparison. In particular a folded calculation
        // is not a literal, and a cast cannot turn a wider value into one.
        match &value.kind {
            ExprKind::Ident(_) | ExprKind::Int(_) => {}
            ExprKind::Unary { op: UnOp::Neg, expr } if matches!(&expr.kind, ExprKind::Int(_)) => {}
            _ => return None,
        }
        let mut nodes = 2;
        checked_int32_leaf(project, value, parameter, 2, &mut nodes)
    };
    use Int32LeafValue::{Constant, ParameterDependent};
    matches!((operand(left), operand(right)),
        (Some(ParameterDependent), Some(Constant(_)))
        | (Some(Constant(_)), Some(ParameterDependent)))
}

// A deliberately separate I64 input shape. Exact comparison proves that
// the full-width capture is used, not narrowed to an I32 or float carrier.
fn checked_int64_capture_leaf(project: &CheckedProject, body: &super::Body, parameter: &str) -> bool {
    let [check, ret] = body.instructions.as_ref() else { return false; };
    let (Statement::Evaluate(assertion), Statement::Return(Some(result))) = (&check.op, &ret.op)
        else { return false; };
    if !matches!((&result.kind, project.resolutions.get(result.id as usize)),
        (ExprKind::Int(n), Some(Res::None)) if i32::try_from(*n).is_ok())
        || project.types.get(result.id as usize) != Some(&TypedTaskKind::Int32.value_type())
    {
        return false;
    }
    let Some(call) = project.resolutions.get(assertion.id as usize)
        .and_then(|res| Call::lower(assertion, res)) else { return false; };
    let (CallTarget::Builtin("Assert"), [condition]) = (call.target, call.arguments()) else { return false; };
    let (ExprKind::Binary { op: BinOp::Eq, left, right }, Some(Res::Compute { op })) =
        (&condition.kind, project.resolutions.get(condition.id as usize)) else { return false; };
    if op.code != Code::Binary(BinOp::Eq) || op.integer.is_some()
        || project.types.get(condition.id as usize) != Some(&Type::Bool)
        || left.id == right.id || condition.id == left.id || condition.id == right.id
    {
        return false;
    }
    let i64_operand = |expr: &Expr| project.types.get(expr.id as usize) == Some(&Type::Int(IntTy::I64))
        && matches!(project.resolutions.get(expr.id as usize), Some(Res::None));
    let local = |expr: &Expr| i64_operand(expr) && matches!(&expr.kind, ExprKind::Ident(name) if name == parameter);
    let literal = |expr: &Expr| i64_operand(expr) && matches!(&expr.kind, ExprKind::Int(_));
    (local(left) && literal(right)) || (literal(left) && local(right))
}

// Real checked control flow, not an arbitrary callback or text operation.
fn stock_text_dispatch_leaf(project: &CheckedProject, body: &super::Body, parameter: &str) -> Option<()> {
    let [entry] = body.instructions.as_ref() else { return None; };
    let Statement::Branch { condition, if_true, if_false: Some(if_false) } = &entry.op else { return None; };
    if !matches!(&condition.kind, ExprKind::Binary { op: BinOp::Eq, .. }) { return None; }
    let Some(Res::Compute { op }) = project.resolutions.get(condition.id as usize) else { return None; };
    let Inputs::Binary(BinOp::Eq, left, right) = op.bind(condition).ok()? else { return None; };
    if op.code != Code::Binary(BinOp::Eq) || op.integer.is_some()
        || project.types.get(condition.id as usize) != Some(&Type::Bool)
        || left.id == right.id || left.id == condition.id || right.id == condition.id
    { return None; }
    let exact_text = |expr: &Expr| project.types.get(expr.id as usize) == Some(&Type::Str)
        && matches!(project.resolutions.get(expr.id as usize), Some(Res::None));
    let local = |expr: &Expr| exact_text(expr) && matches!(&expr.kind, ExprKind::Ident(name) if name == parameter);
    let literal = |expr: &Expr| {
        let ExprKind::Str(parts) = &expr.kind else { return false; };
        exact_text(expr) && parts.iter().try_fold(0usize, |total, part| match part {
            StrSeg::Text(text) => total.checked_add(text.len()).filter(|n| *n <= STOCK_TYPED_TEXT_BYTES),
            StrSeg::Expr(_) => None,
        }).is_some()
    };
    if !(local(left) && literal(right) || literal(left) && local(right)) { return None; }
    let result = |arm: &super::Body| {
        let [ret] = arm.instructions.as_ref() else { return false; };
        let Statement::Return(Some(value)) = &ret.op else { return false; };
        project.types.get(value.id as usize) == Some(&Type::Int(IntTy::I32))
            && matches!((&value.kind, project.resolutions.get(value.id as usize)),
                (ExprKind::Int(n), Some(Res::None)) if i32::try_from(*n).is_ok())
    };
    (result(if_true) && result(if_false)).then_some(())
}


pub(crate) fn stock_record_fields(project: &CheckedProject, key: &str) -> Option<u8> {
    use crate::layout::ValueFieldKind;
    if key.is_empty() || key.len() > STOCK_TYPED_RECORD_KEY_BYTES { return None; }
    let def = project.structs.get(key)?;
    let layout = project.value_layout(key)?;
    let len = def.fields.len();
    if def.key != key || def.module != project.entry || !def.is_value || !(1..=4).contains(&len)
        || layout.fields.len() != len || layout.align != 4 || layout.size != (len * 4) as u32
        || !layout.is_pod()
    { return None; }
    for (i, ((name, ty, _), field)) in def.fields.iter().zip(&layout.fields).enumerate() {
        let slot = field.checked_slot(ty)?;
        if ty != &Type::Int(IntTy::I32) || &field.name != name || !matches!(slot.kind, ValueFieldKind::Int32)
            || slot.words() != (i..i+1) || !def.readonly_fields.contains(name)
        { return None; }
    }
    Some(len as u8)
}

fn stock_record_leaf(project: &CheckedProject, worker: &FnDef) -> Option<()> {
    if project.typed_record_worker() != Some(worker.key.as_str()) || worker.is_pub
        || !worker_shape(worker, Type::Int(IntTy::I32))
        || !std::ptr::eq(project.functions.get(&worker.key)?, worker)
    { return None; }
    let Type::Struct(key) = &worker.ret else { return None; };
    let count = stock_record_fields(project, key)?;
    let body = executable_body(project, worker).ok()??;

    let ret = match body.instructions.as_ref() {
        [ret] => ret,
        [check, ret] => {
            let Statement::Evaluate(assertion) = &check.op else { return None; };
            let call = Call::lower(assertion, project.resolutions.get(assertion.id as usize)?)?;
            let (CallTarget::Builtin("Assert"), [condition]) = (call.target, call.arguments()) else { return None; };
            if !matches!((&condition.kind, project.resolutions.get(condition.id as usize)),
                (ExprKind::Bool(false), Some(Res::None)))
                || project.types.get(condition.id as usize) != Some(&Type::Bool)
            { return None; }
            ret
        }
        _ => return None,
    };
    let Statement::Return(Some(literal)) = &ret.op else { return None; };
    if project.types.get(literal.id as usize) != Some(&worker.ret) { return None; }
    let plan = super::ConstructorPlan::lower(project, literal).ok()?;
    if plan.definition.key != *key { return None; }
    let mut fields = 0u8;
    for field in plan.initializers() {
        let field = field.ok()?;
        let mut nodes = LEAF_EXPR_NODES;
        checked_int32_leaf(project, field.expression, &worker.params.first()?.0, LEAF_EXPR_DEPTH, &mut nodes)?;
        fields += 1;
    }
    (fields == count).then_some(())
}

// This is a source proof, not an observed/retired outcome. Only the
// accepted worker can produce its actual rejection, and only its original
// observer can consume that rejection after retirement.
#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct AuthoredLeafRejection { assertion: ExprId, result: TypedResultShape }

#[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
impl AuthoredLeafRejection {
    pub(crate) fn result_shape(&self) -> TypedResultShape { self.result }

    pub(crate) fn prove(
        project: &CheckedProject, module: usize, name: &str, result: TypedResultShape,
        diagnostics: &[crate::Diagnostic],
    ) -> Option<Self> {
        let worker = project.functions.get(&format!("m{module}::{name}"))?;
        if worker.module != module || worker.name != name || worker.dll.is_some()
            || !leaf(project, worker, result.kind()) { return None; }
        let body = executable_body(project, worker).ok()??;
        let [check, _] = body.instructions.as_ref() else { return None; };
        let Statement::Evaluate(assertion) = &check.op else { return None; };
        let call = Call::lower(assertion, project.resolutions.get(assertion.id as usize)?)?;
        let (CallTarget::Builtin("Assert"), [predicate]) = (call.target, call.arguments()) else { return None; };
        if !matches!(&predicate.kind, ExprKind::Bool(false)) { return None; }
        // An otherwise effect-free leaf has precisely this one authored
        // failure edge. An internal/load error does not qualify on text
        // alone: require the actual original file, source range and edge.
        let [diagnostic] = diagnostics else { return None; };
        let source = &project.modules.get(module)?.source;
        (diagnostic.code.is_none()
            && diagnostic.span == Some(assertion.span)
            && diagnostic.file.as_ref().is_some_and(|file|
                std::sync::Arc::ptr_eq(file, source))
            && diagnostic.message == format!("runtime error: {}", super::AssertionFailure::FalseCondition.message()))
            .then_some(Self { assertion: assertion.id, result })
    }
}

pub fn leaf(project: &CheckedProject, worker: &FnDef, kind: TypedTaskKind) -> bool {
    if kind == TypedTaskKind::Record { return stock_record_leaf(project, worker).is_some(); }
    if !signature(worker, kind) { return false; }
    let Ok(Some(body)) = executable_body(project, worker) else { return false };
    let parameter = &worker.params[0].0;
    if kind == TypedTaskKind::TextCapture {
        return stock_text_dispatch_leaf(project, &body, parameter).is_some();
    }
    if kind.has_wide_result() {
        // Only exact integer transport: one checked parameter or literal.
        // Wider arithmetic/effects and detached frames are out of scope.
        let ret = match body.instructions.as_ref() {
            [ret] => ret,
            [check, ret] => {
                let Statement::Evaluate(assertion) = &check.op else { return false; };
                let Some(call) = project.resolutions.get(assertion.id as usize)
                    .and_then(|res| Call::lower(assertion, res)) else { return false; };
                let (CallTarget::Builtin("Assert"), [condition]) = (call.target, call.arguments())
                    else { return false; };
                if project.types.get(condition.id as usize) != Some(&Type::Bool)
                    || !matches!((&condition.kind, project.resolutions.get(condition.id as usize)),
                        (ExprKind::Bool(false), Some(Res::None)))
                { return false; }
                ret
            }
            _ => return false,
        };
        let Statement::Return(Some(value)) = &ret.op else { return false; };
        return project.types.get(value.id as usize) == Some(&kind.value_type())
            && matches!(project.resolutions.get(value.id as usize), Some(Res::None))
            && (matches!(&value.kind, ExprKind::Int(_))
                || matches!(&value.kind, ExprKind::Ident(name) if name == parameter));
    }
    if kind == TypedTaskKind::Int64Capture {
        return checked_int64_capture_leaf(project, &body, parameter);
    }
    let returns_checked_i32 = |expr: &Expr| {
        let mut nodes = LEAF_EXPR_NODES;
        checked_int32_leaf(project, expr, parameter, LEAF_EXPR_DEPTH, &mut nodes).is_some()
    };
    match body.instructions.as_ref() {
        [ret] => matches!(&ret.op, Statement::Return(Some(expr)) if returns_checked_i32(expr)),
        [fail, ret] => {
            let Statement::Evaluate(expr) = &fail.op else { return false };
            let Some(call) = project.resolutions.get(expr.id as usize)
                .and_then(|res| Call::lower(expr, res)) else { return false };
            matches!((call.target, call.arguments()), (CallTarget::Builtin("Assert"), [arg])
                if checked_int32_assertion(project, arg, parameter))
                && matches!(&ret.op, Statement::Return(Some(expr)) if returns_checked_i32(expr))
        }
        _ => false,
    }
}
