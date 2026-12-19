//! Direct typed task binding admission for the scoped one-shot program.
use super::*;
use crate::ir::{CheckedTypedAwait, CheckedTypedLaunch, TypedTaskKind};

pub(super) type Pair = (CheckedTypedLaunch, CheckedTypedAwait);

#[derive(Default)]
pub(super) struct Sites {
    pub(super) launch: Option<CheckedTypedLaunch>,
    pub(super) wait: Option<CheckedTypedAwait>,
    pub(super) prior: Vec<(CheckedTypedLaunch, CheckedTypedAwait)>,
    pub(super) join: Option<(ExprId, CheckedTypedAwait)>,
    checking_arm: Option<ExprId>,
    owner_block_depth: Option<usize>,
    owner_loop_depth: usize,
    pub(super) alternatives: Vec<(CheckedTypedLaunch, CheckedTypedAwait)>,
    ticket_depth: usize,
    // Only the oldest outstanding ticket may be awaited. Pending rows are
    // checker metadata, not Wang values or runtime observers.
    queued: std::collections::VecDeque<(String, CheckedTypedLaunch)>,
    pub(super) grouped: bool,
    pub(super) join_all: Option<crate::ir::CheckedTaskJoinAll>,
    pub(super) helper: bool,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    linked_i32_sites: Option<[ExprId; 2]>,
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) linked_i32_parent: Option<Pair>,
    helper_nominations: std::collections::BTreeSet<String>,
    pub(super) closed_helpers: std::collections::BTreeMap<String, Vec<Pair>>,
    pub(super) record_worker: Option<String>,
    pub(super) owner: Option<String>,
    ticket: Option<String>,
    pub(super) in_entry: bool,
    span: Span,
}

impl Sites {
    fn has_unmatched(&self) -> bool {
        self.launch.is_some() != self.wait.is_some() || !self.queued.is_empty()
    }
}

fn task_annotation(tr: &TypeRef) -> Option<&[TypeRef]> {
    match &tr.kind {
        TypeRefKind::Named { module: None, name, args } if name == "Task" && !args.is_empty() =>
            Some(args.as_slice()),
        _ => None,
    }
}


impl Checker {
    // Raw one-file main syntax may nominate a worker for registration only.
    // Its exact checked launch/return and layout are required after check.
    pub(super) fn nominate_stock_record_worker(
        &mut self, module: usize, decl: &FnDecl, params: &[(String, Type)], ret: &Type,
    ) -> bool {
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { let _ = (module, decl, params, ret); false }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            if self.profile != ExecutorProfile::FreshSourceTypedDeadline || self.modules.len() != 1
                || module != self.entry || self.typed_tasks.record_worker.is_some()
                || decl.name == "main" || !decl.is_async || decl.is_pub || decl.body.is_none()
                || decl.dll.is_some() || !decl.type_params.is_empty() || !decl.annotations.is_empty()
                || !matches!(params, [(_, Type::Int(crate::types::IntTy::I32))])
                || !decl.params.iter().all(|p| p.mode == ParamMode::Borrow)
            { return false; }
            let Type::Struct(record_key) = ret else { return false; };
            let Some(def) = self.structs.get(record_key) else { return false; };
            if def.module != module || !def.is_value { return false; }
            let items = &self.modules[module].ast.items;
            if items.iter().any(|item| matches!(item, Item::Import(_) | Item::Global(_))) { return false; }
            let Some(main) = items.iter().find_map(|item| match item {
                Item::Fn(entry) if entry.name == "main" => entry.body.as_ref(),
                _ => None,
            }) else { return false; };
            let mut tickets = main.stmts.iter().filter_map(|stmt| match stmt {
                Stmt::Let { ty: Some(ty), init, mutable: false, .. } => Some((task_annotation(ty)?, init)),
                _ => None,
            });
            let Some(([arg], init)) = tickets.next() else { return false; };
            if tickets.next().is_some()
                || !matches!(&arg.kind, TypeRefKind::Named { module: None, name, args }
                    if name == &def.name && args.is_empty())
                || !matches!(crate::ir::typed_task_launch_operands(init), Some((target, _))
                    if matches!(&target.kind, ExprKind::Ident(name) if name == &decl.name))
            { return false; }
            self.typed_tasks.record_worker = Some(format!("m{module}::{}", decl.name));
            true
        }
    }

    pub(super) fn reject_stock_record_call(&mut self, worker: &FnDef, span: Span) -> bool {
        if self.typed_tasks.record_worker.as_deref() != Some(worker.key.as_str()) { return false; }
        self.error_code(self.current_module, span, "E_TYPED_TASK_CONTEXT",
            "this private worker may run only at its exact checked stock typed launch");
        true
    }

    pub(super) fn prove_stock_record_worker(&self, project: &CheckedProject) -> Vec<Diagnostic> {
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { let _ = project; Vec::new() }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            let Some(worker) = project.typed_record_worker() else { return Vec::new(); };
            if project.main_key().and_then(|key| project.functions.get(&key))
                .is_some_and(|main| matches!(crate::ir::CheckedRootTasks::ordinary(project, main),
                    Some(crate::ir::CheckedRootTasks::Single(site)) if site.launch().result == TypedTaskKind::Record
                        && site.worker().key == worker))
            { return Vec::new(); }
            vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                "E_TYPED_TASK_LAYOUT", "nominal typed task requires one checked stock launch and flat readonly int32 layout")]
        }
    }

    // Raw shape nominates private declarations for checker context only. The exact
    // resolved Call/FnDef and both lowered bodies are proved after checking.
    pub(super) fn nominate_stock_typed_helper(&mut self) {
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            if self.profile != ExecutorProfile::FreshSourceTypedDeadline || !self.globals.is_empty() {
                return;
            }
            let key = format!("m{}::main", self.entry);
            let Some(body) = self.functions.get(&key).and_then(|main| main.body.as_ref()) else { return; };
            // This nominates only a declaration. Lowered source must still
            // prove every call site and the original result-binding chain.
            let Some((last, prefix)) = body.stmts.split_last() else { return; };
            let Stmt::Return { value: Some(result), .. } = last else { return; };
            let mut calls = Vec::new();
            if prefix.is_empty() {
                calls.push(result);
            } else {
                // Nomination follows plausible lexical branches without
                // assigning custody. The lowered/source lockstep proof checks
                // their exact actions and admissible dependencies below.
                fn collect<'a>(rows: &'a [Stmt], calls: &mut Vec<&'a Expr>, depth: usize) -> Option<()> {
                    if depth > 32 { return None; }
                    for row in rows {
                        match row {
                            Stmt::Let { init, mutable: false, .. } => calls.push(init),
                            Stmt::If { then_block, else_block, .. } => {
                                collect(&then_block.stmts, calls, depth + 1)?;
                                if let Some(other) = else_block { collect(&other.stmts, calls, depth + 1)?; }
                            }
                            Stmt::Block(block) => collect(&block.stmts, calls, depth + 1)?,
                            _ => return None,
                        }
                        if calls.len() > 2 * MAX_STOCK_TYPED_PAIRS + MAX_STOCK_HELPER_CALLS { return None; }
                    }
                    Some(())
                }
                if collect(prefix, &mut calls, 0).is_none() { return; }
            }
            let mut nominated = std::collections::BTreeSet::new();
            for call in calls {
                if crate::ir::typed_task_launch_operands(call).is_some()
                    || crate::ir::typed_wait_operand(call).is_some()
                { continue; }
                let ExprKind::Call { callee, args } = &call.kind else { return; };
                let ExprKind::Ident(name) = &callee.kind else { return; };
                let [arg] = args.as_slice() else { return; };
                if name == "main" || !matches!(&arg.kind, ExprKind::Int(_) | ExprKind::Ident(_)) { return; }
                let key = format!("m{}::{name}", self.entry);
                let Some(helper) = self.functions.get(&key) else { return; };
                let int = Type::Int(crate::types::IntTy::I32);
                if helper.is_pub || helper.is_async || helper.is_extern || helper.dll.is_some()
                    || !helper.type_params.is_empty() || !helper.annotations.is_empty() || helper.ret != int
                    || !helper.take_params.is_empty() || !helper.mutable_params.is_empty()
                    || !matches!(helper.params.as_slice(), [(_, ty)] if ty == &int)
                { return; }
                nominated.insert(key);
            }
            self.typed_tasks.helper_nominations = nominated;
        }
    }

    pub(super) fn enter_linked_i32_body(&mut self, f: &FnDef) -> Option<Sites> {
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { let _ = f; None }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            fn pair(body: &Block) -> Option<[&Expr; 2]> {
                let [Stmt::Let { name: ticket, mutable: false, ty: Some(task), init: launch, .. },
                    Stmt::Let { name: word, mutable: false, ty: Some(ty), init: wait, .. },
                    Stmt::Return { value: Some(_), .. }] = body.stmts.as_slice() else { return None; };
                let int32 = |ty: &TypeRef| matches!(&ty.kind,
                    TypeRefKind::Named { module: None, name, args } if name == "int32" && args.is_empty());
                if ticket == word || !int32(ty) || !matches!(task_annotation(task), Some([arg]) if int32(arg))
                    || !crate::ir::typed_wait_operand(wait).is_some_and(|(operand, mode)|
                        mode == crate::ir::TypedObservation::Await
                            && matches!(&operand.kind, ExprKind::Ident(name) if name == ticket))
                { return None; }
                Some([launch, wait])
            }
            if !matches!(self.profile, ExecutorProfile::FreshSourceTypedDeadline | ExecutorProfile::ColdTypedDeadline)
                || self.modules.len() != 1 || !self.globals.is_empty()
                || f.module != self.entry || f.is_pub || f.dll.is_some()
                || !crate::ir::typed_task_signature(f, TypedTaskKind::Int32)
                // The stock cold packer checks the actual package entry
                // before rechecking the virtual one-source archive image.
                || (self.modules[self.entry].is_dep && self.profile != ExecutorProfile::ColdTypedDeadline)
            { return None; }
            let [Item::Fn(_), Item::Fn(_), Item::Fn(_)] = self.modules[self.entry].ast.items.as_slice()
                else { return None; };
            let main = self.functions.get(&format!("m{}::main", self.entry))?;
            let [launch, _] = pair(main.body.as_ref()?)?;
            let (target, root_arg) = crate::ir::typed_task_launch_operands(launch)?;
            if !matches!(&target.kind, ExprKind::Ident(name) if name == &f.name)
                || !matches!(&root_arg.kind, ExprKind::Int(n) if i32::try_from(*n).is_ok())
            { return None; }
            let [launch, wait] = pair(f.body.as_ref()?)?;
            let (child, arg) = crate::ir::typed_task_launch_operands(launch)?;
            let [(parameter, _)] = f.params.as_slice() else { return None; };
            if !matches!(&child.kind, ExprKind::Ident(name) if name != &f.name && name != "main")
                || !matches!(&arg.kind, ExprKind::Ident(name) if name == parameter)
            { return None; }
            let sites = [launch.id, wait.id];
            Some(std::mem::replace(&mut self.typed_tasks, Sites {
                linked_i32_sites: Some(sites), ..Sites::default()
            }))
        }
    }

    pub(super) fn finish_linked_i32_body(&mut self, f: &FnDef, outer: Sites) {
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { let _ = (f, outer); }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            let local = std::mem::replace(&mut self.typed_tasks, outer);
            let clean = !local.has_unmatched() && !local.grouped && local.join.is_none()
                && local.join_all.is_none() && local.prior.is_empty() && local.alternatives.is_empty()
                && self.typed_tasks.linked_i32_parent.is_none();
            if clean {
                if let Some((launch, wait)) = local.launch.zip(local.wait) {
                    if local.linked_i32_sites == Some([launch.site, wait.site])
                        && launch.result == TypedTaskKind::Int32 && wait.result == TypedTaskKind::Int32
                        && launch.owner_entry == f.key && wait.owner_entry == f.key {
                        self.typed_tasks.linked_i32_parent = Some((launch, wait));
                        return;
                    }
                }
            }
            self.error_code(f.module, f.span, "E_TYPED_TASK_CONTEXT",
                "linked worker requires one original int32 launch and await");
        }
    }

    pub(super) fn enter_typed_helper_body(&mut self, f: &FnDef) -> Option<Sites> {
        self.typed_tasks.helper_nominations.contains(&f.key).then(||
            std::mem::replace(&mut self.typed_tasks, Sites { helper: true, ..Sites::default() }))
    }

    pub(super) fn finish_typed_helper_body(&mut self, f: &FnDef, outer: Sites) {
        let mut local = std::mem::replace(&mut self.typed_tasks, outer);
        if local.has_unmatched() || local.grouped || local.join.is_some() {
            self.error_code(f.module, f.span, "E_TYPED_TASK_CONTEXT",
                "a private typed helper must close every observation before it returns");
            return;
        }
        local.prior.extend(local.launch.zip(local.wait));
        local.prior.append(&mut local.alternatives);
        if local.prior.is_empty() { return; }
        if local.prior.iter().any(|(launch, wait)|
            launch.owner_entry != f.key || wait.owner_entry != f.key)
            || self.typed_tasks.closed_helpers.insert(f.key.clone(), local.prior).is_some()
        {
            self.error_code(f.module, f.span, "E_TYPED_TASK_CONTEXT",
                "typed helper observations cannot cross function owners");
        }
    }

    // Nominate both mutually exclusive first arm bindings before checking
    // either. Each arm starts with the same outstanding parent ticket.
    pub(super) fn check_typed_join_branch(&mut self, condition: &Expr, yes: &Block, no: Option<&Block>) -> bool {
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { let _ = (condition, yes, no); false }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            if self.profile != ExecutorProfile::FreshSourceTypedDeadline || !self.typed_tasks.in_entry
                || self.scopes.len() != 2 || self.typed_tasks.helper || !self.typed_tasks.prior.is_empty()
                || self.typed_tasks.grouped || self.typed_tasks.wait.is_some() || self.typed_tasks.join.is_some()
                || !self.typed_tasks.launch.as_ref().is_some_and(|launch| launch.result == TypedTaskKind::Int32)
            { return false; }
            let (Some(no), Some(ticket)) = (no, self.typed_tasks.ticket.as_deref()) else { return false; };
            let arm_site = |block: &Block| {
                let Stmt::Let { init, mutable: false, .. } = block.stmts.first()? else { return None; };
                let ExprKind::Await(use_ticket) = &init.kind else { return None; };
                matches!(&use_ticket.kind, ExprKind::Ident(name) if name == ticket).then_some(init.id)
            };
            let (Some(first), Some(second)) = (arm_site(yes), arm_site(no)) else { return false; };
            if first == second { return false; }

            self.typed_tasks.checking_arm = Some(first);
            self.check_block(yes, true);
            let first = self.typed_tasks.wait.take();
            self.typed_tasks.checking_arm = Some(second);
            self.check_block(no, true);
            let second = self.typed_tasks.wait.take();
            self.typed_tasks.checking_arm = None;
            match (first, second) {
                (Some(first), Some(second)) => {
                    self.typed_tasks.wait = Some(first);
                    self.typed_tasks.join = Some((condition.id, second));
                }
                _ => self.error_code(self.current_module, condition.span, "E_TYPED_TASK_CONTEXT",
                    "both branch arms must consume the same outstanding typed task first"),
            }
            true
        }
    }

    fn can_open_typed_owner_region(&self, parent_depth: usize, parent_loop: usize) -> bool {
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        let stock = self.profile == ExecutorProfile::FreshSourceTypedDeadline;
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        let stock = false;
        stock && self.typed_tasks.in_entry && parent_loop == self.typed_tasks.owner_loop_depth
            && (parent_depth == 2 || self.typed_tasks.owner_block_depth == Some(parent_depth))
            && self.typed_tasks.record_worker.is_none() && !self.typed_tasks.grouped && self.typed_tasks.join.is_none()
            && (self.typed_tasks.launch.is_none() || self.typed_tasks.wait.is_some())
    }

    // Checker visits an owned child once. Its rows belong to that syntax
    // region, not to the enclosing mandatory stream or a runtime iteration.
    fn check_typed_owner_region(&mut self, body: &Block) {
        let local = Sites { in_entry: true, owner: self.typed_tasks.owner.clone(), helper: self.typed_tasks.helper,
            owner_block_depth: Some(self.scopes.len() + 1), owner_loop_depth: self.loop_depth,
            ..Sites::default() };
        let outer = std::mem::replace(&mut self.typed_tasks, local);
        self.check_block(body, true);
        let mut inside = std::mem::replace(&mut self.typed_tasks, outer);
        if inside.has_unmatched() {
            self.error_code(self.current_module, body.span, "E_TYPED_TASK_CONTEXT",
                "a typed owner region must observe its own task before normal exit");
        }
        inside.prior.extend(inside.launch.zip(inside.wait));
        if !inside.prior.is_empty() || !inside.alternatives.is_empty() {
            self.typed_tasks.span = body.span;
        }
        self.typed_tasks.alternatives.extend(inside.prior);
        self.typed_tasks.alternatives.extend(inside.alternatives);
    }

    pub(super) fn check_typed_owner_arms(&mut self, yes: &Block, no: Option<&Block>) -> bool {
        if !self.can_open_typed_owner_region(self.scopes.len(), self.loop_depth) { return false; }
        for arm in std::iter::once(yes).chain(no) {
            self.check_typed_owner_region(arm);
        }
        true
    }

    // The for-index lexical scope and its loop nesting are already active.
    // Only this exact checked signed range can establish iteration ownership.
    pub(super) fn check_typed_owner_range(&mut self, body: &Block, ty: &Type) -> bool {
        if !matches!(ty, Type::Int(_))
            || !self.can_open_typed_owner_region(self.scopes.len() - 1, self.loop_depth - 1)
        { return false; }
        self.check_typed_owner_region(body);
        true
    }

    pub(super) fn check_typed_owner_block(&mut self, block: &Block) {
        let depth = self.scopes.len();
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        let stock_profile = self.profile == ExecutorProfile::FreshSourceTypedDeadline;
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        let stock_profile = false;
        let stock = stock_profile && self.typed_tasks.in_entry
            && self.loop_depth == self.typed_tasks.owner_loop_depth
            && !self.typed_tasks.grouped && self.typed_tasks.join.is_none();
        let nominated = stock && (depth == 2 || self.typed_tasks.owner_block_depth == Some(depth))
            && (self.typed_tasks.launch.is_none() || self.typed_tasks.wait.is_some());
        let prior = self.typed_tasks.owner_block_depth;
        if nominated { self.typed_tasks.owner_block_depth = Some(depth + 1); }
        self.check_block(block, true);
        self.typed_tasks.owner_block_depth = prior;
        if nominated && self.typed_tasks.ticket_depth == depth + 1 && self.typed_tasks.wait.is_none() {
            self.error_code(self.current_module, block.span, "E_TYPED_TASK_CONTEXT",
                "a lexical owner block must observe its task before leaving the block");
        }
    }

    pub(super) fn check_typed_task_binding(
        &mut self, name: &str, mutable: bool, annotation: Option<&TypeRef>, init: &Expr, span: Span,
    ) -> bool {
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if self.typed_tasks.linked_i32_sites.is_some_and(|sites| !sites.contains(&init.id)) {
            self.error_code(self.current_module, span, "E_TYPED_TASK_CONTEXT", "unexpected linked worker binding");
            return true;
        }
        if let Some(args) = annotation.and_then(task_annotation) {
            self.check_typed_launch(name, mutable, args, init, span);
            return true;
        }
        if self.check_typed_join_all_binding(name, mutable, annotation, init, span) { return true; }
        let Some((operand, mode)) = crate::ir::typed_wait_operand(init) else { return false; };
        let stock_observation = mode.requires_stock();
        let ExprKind::Ident(task) = &operand.kind else { return false };
        if !self.lookup_local(task).is_some_and(|local| matches!(&local.ty, Type::TaskResult(_))) {
            return false;
        }
        let module = self.current_module;
        let at_lexical_site = match self.typed_tasks.checking_arm {
            Some(site) => self.scopes.len() == 3 && init.id == site,
            None => self.scopes.len() == self.typed_tasks.ticket_depth
                && (self.scopes.len() == 2
                    || (stock_observation && self.typed_tasks.owner_block_depth == Some(self.scopes.len())
                        && self.loop_depth == self.typed_tasks.owner_loop_depth)),
        };
        if !self.typed_tasks.in_entry || !at_lexical_site || mutable || self.typed_tasks.wait.is_some() {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT",
                "typed task await requires one immutable result binding in direct main");
            return true;
        }
        if self.typed_tasks.ticket.as_deref() != Some(task.as_str()) {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT", "typed await must consume this lexical launch, not an earlier ticket");
            return true;
        }
        let Some(site) = self.typed_tasks.launch.as_ref() else {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT", "missing checked typed task binding");
            return true;
        };
        let (kind, owner_entry, launch) = (site.result, site.owner_entry.clone(), site.site);
        let record_key = site.record_key.clone();
        if stock_observation {
            // With two overlapping slots, only the owner of the first
            // ticket may request cancellation. The root proof rebinds the complete
            // two-slot window, including the final observation and return.
            let group_cancel = mode == crate::ir::TypedObservation::CancelAndJoin
                && self.typed_tasks.prior.is_empty() && self.typed_tasks.queued.len() == 1;
            #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
            let admitted = self.profile == ExecutorProfile::FreshSourceTypedDeadline
                || (group_cancel && self.typed_tasks.grouped && self.nominates_cold_cancel_first())
                || (mode == crate::ir::TypedObservation::JoinResult
                    && (kind == TypedTaskKind::Int32
                        || (kind == TypedTaskKind::Int64 && self.nominates_cold_wide_join_result()))
                    && !self.typed_tasks.grouped && !self.typed_tasks.helper
                    && self.typed_tasks.prior.is_empty() && self.typed_tasks.queued.is_empty()
                    && self.cold_stock_main_body().is_some());
            #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
            let admitted = false;
            if !admitted || (self.typed_tasks.grouped && !group_cancel)
                || self.typed_tasks.checking_arm.is_some() || self.is_local("Task")
                || self.lookup_global(module, "Task").is_some() || self.modules[module].aliases.contains_key("Task")
            {
                self.error_code(module, span, "E_TYPED_TASK_CONTEXT",
                    "structured observation requires one immutable direct stock Windows signed scalar task");
                return true;
            }
        }
        let payload = site.value_type();
        let Some(want) = mode.value_type(payload.clone(), kind) else {
            self.error_code(module, span, "E_TYPED_TASK_TYPE",
                "JoinResult requires exact int32 or int64; CancelAndJoin requires int32");
            return true;
        };
        if annotation.is_some_and(|ty| self.resolve_type(ty, module) != want) {
            self.error_code(module, span, "E_TYPED_TASK_TYPE", format!("typed task result must be {want}"));
            return true;
        }
        self.set_type(operand.id, Type::TaskResult(Box::new(payload)));
        self.set_type(init.id, want.clone());
        self.typed_tasks.wait = Some(CheckedTypedAwait {
            site: init.id, owner_entry, launch, task_use: operand.id, result: kind, record_key, mode,
        });
        if let Some((ticket, next)) = self.typed_tasks.queued.pop_front() {
            self.typed_tasks.prior.push((
                self.typed_tasks.launch.replace(next).expect("original oldest ticket"),
                self.typed_tasks.wait.take().expect("checked first observation"),
            ));
            self.typed_tasks.ticket = Some(ticket);
        }
        self.declare(name, want, false, span);
        true
    }

    // This sentry is a checker context, never a runtime grant. The same
    // lowered bound root and exact original sites must still be proved.
    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    fn cold_stock_main_body(&self) -> Option<&crate::ast::Block> {
        if self.profile != ExecutorProfile::ColdTypedDeadline || self.modules.len() != 1
            || !self.globals.is_empty() || self.modules[self.entry].ast.items.iter()
                .any(|item| matches!(item, Item::Import(_) | Item::Global(_)))
        {
            return None;
        }
        self.functions.get(&format!("m{}::main", self.entry))?.body.as_ref()
    }

    // This admits the lexical kind to checking only. The actual cold
    // pack/reopen proof must rebind the exact sites, leaf and wide match.
    fn nominates_cold_wide_join_result(&self) -> bool {
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            let Some(body) = self.cold_stock_main_body() else { return false; };
            matches!(body.stmts.as_slice(), [
                Stmt::Let { name: ticket, init: launch, mutable: false, .. },
                Stmt::Let { init: observe, mutable: false, .. },
                Stmt::Return { value: Some(_), .. },
            ] if crate::ir::typed_task_launch_operands(launch).is_some()
                && crate::ir::typed_wait_operand(observe).is_some_and(|(operand, mode)|
                    mode == crate::ir::TypedObservation::JoinResult
                    && matches!(&operand.kind, ExprKind::Ident(name) if name == ticket)))
        }
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { false }
    }

    fn nominates_cold_join_all(&self) -> bool {
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            let Some(body) = self.cold_stock_main_body() else { return false; };
            matches!(body.stmts.as_slice(), [
                Stmt::Let { init: a, mutable: false, .. },
                Stmt::Let { init: b, mutable: false, .. },
                Stmt::Let { init: join, mutable: false, .. }, ..
            ] if crate::ir::typed_task_launch_operands(a).is_some()
                && crate::ir::typed_task_launch_operands(b).is_some()
                && crate::ir::typed_join_all_operands(join).is_some())
        }
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { false }
    }

    // Only the original first ticket may be cancelled, followed by an
    // ordinary await of the second. This early nomination does not validate
    // leaf, result, source identity or ownership on its own.
    fn nominates_cold_cancel_first(&self) -> bool {
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            use crate::ir::TypedObservation::{Await, CancelAndJoin};
            let Some(body) = self.cold_stock_main_body() else { return false; };
            let [
                Stmt::Let { name: first, init: a, mutable: false, .. },
                Stmt::Let { name: second, init: b, mutable: false, .. },
                Stmt::Let { init: cancel, mutable: false, .. },
                Stmt::Let { init: wait, mutable: false, .. },
                Stmt::Return { value: Some(_), .. },
            ] = body.stmts.as_slice() else { return false; };
            first != second && crate::ir::typed_task_launch_operands(a).is_some()
                && crate::ir::typed_task_launch_operands(b).is_some()
                && crate::ir::typed_wait_operand(cancel).is_some_and(|(ticket, mode)|
                    mode == CancelAndJoin && matches!(&ticket.kind, ExprKind::Ident(name) if name == first))
                && crate::ir::typed_wait_operand(wait).is_some_and(|(ticket, mode)|
                    mode == Await && matches!(&ticket.kind, ExprKind::Ident(name) if name == second))
        }
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        { false }
    }

    fn check_typed_join_all_binding(
        &mut self, name: &str, mutable: bool, annotation: Option<&TypeRef>, init: &Expr, span: Span,
    ) -> bool {
        let Some([left, right]) = crate::ir::typed_join_all_operands(init) else { return false; };
        let is_ticket = |expr: &Expr| matches!(&expr.kind, ExprKind::Ident(local)
            if self.lookup_local(local).is_some_and(|local| matches!(&local.ty, Type::TaskResult(_))));
        if !is_ticket(left) && !is_ticket(right) { return false; }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        let stock = self.profile == ExecutorProfile::FreshSourceTypedDeadline;
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        let stock = false;
        let module = self.current_module;
        let int_kind = TypedTaskKind::Int32;
        let cold = self.nominates_cold_join_all();
        let sites = &self.typed_tasks;
        let ordered = matches!((&left.kind, &right.kind),
            (ExprKind::Ident(a), ExprKind::Ident(b)) if a != b
                && sites.ticket.as_ref() == Some(a)
                && sites.queued.front().is_some_and(|(name, row)| name == b && row.result == int_kind));
        if (!stock && !cold) || !sites.in_entry || sites.helper || mutable || self.scopes.len() != 2
            || !sites.grouped || sites.queued.len() != 1 || !sites.prior.is_empty()
            || sites.wait.is_some() || sites.join.is_some() || sites.join_all.is_some()
            || !sites.alternatives.is_empty() || !ordered
            || !sites.launch.as_ref().is_some_and(|row| row.result == int_kind)
            || self.is_local("Task") || self.lookup_global(module, "Task").is_some()
            || self.modules[module].aliases.contains_key("Task")
        {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT",
                "Task.JoinAll requires the exact two original int32 tickets in launch order in stock main");
            return true;
        }
        let want = crate::ir::CheckedTaskJoinAll::result_type();
        if annotation.is_some_and(|ty| self.resolve_type(ty, module) != want) {
            self.error_code(module, span, "E_TYPED_TASK_TYPE", "Task.JoinAll result must be ReadOnlyList<int32>");
            return true;
        }
        let a = self.typed_tasks.launch.take().expect("checked first ticket");
        let (_, b) = self.typed_tasks.queued.pop_front().expect("checked second ticket");
        self.typed_tasks.ticket = None;
        self.typed_tasks.join_all = Some(crate::ir::CheckedTaskJoinAll {
            site: init.id, uses: [left.id, right.id], launches: [a, b],
        });
        self.set_type(left.id, int_kind.task_type());
        self.set_type(right.id, int_kind.task_type());
        self.set_type(init.id, want.clone());
        self.declare(name, want, false, span);
        true
    }

    fn check_typed_launch(&mut self, name: &str, mutable: bool, args: &[TypeRef], init: &Expr, span: Span) {
        let module = self.current_module;
        if !self.profile.admits_typed_tasks() {
            self.error_code(module, span, "E_TYPED_TASK_EXECUTOR", "typed tasks require the checked one-shot source VM");
            return;
        }
        let serial = self.typed_tasks.launch.is_some();
        let depth = self.scopes.len();
        let in_owner_block = self.typed_tasks.owner_block_depth == Some(depth)
            && self.loop_depth == self.typed_tasks.owner_loop_depth;
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        let allow_serial = self.profile == ExecutorProfile::FreshSourceTypedDeadline;
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        let allow_serial = false;
        let cold_second = serial && self.typed_tasks.queued.is_empty()
            && self.typed_tasks.prior.is_empty()
            && (self.nominates_cold_join_all() || self.nominates_cold_cancel_first());
        let group = !self.typed_tasks.helper
            && !in_owner_block && serial && (allow_serial || cold_second) && self.typed_tasks.wait.is_none()
            && (self.typed_tasks.prior.is_empty() || self.typed_tasks.grouped) && self.modules.len() == 1
            && self.typed_tasks.launch.as_ref().is_some_and(|l| l.result == TypedTaskKind::Int32);
        if group && self.typed_tasks.prior.len() + self.typed_tasks.queued.len() + 1 >= MAX_STOCK_TYPED_GROUP {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT",
                format!("stock main admits at most {MAX_STOCK_TYPED_GROUP} grouped typed slots"));
            return;
        }
        if serial && allow_serial && self.typed_tasks.prior.len() + 1 >= MAX_STOCK_TYPED_PAIRS {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT",
                format!("stock main admits at most {MAX_STOCK_TYPED_PAIRS} serial typed pairs"));
            return;
        }
        if !self.typed_tasks.in_entry || (depth != 2 && !in_owner_block) || mutable
            || self.typed_tasks.join_all.is_some()
            || (serial && (!(allow_serial || (group && cold_second))
                || (!group && (self.typed_tasks.grouped || self.typed_tasks.wait.is_none())) || self.typed_tasks.join.is_some()
                || self.typed_tasks.ticket.as_deref() == Some(name)
                || self.typed_tasks.queued.iter().any(|(ticket, _)| ticket == name)))
        {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT",
                "typed launch requires an immutable direct main binding and no outstanding earlier ticket");
            return;
        }
        let written = match args {
            [arg] => match &arg.kind {
                TypeRefKind::Named { module: None, name, args } if args.is_empty() => name.as_str(),
                _ => "",
            },
            _ => "",
        };
        let fresh = self.profile == ExecutorProfile::FreshSourceTyped;
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        let fresh = fresh || self.profile == ExecutorProfile::FreshSourceTypedDeadline;
        let record = if allow_serial && !serial && !self.typed_tasks.helper {
            let key = format!("m{module}::{written}");
            self.structs.get(&key).filter(|def| def.is_value && def.module == module).map(|_| key)
        } else { None };
        let wide_result = written == "int64" && (fresh || self.nominates_cold_wide_join_result());
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if written == "int64" && self.profile == ExecutorProfile::ColdTypedDeadline && !wide_result {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT",
                "cold int64 task requires the original direct launch and JoinResult binding");
            return;
        }
        if written != "int32" && !wide_result && record.is_none() {
            self.error_code(module, span, "E_TYPED_TASK_TYPE", "only exact admitted source Task<int32> or Task<int64> is available");
            return;
        }
        let Some((target, capture)) = crate::ir::typed_task_launch_operands(init) else {
            self.error_code(module, init.span, "E_TYPED_TASK_LAUNCH", "expected direct Task.Launch(worker, capture)");
            return;
        };
        let ExprKind::Ident(worker) = &target.kind else {
            self.error_code(module, target.span, "E_TYPED_TASK_LAUNCH", "expected a named async worker");
            return;
        };
        let key = format!("m{module}::{worker}");
        let text_worker = written == "int32" && self.functions.get(&key)
            .is_some_and(|f| crate::ir::typed_task_signature(f, TypedTaskKind::TextCapture));

        let prior_text = self.typed_tasks.launch.as_ref()
            .is_some_and(|site| matches!(site.result, TypedTaskKind::TextCapture | TypedTaskKind::Record));
        if text_worker || prior_text {
            if !allow_serial || serial || self.typed_tasks.helper {
                self.error_code(module, span, "E_TYPED_TASK_EXECUTOR",
                    "an owned text capture or nominal result requires the single stock Windows source main pair");
                return;
            }
        }
        let kind = if record.is_some() { TypedTaskKind::Record }
        else if text_worker {
            TypedTaskKind::TextCapture
        } else if written == "int64" {
            TypedTaskKind::Int64
        } else if fresh && self.functions.get(&key)
            .is_some_and(|f| crate::ir::typed_task_signature(f, TypedTaskKind::Int64Capture))
        {
            TypedTaskKind::Int64Capture
        } else {
            TypedTaskKind::Int32
        };

        if group && kind != TypedTaskKind::Int32 {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT", "overlapping tickets require int32 leaves");
            return;
        }
        if in_owner_block && crate::ir::TypedResultShape::for_kind(kind).is_none() {
            self.error_code(module, span, "E_TYPED_TASK_CONTEXT", "a structured owner requires a signed scalar leaf");
            return;
        }
        let site = CheckedTypedLaunch {
            site: init.id, owner_entry: self.typed_tasks.owner.clone().expect("checked typed lexical owner"),
            worker: key.clone(), capture: capture.id, result: kind, record_key: record,
        };
        if (kind == TypedTaskKind::Record && self.typed_tasks.record_worker.as_deref() != Some(key.as_str()))
            || self.is_local("Task") || self.lookup_global(module, "Task").is_some()
            || self.modules[module].aliases.contains_key("Task")
            || self.is_local(worker) || self.lookup_global(module, worker).is_some()
            || !self.functions.get(&key).is_some_and(|f| site.matches_worker(f))
        {
            self.error_code(module, target.span, "E_TYPED_TASK_LAUNCH",
                "expected an unshadowed direct async worker with the exact admitted parameter and result");
            return;
        }
        if kind == TypedTaskKind::TextCapture && !matches!(&capture.kind,
            ExprKind::Ident(name) if self.lookup_local(name).is_some_and(|local| local.ty == Type::Str))
            && !matches!(&capture.kind, ExprKind::Str(parts)
                if parts.iter().all(|part| matches!(part, crate::ast::StrSeg::Text(_))))
        {
            self.error_code(module, capture.span, "E_TYPED_TASK_TYPE",
                "typed text capture requires a checked local string or plain literal");
            return;
        }
        if !self.check_builtin_module("Task", init.span) { return; }
        let want = kind.capture_type();
        // Exact source context: no Any, reference or numeric coercion.
        if self.check_expr(capture, Some(&want)) != want {
            if kind == TypedTaskKind::TextCapture {
                self.error_code(module, capture.span, "E_TYPED_TASK_TYPE",
                    "typed text capture requires an exact string");
            }
            return;
        }
        let result = site.value_type();
        self.set_type(target.id, Type::Fn(vec![want], Box::new(result.clone())));
        self.set_res(target.id, Res::FnRef { module, name: worker.clone() });
        let task = Type::TaskResult(Box::new(result));
        self.set_type(init.id, task.clone());
        self.declare(name, task, false, span);

        self.typed_tasks.span = target.span;
        if group {
            self.typed_tasks.grouped = true;
            self.typed_tasks.queued.push_back((name.to_owned(), site));
            return;
        }
        if serial {
            let finished = self.typed_tasks.launch.take().zip(self.typed_tasks.wait.take())
                .expect("serial admission requires a complete previous pair");
            self.typed_tasks.prior.push(finished);
        }
        self.typed_tasks.ticket_depth = depth;
        self.typed_tasks.ticket = Some(name.to_owned());
        self.typed_tasks.launch = Some(site);
    }


    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(super) fn checked_deadline_producer(&self, project: &CheckedProject) -> Option<ExprId> {
        if project.has_stock_typed_observation() || self.typed_tasks.grouped || !self.profile.admits_checked_deadline() || !self.typed_tasks.prior.is_empty()
            || project.has_typed_helpers() || self.typed_tasks.join.is_some() {
            return None;
        }
        Some(self.typed_tasks.launch.as_ref()?.deadline_proof(project)?.producer)
    }

    pub(super) fn prove_typed_task_sites(&self, project: &CheckedProject) -> Vec<Diagnostic> {
        // finish() zips the current launch and wait. An unfinished last launch
        // would otherwise disappear from the proof while earlier pairs (or
        // closed alternative regions) still authorize a structured root.
        if self.typed_tasks.has_unmatched() {
            return vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                "E_TYPED_TASK_CONTEXT", "a typed task requires one direct main await binding")];
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if project.has_typed_helpers() {
            if crate::ir::CheckedTypedHelperCall::checked(project).is_none() {
                return vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                    "E_TYPED_TASK_CONTEXT", "typed helpers require exact direct main calls and a closed ownership plan for each function")];
            }
            // Both the legacy exact handoff and shared recoverable plan have
            // already proved every one-shot row and its leaf.
            return Vec::new();
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if self.typed_tasks.grouped {
            let main = project.main_key().and_then(|key| project.functions.get(&key));
            let proved = if self.profile == ExecutorProfile::ColdTypedDeadline {
                main.is_some_and(|main|
                    (self.nominates_cold_join_all()
                        && crate::ir::CheckedRootTasks::cold_join_all_for_check(project, main).is_some())
                    || (self.nominates_cold_cancel_first()
                        && crate::ir::CheckedRootTasks::cold_cancel_first_for_check(project, main).is_some())
                )
            } else {
                matches!(main.and_then(|main| crate::ir::CheckedRootTasks::ordinary(project, main)),
                    Some(crate::ir::CheckedRootTasks::JoinAll(_) | crate::ir::CheckedRootTasks::Group(_)))
            };
            if self.typed_tasks.queued.is_empty()
                && (self.typed_tasks.wait.is_some() || self.typed_tasks.join_all.is_some()) && proved
            { return Vec::new(); }
            return vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                "E_TYPED_TASK_CONTEXT", "expected ordered int32 group observations and a bounded return; group cancellation requires exactly two launches, cancel-and-join of the first, and await of the second")];
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if project.linked_i32_parent.is_some() {
            let proof = if self.profile == ExecutorProfile::ColdTypedDeadline && self.modules[self.entry].is_dep {
                crate::ir::CheckedLinkedI32Root::checked_cold_pack_source(project)
            } else {
                crate::ir::CheckedLinkedI32Root::checked(project)
            };
            if proof.is_some() { return Vec::new(); }
            return vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                "E_TYPED_TASK_CONTEXT", "linked int32 source requires the original main, worker and finite child")];
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if project.has_stock_typed_observation() {
            if self.profile == ExecutorProfile::ColdTypedDeadline {
                if project.main_key().and_then(|key| project.functions.get(&key))
                    .is_some_and(|main| crate::ir::CheckedRootTasks::cold_join_result_for_check(project, main).is_some())
                { return Vec::new(); }
                return vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                    "E_TYPED_TASK_CONTEXT", "cold JoinResult requires one original signed scalar task and a bounded direct Result match")];
            }
            if project.main_key().and_then(|key| project.functions.get(&key))
                .is_some_and(|main| matches!(crate::ir::CheckedRootTasks::ordinary(project, main),
                    Some(crate::ir::CheckedRootTasks::Single(_) | crate::ir::CheckedRootTasks::Serial(_)
                        | crate::ir::CheckedRootTasks::Conditional(_))))
            { return Vec::new(); }
            return vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                "E_TYPED_TASK_CONTEXT", "structured observation requires serial custody and closes all observers before a merge or exit")];
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if self.checked_deadline_producer(project).is_some() {
            return Vec::new();
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        if self.typed_tasks.join.is_some() && !project.main_key().and_then(|key| project.functions.get(&key))
            .is_some_and(|main| matches!(crate::ir::CheckedRootTasks::ordinary(project, main),
                Some(crate::ir::CheckedRootTasks::Join(_))))
        {
            return vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                "E_TYPED_TASK_CONTEXT", "both checked branch arms must consume the same original typed task")];
        }
        let Some(launch) = &self.typed_tasks.launch else { return Vec::new(); };
        for (prior, _) in &self.typed_tasks.prior {
            if !project.functions.get(&prior.worker)
                .is_some_and(|worker| crate::ir::typed_task_leaf(project, worker, prior.result))
            {
                return vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span,
                    "E_TYPED_TASK_LEAF", "each serial typed worker must be a checked ordinary leaf")];
            }
        }
        let (code, reason) = if launch.result == TypedTaskKind::Record {
            // The flat-value carrier is proved only after layout::check.
            return Vec::new();
        } else if !project.functions.get(&launch.worker)
            .is_some_and(|worker| crate::ir::typed_task_leaf(project, worker, launch.result))
        {
            #[cfg(test)]
            tests::observe_deadline_proof(project, launch);
            let message = if launch.result.has_wide_result() {
                "typed int64 result requires one exact int64 parameter or literal return, optionally after Assert(false)"
            } else if launch.result == TypedTaskKind::TextCapture {
                "typed string worker requires exact parameter/literal equality with two returning int32 literal arms"
            } else if launch.result == TypedTaskKind::Int64Capture {
                "typed int64 capture requires one Assert of the exact parameter/literal equality and one int32 literal return"
            } else {
                "typed worker must return a bounded pure int32 expression over its parameter; an optional Assert can be false or compare that parameter with one exact int32 literal"
            };
            ("E_TYPED_TASK_LEAF", message)
        } else {
            return Vec::new();
        };
        vec![Diagnostic::error_code(Some(self.file(self.entry)), self.typed_tasks.span, code, reason)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORKER: &str = "async fn echo(n: int32) -> int32 { return n; }\n";
    const MAIN: &str = r#"fn main() {
        let pending: Task<int32> = Task.Launch(echo, -2147483648);
        let result: int32 = await pending;
        Io.Println(result);
    }"#;

    fn checked(text: String, profile: ExecutorProfile) -> Result<CheckedProject, Vec<Diagnostic>> {
        let source = SourceFile::new(PathBuf::from("main.wang"), text);
        let (ast, errors) = crate::parser::parse_file(source.clone());
        assert!(errors.is_empty(), "{errors:?}");
        check_with_executor_profile(vec![ModuleUnit {
            id: 0, path: "main.wang".into(), source, ast, aliases: HashMap::new(),
            source_file_aliases: HashSet::new(), package_root: PathBuf::from("."), is_dep: false,
        }], 0, None, None, profile)
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_owned_text_requires_exact_source_profile_and_worker_branch() {
        let source = r#"
            async fn classify(scene: string) -> int32 {
                if (scene == "森林") { return 7; } else { return 9; }
            }
            fn main() -> int32 {
                let label: string = "森林";
                let task: Task<int32> = Task.Launch(classify, label);
                let got: int32 = await task;
                return got;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(source.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let body = crate::ir::executable_body(&project, main).unwrap().unwrap();
        let crate::ir::Statement::Bind { init: launch, .. } = &body.instructions[1].op else { panic!("launch"); };
        let crate::ir::Statement::Bind { init: wait, .. } = &body.instructions[2].op else { panic!("await"); };
        let stock_proof = crate::ir::CheckedTypedHandoff::checked_stock_root(&project, main, launch, wait).unwrap();
        assert_eq!(stock_proof.launch().result, TypedTaskKind::TextCapture);
        assert!(matches!(crate::ir::CheckedRootTasks::ordinary(&project, main),
            Some(crate::ir::CheckedRootTasks::Single(site)) if site.launch().result == TypedTaskKind::TextCapture));
        assert!(crate::ir::CheckedTypedHandoff::checked(&project, main, launch, wait).is_none());
        for profile in [ExecutorProfile::Ordinary, ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::ColdTypedDeadline, ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::FreestandingWin64StockDeadline,
            ExecutorProfile::HostedHotPod]
        {
            assert!(checked(source.into(), profile).is_err());
        }
        for (candidate, code) in [
            (source.replace("scene ==", "scene !="), "E_TYPED_TASK_LEAF"),
            (source.replace("label: string", "label: any"), "E_TYPED_TASK_TYPE"),
            (source.replace("return got;", "let second: Task<int32> = Task.Launch(classify, label); let last: int32 = await second; return last;"),
                "E_TYPED_TASK_EXECUTOR"),
        ] {
            let errors = checked(candidate, stock).unwrap_err();
            assert!(errors.iter().any(|error| error.code.as_deref() == Some(code)), "{errors:?}");
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_branch_join_consumes_same_affine_ticket_on_each_checked_arm() {
        let source = r#"
            async fn score(n: int32) -> int32 { return n + 1; }
            fn main() -> int32 {
                let task: Task<int32> = Task.Launch(score, 7);
                var final_score: int32 = 0;
                if (false) {
                    let result: int32 = await task;
                    final_score = result + 10;
                } else {
                    let result: int32 = await task;
                    final_score = result + 20;
                }
                return final_score + 1;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(source.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let crate::ir::CheckedRootTasks::Join([yes, no]) =
            crate::ir::CheckedRootTasks::ordinary(&project, main).unwrap() else { panic!("exact branch join"); };
        assert!(std::ptr::eq(yes.launch(), no.launch()));
        assert_ne!(yes.wait().site, no.wait().site);
        assert_ne!(yes.wait().task_use, no.wait().task_use);
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());
        for candidate in [
            // Do not use a known-false condition to waive the proof of either arm.
            source.replacen("let result: int32 = await task;", "let result: int32 = 0;", 1),
            source.replace("} else {\n                    let result: int32 = await task;\n                    final_score = result + 20;\n                }", "}"),
            source.replace("return final_score + 1;", "let stale: int32 = await task; return stale;"),
            source.replacen("let result: int32 = await task;", "final_score = 3; let result: int32 = await task;", 1),
            source.replacen("let result: int32 = await task;", "let result: int32 = await task; let stale: int32 = await task;", 1),
        ] {
            let errors = checked(candidate, stock).unwrap_err();
            assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_TYPED_TASK_CONTEXT")
                || error.code.as_deref() == Some("E_TYPED_TASK_EXECUTOR")), "{errors:?}");
        }
        for profile in [ExecutorProfile::Ordinary, ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::ColdTypedDeadline, ExecutorProfile::FreestandingWin64Typed,
            ExecutorProfile::FreestandingWin64StockDeadline, ExecutorProfile::HostedHotPod]
        {
            assert!(checked(source.into(), profile).is_err());
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_record_result_keeps_exact_nominal_declaration_and_local_projection() {
        let source = r#"
            struct Score { left: int32; right: int32; }
            struct Mirror { left: int32; right: int32; }
            async fn measure(n: int32) -> Score { return new Score { right: n + 2, left: n }; }
            fn main() -> int32 {
                let request: Task<Score> = Task.Launch(measure, 7);
                let score: Score = await request;
                return score.left + score.right;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(source.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Single(site)) = crate::ir::CheckedRootTasks::ordinary(&project, main)
            else { panic!("exact nominal result"); };
        assert_eq!(site.launch().value_type(), Type::Struct("m0::Score".into()));
        assert_eq!(crate::ir::stock_record_fields(&project, "m0::Score"), Some(2));
        // Two legal declarations of the same physical shape are not aliases.
        assert_eq!(project.value_layout("m0::Score").unwrap().fingerprint(),
            project.value_layout("m0::Mirror").unwrap().fingerprint());
        for candidate in [
            source.replace("let score: Score", "let score: Mirror"),
            source.replace("new Score", "new Mirror"),
            source.replace("return score.left + score.right;", "let erased: any = score; return 0;"),
            source.replace("return score.left + score.right;", "let bypass = measure(0); return bypass.left;"),
            source.replace("return score.left + score.right;", "let bypass = measure; return 0;"),
        ] {
            assert!(checked(candidate, stock).is_err());
        }
        for profile in [ExecutorProfile::Ordinary, ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::ColdTypedDeadline, ExecutorProfile::FreestandingWin64Typed,
            ExecutorProfile::FreestandingWin64StockDeadline, ExecutorProfile::HostedHotPod]
        {
            assert!(checked(source.into(), profile).is_err());
        }
    }

    #[test]
    fn wide_typed_capture_remains_exact_and_source_only() {
        let text = r#"
            async fn work(n: int64) -> int32 { Assert(n == 9007199254740993); return 41; }
            fn main() -> int32 {
                let task: Task<int32> = Task.Launch(work, 9007199254740993);
                let carry: int32 = 1;
                let value: int32 = await task;
                return carry + value;
            }
        "#;
        let source = checked(text.into(), ExecutorProfile::FreshSourceTyped).unwrap();
        let entry = &source.functions[&source.main_key().unwrap()];
        let proof = crate::ir::CheckedScalarContinuation::checked(&source, entry).unwrap();
        assert_eq!(proof.capture(), crate::ir::TypedTaskCapture::Int64(9007199254740993));
        assert_eq!(proof.handoff().capture_layout().bytes, 8);
        assert_eq!(proof.handoff().result_layout().bytes, 4);
        for profile in [ExecutorProfile::Ordinary, ExecutorProfile::ColdTypedRoot, ExecutorProfile::FreestandingWin64Typed] {
            assert!(checked(text.into(), profile).is_err());
        }
        let other = text.replace("n == 9007199254740993", "n >= 9007199254740993");
        let errors = checked(other, ExecutorProfile::FreshSourceTyped).unwrap_err();
        assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_TYPED_TASK_LEAF")));
    }

    #[test]
    fn exact_wide_result_does_not_open_cold_or_native_admission() {
        let source = r#"
            async fn work(n: int64) -> int64 { return n; }
            fn main() -> int32 {
                let task: Task<int64> = Task.Launch(work, 9007199254740993);
                let got: int64 = await task;
                Assert(got == 9007199254740993);
                return 1;
            }
        "#;
        assert!(checked(source.into(), ExecutorProfile::FreshSourceTyped).is_ok());
        for profile in [ExecutorProfile::Ordinary, ExecutorProfile::ColdTypedRoot, ExecutorProfile::FreestandingWin64Typed] {
            assert!(checked(source.into(), profile).is_err());
        }
        let invalid = source.replace("let got: int64", "let got: int32");
        let errors = checked(invalid, ExecutorProfile::FreshSourceTyped).unwrap_err();
        assert!(errors.iter().any(|error| error.code.as_deref() == Some("E_TYPED_TASK_TYPE")));
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_join_result_has_exact_sum_and_complete_branch_bindings() {
        let src = r#"
            async fn worker(n: int32) -> int32 { Assert(false); return n; }
            fn main() -> int32 {
                let t: Task<int32> = Task.Launch(worker, 7);
                let r: Result<int32, int32> = Task.JoinResult(t);
                return match (r) { Result.Ok(value) => value, Result.Error(code) => code };
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Single(site)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("expected scoped checked sum") };
        assert_eq!(site.wait().mode, crate::ir::TypedObservation::JoinResult);
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());
        for bad in [
            src.replace("Result<int32, int32>", "Result<int32, int64>"),
            src.replace("Result.Ok(value) => value,", ""),
            src.replace("let r:", "if (true) { Assert(true); } let r:"),
            src.replace("Task.JoinResult(t)", "await t"),
            src.replace("let r:", "let alias = t; let r:").replace("Task.JoinResult(t)", "Task.JoinResult(alias)"),
            src.replace("return match", "let extra: Task<int32> = Task.Launch(worker, 1); return match"),
        ] { assert!(checked(bad.clone(), stock).is_err(), "unexpectedly accepted: {bad}"); }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_join_results_compose_between_proved_idle_control_regions() {
        let src = r#"
            async fn reject(n: int32) -> int32 { Assert(false); return n; }
            async fn use_value(n: int32) -> int32 { return n * 2; }
            fn main() -> int32 {
                let first: Task<int32> = Task.Launch(reject, 12);
                let a: Result<int32, int32> = Task.JoinResult(first);
                var seed: int32 = match (a) { Result.Ok(value) => value, Result.Error(reason) => reason };
                if (seed == 1) { seed = seed + 5; } else { seed = 0; }
                let next: Task<int32> = Task.Launch(use_value, seed);
                let b: Result<int32, int32> = Task.JoinResult(next);
                return match (b) { Result.Ok(value) => value, Result.Error(reason) => reason };
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        assert!(matches!(crate::ir::CheckedRootTasks::ordinary(&project, main),
            Some(crate::ir::CheckedRootTasks::Serial(sites))
                if sites.len() == 2 && sites.iter().all(|site| site.wait().mode == crate::ir::TypedObservation::JoinResult)));
        for bad in [
            src.replace("seed = seed + 5;", "return 1;"),
            src.replace("let a:", "if (true) { Assert(true); } let a:"),
            src.replace("Task.JoinResult(next)", "Task.JoinResult(first)"),
            src.replace("let b: Result<int32, int32> = Task.JoinResult(next);",
                "if (true) { let b = Task.JoinResult(next); return 3; } let b = Task.JoinResult(next);"),
        ] { assert!(checked(bad, stock).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_lexical_owner_blocks_are_closed_and_compose() {
        let src = r#"
            async fn reject(n: int32) -> int32 { Assert(false); return n; }
            async fn next(n: int32) -> int32 { return n + 1; }
            fn main() -> int32 {
                var seed: int32 = 0;
                {
                    let ticket: Task<int32> = Task.Launch(reject, 6);
                    let seen = Task.JoinResult(ticket);
                    seed = match (seen) { Result.Ok(n) => n, Result.Error(code) => code };
                    {
                        let ticket2: Task<int32> = Task.Launch(next, seed);
                        let seen2 = Task.JoinResult(ticket2);
                        seed = match (seen2) { Result.Ok(n) => n, Result.Error(code) => code };
                    }
                }
                let ticket3: Task<int32> = Task.Launch(next, seed);
                let seen3 = await ticket3;
                return seen3;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        assert!(matches!(crate::ir::CheckedRootTasks::ordinary(&project, main),
            Some(crate::ir::CheckedRootTasks::Serial(sites)) if sites.len() == 3 && sites[2].wait().mode == crate::ir::TypedObservation::Await));
        for bad in [
            src.replace("let seen = Task.JoinResult(ticket);", "let seen = await ticket;"),
            src.replace("let seen = Task.JoinResult(ticket);", "{ let ignored = Task.JoinResult(ticket); } let seen = Task.JoinResult(ticket);"),
            src.replace("let ticket2:", "return seed; let ticket2:"),
            src.replace("let seen2 = Task.JoinResult(ticket2);", "if (true) { let x = Task.JoinResult(ticket2); } let seen2 = Task.JoinResult(ticket2);"),
            src.replace("return seen3;", "return ticket;"),
        ] { assert!(checked(bad, stock).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_branch_choices_rebind_distinct_closed_arms_then_common_receipt() {
        let src = r#"
            async fn rejected(n: int32) -> int32 { Assert(false); return n; }
            async fn next(n: int32) -> int32 { return n + 1; }
            fn main() -> int32 {
                var seed: int32 = 12;
                if (seed > 10) {
                    let t: Task<int32> = Task.Launch(rejected, seed);
                    let a = Task.JoinResult(t);
                    seed = match (a) { Result.Ok(x) => x, Result.Error(reason) => reason };
                } else {
                    let t: Task<int32> = Task.Launch(next, seed);
                    let a = Task.JoinResult(t);
                    seed = match (a) { Result.Ok(x) => x, Result.Error(reason) => reason };
                }
                let v: Task<int32> = Task.Launch(next, seed);
                let n = await v;
                return n;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Conditional(actions)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("no path proof") };
        use crate::ir::CheckedOwnerAction::{Choose, Pair};
        let [Choose { yes, no, .. }, Pair(common)] = actions.as_slice() else { panic!("wrong merge shape") };
        let ([Pair(left)], [Pair(right)]) = (yes.as_slice(), no.as_slice()) else { panic!("wrong arm pairs") };
        assert_ne!(left.launch().site, right.launch().site);
        assert_eq!(common.wait().mode, crate::ir::TypedObservation::Await);
        for bad in [
            src.replacen("let a = Task.JoinResult(t);", "let a = Result.Ok(0);", 1),
            src.replacen("let a = Task.JoinResult(t);", "let a = Task.JoinResult(t); return seed;", 1),
            src.replace("await v", "Task.JoinResult(t)"),
        ] { assert!(checked(bad, stock).is_err()); }
        let loop_source = r#"
            async fn work(n: int32) -> int32 { return n; }
            fn main() -> int32 {
                var seed: int32 = 1;
                while (seed > 0) {
                    let ticket: Task<int32> = Task.Launch(work, seed);
                    let observed = Task.JoinResult(ticket);
                    seed = 0;
                }
                return seed;
            }
        "#;
        // checked() asserts a successful parse first; this is the task
        // ownership boundary, not an orphan else or parser error.
        assert!(checked(loop_source.into(), stock).unwrap_err().iter()
            .any(|d| d.code.as_deref() == Some("E_TYPED_TASK_CONTEXT")));
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn checked_signed_range_has_a_closed_reusable_turn_and_common_pair() {
        let src = r#"
            async fn worker(n: int32) -> int32 { return n + 1; }
            fn main() -> int32 {
                let start: int32 = 0;
                let end: int32 = 3;
                var sum: int32 = 0;
                for index in start..end {
                    let t: Task<int32> = Task.Launch(worker, index);
                    let a = Task.JoinResult(t);
                    sum += match (a) { Result.Ok(n) => n, Result.Error(code) => code };
                }
                let next: Task<int32> = Task.Launch(worker, sum);
                let n = await next;
                return n;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Conditional(actions)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("expected reusable range proof") };
        use crate::ir::CheckedOwnerAction::{Pair, Repeat};
        let [Repeat { body, .. }, Pair(common)] = actions.as_slice() else { panic!("wrong merged shape") };
        assert!(matches!(body.as_slice(), [Pair(inside)] if inside.wait().mode == crate::ir::TypedObservation::JoinResult));
        assert_eq!(common.wait().mode, crate::ir::TypedObservation::Await);
        for bad in [
            src.replace("sum += match", "break; sum += match"),
            src.replace("sum += match", "continue; sum += match"),
            src.replace("sum += match", "return sum; sum += match"),
            src.replace("sum += match", "Io.Println(sum); sum += match"),
            src.replace("let a = Task.JoinResult(t);", "let a: Result<int32, int32> = Result.Ok(0);"),
        ] { assert!(checked(bad, stock).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn cancel_and_join_is_one_exact_stock_observation_of_an_int32_ticket() {
        let src = r#"
            async fn worker(n: int32) -> int32 { return n; }
            fn main() -> int32 {
                let ticket: Task<int32> = Task.Launch(worker, 7);
                let cancelled: bool = Task.CancelAndJoin(ticket);
                if (cancelled) { return 1; }
                return 2;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Single(site)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("missing exact cancel observation") };
        assert_eq!(site.wait().mode, crate::ir::TypedObservation::CancelAndJoin);
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());
        let unfinished = src.replace("if (cancelled) { return 1; }",
            "let extra: Task<int32> = Task.Launch(worker, 1);");
        let errors = checked(unfinished, stock).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_TYPED_TASK_CONTEXT")), "{errors:?}");
        for bad in [
            src.replace("cancelled: bool", "cancelled: int32"),
            src.replace("CancelAndJoin", "Cancel"),
            src.replace("if (cancelled)", "let twice = Task.CancelAndJoin(ticket); if (cancelled)"),
            src.replace("let cancelled:", "let alias = ticket; let cancelled:")
                .replace("CancelAndJoin(ticket)", "CancelAndJoin(alias)"),
        ] { assert!(checked(bad, stock).is_err()); }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn wide_join_result_retains_nominal_worker_output_and_accepts_only_exact_layout() {
        let src = r#"
            async fn worker(n: int64) -> int64 { return n; }
            fn main() -> int32 {
                let expected: int64 = 9007199254740993;
                let ticket: Task<int64> = Task.Launch(worker, expected);
                let result: Result<int64, int32> = Task.JoinResult(ticket);
                return match (result) { Result.Ok(n) if (n == expected) => 1,
                    Result.Ok(n) => 2, Result.Error(code) => code };
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Single(site)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("wide signed carrier") };
        assert!(std::ptr::eq(site.worker(), &project.functions[&format!("m{}::worker", main.module)]));
        assert_eq!(site.wait().result, TypedTaskKind::Int64);
        assert_eq!(site.wait().mode, crate::ir::TypedObservation::JoinResult);
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());
        for bad in [
            src.replace("Result<int64, int32>", "Result<int32, int32>"),
            src.replace("Result<int64, int32>", "Result<int64, uint32>"),
            src.replace("JoinResult", "CancelAndJoin"),
            src.replace("return match", "let extra: Task<int64> = Task.Launch(worker, expected); return match"),
            src.replace("return match", "let extra: Task<int64> = Task.Launch(worker, expected); let plain = await extra; return match"),
            src.replace("Task.Launch(worker, expected)", "Task.Launch(alias, expected)")
                .replace("let ticket:", "let alias = worker; let ticket:"),
        ] { assert!(checked(bad, stock).is_err()); }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_group_requires_both_original_tickets_in_launch_order() {
        let src = r#"
            async fn work(n: int32) -> int32 { return n; }
            fn main() -> int32 {
                let left: Task<int32> = Task.Launch(work, 10);
                let right: Task<int32> = Task.Launch(work, 3);
                let a: int32 = await left;
                let b: int32 = await right;
                return a - b;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Group(sites)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("expected a checked group") };
        let [a, b] = sites.as_slice() else { panic!("expected two checked slots") };
        assert_ne!(a.handoff.launch().site, b.handoff.launch().site);
        assert_eq!(a.handoff.wait().launch, a.handoff.launch().site);
        assert_eq!(b.handoff.wait().launch, b.handoff.launch().site);
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());
        for bad in [
            src.replace("await right", "await left"),
            src.replace("await left", "await right"),
            src.replace("let b: int32 = await right;", "let b: int32 = 3;"),
            src.replace("let a:", "let third: Task<int32> = Task.Launch(work, 6); let a:"),
            src.replace("let b:", "let third: Task<int32> = Task.Launch(work, 6); let b:"),
            src.replace("let a:", "if (true) { Assert(true); } let a:"),
            src.replace("work, 3", "work, 1 + 2"),
        ] { assert!(checked(bad, stock).is_err()); }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
        for count in 3..=MAX_STOCK_TYPED_GROUP + 1 {
            let mut example = String::from("async fn work(n: int32) -> int32 { return n; } fn main() -> int32 {");
            for i in 0..count {
                example.push_str(&format!("let t{i}: Task<int32> = Task.Launch(work, {i});"));
            }
            for i in 0..count {
                example.push_str(&format!("let a{i}: int32 = await t{i};"));
            }
            example.push_str("return a0 + a1 - a2; }");
            if count > MAX_STOCK_TYPED_GROUP {
                assert!(checked(example, stock).is_err());
            } else {
                let project = checked(example, stock).unwrap();
                let main = &project.functions[&project.main_key().unwrap()];
                assert!(matches!(crate::ir::CheckedRootTasks::ordinary(&project, main),
                    Some(crate::ir::CheckedRootTasks::Group(sites))
                        if sites.len() == count && sites.iter().all(|site| site.handoff.wait().launch == site.handoff.launch().site)));
            }
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_join_all_rebinds_one_terminal_to_two_exact_lexical_offers() {
        let source = r#"
            async fn worker(n: int32) -> int32 { return n; }
            fn main() -> int32 {
                let a: Task<int32> = Task.Launch(worker, 7);
                let b: Task<int32> = Task.Launch(worker, 9);
                let all: ReadOnlyList<int32> = Task.JoinAll(a, b);
                return all[1] - all[0];
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(source.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::JoinAll(group)) = crate::ir::CheckedRootTasks::ordinary(&project, main)
            else { panic!("missing original two-slot terminal"); };
        assert_eq!(project.typed_task_pairs().count(), 0, "not two fake waits");
        assert!(group.row.binds(&project, group.originals[2]));
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());
        let cold = checked(source.into(), ExecutorProfile::ColdTypedDeadline).unwrap();
        assert!(matches!(cold.main_key().and_then(|key| cold.functions.get(&key))
            .and_then(|main| crate::ir::CheckedRootTasks::ordinary(&cold, main)),
            Some(crate::ir::CheckedRootTasks::JoinAll(_))));

        for bad in [
            source.replace("JoinAll(a, b)", "JoinAll(b, a)"),
            source.replace("JoinAll(a, b)", "JoinAll(a, a)"),
            source.replace("let all:", "let alias = a; let all:").replace("JoinAll(a, b)", "JoinAll(alias, b)"),
            source.replace("let all:", "var all:"),
            source.replace("ReadOnlyList<int32>", "List<int32>"),
            source.replace("all[1] - all[0]", "all[2] - all[0]"),
            source.replace("all[1] - all[0]", "all[0] - all[0]"),
            source.replace("return all", "let later = await b; return all"),
            source.replace("return all", "all[1] = 7; return all"),
            source.replace("let all:", "let c: Task<int32> = Task.Launch(worker, 10); let all:"),
        ] {
            assert!(checked(bad.clone(), ExecutorProfile::ColdTypedDeadline).is_err(), "{bad}");
            assert!(checked(bad.clone(), stock).is_err(), "{bad}");
        }
        for profile in [ExecutorProfile::Ordinary, ExecutorProfile::FreshSourceTyped,
            ExecutorProfile::ColdTypedRoot, ExecutorProfile::FreestandingWin64Typed,
            ExecutorProfile::FreestandingWin64StockDeadline]
        { assert!(checked(source.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_group_cancellation_consumes_only_the_first_original_ticket() {
        let src = r#"
            async fn worker(n: int32) -> int32 { return n; }
            fn main() -> int32 {
                let t0: Task<int32> = Task.Launch(worker, 7);
                let t1: Task<int32> = Task.Launch(worker, 9);
                let stopped: bool = Task.CancelAndJoin(t0);
                let kept: int32 = await t1;
                return match (stopped) { true => kept + 100, false => kept };
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Group(slots)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("expected group") };
        let [first, second] = slots.as_slice() else { panic!("expected two slots") };
        assert_eq!((first.offer, first.observe, first.handoff.wait().mode),
            (0, 2, crate::ir::TypedObservation::CancelAndJoin));
        assert_eq!((second.offer, second.observe, second.handoff.wait().mode),
            (1, 3, crate::ir::TypedObservation::Await));
        assert!(slots.iter().all(|slot| slot.handoff.wait().launch == slot.handoff.launch().site));
        let body = crate::ir::executable_body(&project, main).unwrap().unwrap();
        let crate::ir::Statement::Bind { init: launch, .. } = &body.instructions[0].op else { panic!("launch"); };
        let crate::ir::Statement::Bind { init: wait, .. } = &body.instructions[2].op else { panic!("wait"); };
        assert!(crate::ir::CheckedTypedHandoff::checked(&project, main, launch, wait).is_none());
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());

        let cold = checked(src.into(), ExecutorProfile::ColdTypedDeadline).unwrap();
        let cold_main = &cold.functions[&cold.main_key().unwrap()];
        assert!(crate::ir::CheckedRootTasks::cold_cancel_first_for_check(&cold, cold_main).is_some());
        assert!(crate::ir::CheckedRootTasks::cold_cancel_first_for_run(&cold, cold_main).is_some());
        assert!(crate::ir::CheckedRootTasks::cold_join_all_for_check(&cold, cold_main).is_none());

        for bad in [
            src.replace("CancelAndJoin(t0)", "CancelAndJoin(t1)"),
            src.replace("let stopped: bool = Task.CancelAndJoin(t0);", "let first: int32 = await t0;")
                .replace("let kept: int32 = await t1;", "let stopped: bool = Task.CancelAndJoin(t1);")
                .replace("kept", "first"),
            src.replace("let stopped: bool = Task.CancelAndJoin(t0);", "let sum = Task.JoinResult(t0);")
                .replace("match (stopped) { true => kept + 100, false => kept }", "kept"),
            src.replace("let stopped: bool", "let alias = t0; let stopped: bool")
                .replace("CancelAndJoin(t0)", "CancelAndJoin(alias)"),
            src.replace("let kept: int32", "let third: Task<int32> = Task.Launch(worker, 1); let kept: int32")
                .replace("return match", "let more: int32 = await third; return match"),
            src.replace("let kept: int32", "let third: Task<int32> = Task.Launch(worker, stopped); let kept: int32")
                .replace("return match", "let more: int32 = await third; return match"),
            src.replace("let kept: int32 = await t1;", "let kept: int32 = 9;"),
            src.replace("match (stopped)", "match (true)"),
            src.replace("false => kept", "false => 8"),
            src.replace("kept + 100", "kept + abs_for_group(100)")
                .replace("fn main()", "fn abs_for_group(n: int32) -> int32 { return n; } fn main()"),
        ] {
            assert!(checked(bad.clone(), stock).is_err(), "{bad}");
            assert!(checked(bad.clone(), ExecutorProfile::ColdTypedDeadline).is_err(), "{bad}");
        }
        for profile in [ExecutorProfile::Ordinary, ExecutorProfile::FreshSourceTyped,
            ExecutorProfile::ColdTypedRoot, ExecutorProfile::FreestandingWin64Typed,
            ExecutorProfile::FreestandingWin64StockDeadline]
        {
            assert!(checked(src.into(), profile).is_err());
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_group_only_captures_locals_from_retired_earlier_slots() {
        let src = r#"
            async fn worker(n: int32) -> int32 { return n; }
            fn main() -> int32 {
                let t0: Task<int32> = Task.Launch(worker, 10);
                let t1: Task<int32> = Task.Launch(worker, 3);
                let a0: int32 = await t0;
                let t2: Task<int32> = Task.Launch(worker, a0);
                let a1: int32 = await t1;
                let a2: int32 = await t2;
                return a2 - a1;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Group(slots)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("expected custody schedule") };
        assert_eq!(slots.iter().map(|s| (s.offer, s.observe)).collect::<Vec<_>>(), [(0, 2), (1, 4), (3, 5)]);
        for bad in [
            src.replace("worker, a0", "worker, a1"),
            src.replace("worker, a0", "worker, a0 + 1"),
            src.replace("let t2:", "let alias: int32 = a0; let t2:").replace("worker, a0", "worker, alias"),
            src.replace("let t2:", "if (a0 > 0) { Assert(true); } let t2:"),
            src.replace("let a1: int32 = await t1;", "let a1: int32 = await t2;"),
        ] { assert!(checked(bad, stock).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn only_stock_checked_nonoverlapping_serial_tickets_reach_two_admissions() {
        let base = r#"
            async fn work(n: int32) -> int32 { return n; }
            fn main() -> int32 {
                let first: Task<int32> = Task.Launch(work, 12);
                let a: int32 = await first;
                let second: Task<int32> = Task.Launch(work, a);
                let b: int32 = await second;
                return b;
            }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(base.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        assert!(matches!(crate::ir::CheckedRootTasks::ordinary(&project, main),
            Some(crate::ir::CheckedRootTasks::Serial(sites))
                if sites.len() == 2 && sites.iter().all(|s| s.wait().launch == s.launch().site)
                    && sites[0].wait().site < sites[1].launch().site));
        let mut chain = String::new();
        for i in 0..=MAX_STOCK_TYPED_PAIRS {
            chain.push_str(&format!("let t{i}: Task<int32> = Task.Launch(work, {i}); let a{i}: int32 = await t{i};"));
            if i + 1 < MAX_STOCK_TYPED_PAIRS { continue; }
            let source = format!("async fn work(n: int32) -> int32 {{ return n; }} fn main() -> int32 {{ {chain} return a{i}; }}");
            assert!(source.len() < 1024);
            if i == MAX_STOCK_TYPED_PAIRS {
                assert!(checked(source, stock).unwrap_err().iter()
                    .any(|d| d.code.as_deref() == Some("E_TYPED_TASK_CONTEXT")));
            } else {
                let full = checked(source, stock).unwrap();
                let entry = &full.functions[&full.main_key().unwrap()];
                assert!(matches!(crate::ir::CheckedRootTasks::ordinary(&full, entry),
                    Some(crate::ir::CheckedRootTasks::Serial(sites)) if sites.len() == MAX_STOCK_TYPED_PAIRS));
            }
        }
        for lower in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        {
            assert!(checked(base.into(), lower).is_err());
        }
        assert!(checked(base.replace("await second", "await first"), stock).is_err());
        assert!(checked(base.replace("let a: int32 = await first;", "let a: int32 = 12;"), stock).is_err());
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn only_stock_can_nominate_one_ordinary_typed_helper() {
        let base = r#"
            async fn work(n: int32) -> int32 { return n; }
            fn helper(n: int32) -> int32 {
                let pending: Task<int32> = Task.Launch(work, n);
                let result: int32 = await pending;
                return result;
            }
            fn main() -> int32 { return helper(9); }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(base.into(), stock).unwrap();
        let proof = crate::ir::CheckedTypedHelperCall::checked(&project).unwrap();
        assert_eq!(proof.calls.len(), 1);
        assert_eq!(proof.calls[0].input, crate::ir::CheckedHelperInput::Literal(9));
        let [(helper, _)] = proof.plans.as_slice() else { panic!("one original helper"); };
        assert_eq!(helper.name, "helper");
        let main = &project.functions[&project.main_key().unwrap()];
        assert!(matches!(crate::ir::CheckedRootTasks::ordinary(&project, main),
            Some(crate::ir::CheckedRootTasks::Helper(call)) if std::ptr::eq(call.plans[0].0, *helper)));
        // A same-key FnDef clone shares the body cache but is not the
        // original table entry. Another real function is not main either.
        assert!(crate::ir::CheckedRootTasks::ordinary(&project, &main.clone()).is_none());
        assert!(crate::ir::CheckedRootTasks::ordinary(&project, helper).is_none());
        for lower in [ExecutorProfile::Ordinary, ExecutorProfile::FreshSourceTyped,
            ExecutorProfile::ColdTypedRoot, ExecutorProfile::FreestandingWin64Typed]
        {
            assert!(checked(base.into(), lower).is_err());
        }
        for source in [
            base.replace("return helper(9);", "return helper(9) + helper(8);"),
            base.replace("return helper(9);", "let call = helper; return call(9);"),
            base.replace("return result;", "return helper(result);"),
            base.replace("Task.Launch(work, n)", "Task.Launch(work, 3)"),
        ] {
            assert!(checked(source, stock).is_err());
        }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_recoverable_helper_reuses_closed_branch_and_serial_plans() {
        let src = r#"
            async fn worker(n: int32) -> int32 { Assert(false); return n; }
            async fn next(n: int32) -> int32 { return n + 10; }
            fn decode(r: Result<int32, int32>) -> int32 {
                return match (r) { Result.Ok(n) => n, Result.Error(e) => e };
            }
            fn helper(n: int32) -> int32 {
                var seed: int32 = n;
                if (n == 7) {
                    let ticket: Task<int32> = Task.Launch(worker, n);
                    let seen = Task.JoinResult(ticket);
                    seed = decode(seen);
                }
                let second: Task<int32> = Task.Launch(next, seed);
                let observed = Task.JoinResult(second);
                return decode(observed);
            }
            fn main() -> int32 { return helper(7); }
        "#;
        let stock = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), stock).unwrap();
        let main = &project.functions[&project.main_key().unwrap()];
        let Some(crate::ir::CheckedRootTasks::Helper(proof)) =
            crate::ir::CheckedRootTasks::ordinary(&project, main) else { panic!("exact helper owner"); };
        let [(helper, plan)] = proof.plans.as_slice() else { panic!("one original helper"); };
        assert!(std::ptr::eq(*helper, &project.functions[&format!("m{}::helper", main.module)]));
        assert!(matches!(plan, crate::ir::CheckedHelperPlan::Recoverable(actions)
            if matches!(actions.as_slice(), [crate::ir::CheckedOwnerAction::Choose { .. }, crate::ir::CheckedOwnerAction::Pair(_)])));
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());
        for bad in [
            src.replace("return helper(7);", "return helper(7) + helper(8);"),
            src.replace("return helper(7);", "let alias = helper; return alias(7);"),
            src.replace("let seen = Task.JoinResult(ticket);", "let seen = Result.Ok(0);"),
            src.replace("let seen = Task.JoinResult(ticket);", "if (true) { Assert(true); } let seen = Task.JoinResult(ticket);"),
            src.replace("if (n == 7)", "while (n == 7)"),
        ] {
            assert!(checked(bad.clone(), stock).is_err(), "unexpectedly accepted: {bad}");
        }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_helper_window_binds_original_prior_receipts_not_aliases() {
        let src = r#"
            async fn worker(n: int32) -> int32 { return n + 1; }
            fn helper(n: int32) -> int32 {
                let ticket: Task<int32> = Task.Launch(worker, n);
                let seen = Task.JoinResult(ticket);
                return match (seen) { Result.Ok(v) => v, Result.Error(e) => e };
            }
            fn main() -> int32 {
                let first = helper(7);
                let second = helper(first);
                return second;
            }
        "#;
        let profile = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), profile).unwrap();
        let proof = crate::ir::CheckedTypedHelperCall::checked(&project).unwrap();
        let [first, second] = proof.calls.as_slice() else { panic!("missing checked helper window"); };
        assert!(!std::ptr::eq(first.original, second.original));
        assert_eq!(first.input, crate::ir::CheckedHelperInput::Literal(7));
        assert_eq!(second.input, crate::ir::CheckedHelperInput::Retired(0));
        let independent = checked(src.replace("helper(first)", "helper(14)"), profile).unwrap();
        let proof = crate::ir::CheckedTypedHelperCall::checked(&independent).unwrap();
        assert_eq!(proof.calls[1].input, crate::ir::CheckedHelperInput::Literal(14));
        for invalid in [
            src.replace("let second = helper(first);", "let alias = first; let second = helper(alias);"),
            src.replace("let second = helper(first);", "var second = helper(first);"),
            src.replace("let second = helper(first);", "if (true) { return first; } let second = helper(first);"),
            src.replace("return second;", "return first;"),
            src.replace("helper(first)", "helper(first + 1)"),
            src.replace("let second = helper(first);", "let alias = helper; let second = alias(first);"),
            src.replace("let seen = Task.JoinResult(ticket);", "let only = await ticket; return only;")
                .replace("return match (seen) { Result.Ok(v) => v, Result.Error(e) => e };", ""),
        ] { assert!(checked(invalid.clone(), profile).is_err(), "unexpectedly accepted: {invalid}"); }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_helper_window_uses_independent_function_rows_and_exact_targets() {
        let src = r#"
            async fn increment(n: int32) -> int32 { return n + 1; }
            async fn twice(n: int32) -> int32 { return n * 2; }
            fn zeta(n: int32) -> int32 {
                let t: Task<int32> = Task.Launch(increment, n);
                let r = Task.JoinResult(t);
                return match (r) { Result.Ok(v) => v, Result.Error(e) => e };
            }
            fn alpha(n: int32) -> int32 {
                let t: Task<int32> = Task.Launch(twice, n);
                let r = Task.JoinResult(t);
                return match (r) { Result.Ok(v) => v, Result.Error(e) => e };
            }
            fn main() -> int32 {
                let first = zeta(6);
                let second = alpha(first);
                let third = zeta(second);
                return third;
            }
        "#;
        let profile = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), profile).unwrap();
        assert!(project.typed_task_sources.is_none(), "helper rows must never become main rows");
        let plan = crate::ir::CheckedTypedHelperCall::checked(&project).unwrap();
        let [a, z] = plan.plans.as_slice() else { panic!("two original helpers"); };
        assert_eq!((a.0.name.as_str(), z.0.name.as_str()), ("alpha", "zeta"));
        for (helper, topology) in &plan.plans {
            match topology {
                crate::ir::CheckedHelperPlan::Recoverable(actions) =>
                    assert!(matches!(actions.as_slice(), [crate::ir::CheckedOwnerAction::Pair(site)]
                        if site.launch().owner_entry == helper.key && site.wait().owner_entry == helper.key)),
                _ => panic!("not a recoverable helper"),
            }
        }
        assert_eq!(plan.calls.iter().map(|call| call.owner).collect::<Vec<_>>(), [1, 0, 1]);
        assert_eq!(plan.calls[1].input, crate::ir::CheckedHelperInput::Retired(0));
        assert_eq!(plan.calls[2].input, crate::ir::CheckedHelperInput::Retired(1));
        for invalid in [
            src.replace("let second = alpha(first);", "let first = alpha(first);"),
            src.replace("let second = alpha(first);", "let alias = alpha; let second = alias(first);"),
            src.replacen("let r = Task.JoinResult(t);", "let r = Result.Ok(0);", 1),
            src.replace("let second = alpha(first);", "let second = zeta(first);"),
        ] { assert!(checked(invalid.clone(), profile).is_err(), "unexpectedly accepted: {invalid}"); }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_private_helper_uses_the_shared_signed_range_owner_proof() {
        let src = r#"
            async fn worker(n: int32) -> int32 { return n + 1; }
            fn id(n: int32) -> int32 { return n; }
            fn helper(n: int32) -> int32 {
                let start: int32 = 0;
                var sum: int32 = 0;
                for i in start..n {
                    let t: Task<int32> = Task.Launch(worker, i);
                    let r = Task.JoinResult(t);
                    let value = match (r) { Result.Ok(v) => v, Result.Error(e) => e };
                    sum += value;
                }
                let final: Task<int32> = Task.Launch(worker, sum);
                let r = Task.JoinResult(final);
                return match (r) { Result.Ok(v) => v, Result.Error(e) => e };
            }
            fn main() -> int32 {
                let first = helper(2);
                let second = helper(first);
                return second;
            }
        "#;
        let profile = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), profile).unwrap();
        let proof = crate::ir::CheckedTypedHelperCall::checked(&project).unwrap();
        assert!(matches!(proof.plans.as_slice(), [(_, crate::ir::CheckedHelperPlan::Recoverable(actions))]
            if matches!(actions.as_slice(), [crate::ir::CheckedOwnerAction::Repeat { body, .. },
                crate::ir::CheckedOwnerAction::Pair(_)] if body.len() == 1)));
        for bad in [
            src.replace("sum += value;", "sum += id(value);"),
            src.replace("let r = Task.JoinResult(t);", "if (true) { Assert(true); } let r = Task.JoinResult(t);"),
            src.replace("for i in start..n", "while (n > start)")
                .replace("Task.Launch(worker, i)", "Task.Launch(worker, n)"),
            src.replace("for i in start..n", "for i in (start as uint32)..(n as uint32)")
                .replace("Task.Launch(worker, i)", "Task.Launch(worker, i as int32)"),
            src.replace("let final: Task<int32> = Task.Launch(worker, sum);", "")
                .replace("let r = Task.JoinResult(final);", "let r: Result<int32, int32> = Result.Ok(sum);"),
        ] { assert!(checked(bad.clone(), profile).is_err(), "unexpectedly accepted: {bad}"); }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_root_and_private_helper_share_one_closed_action_stream() {
        let src = r#"
            async fn inc(n: int32) -> int32 { return n + 1; }
            async fn reject(n: int32) -> int32 { Assert(false); return n; }
            fn decorate(n: int32) -> int32 {
                let task: Task<int32> = Task.Launch(reject, n);
                let observed = Task.JoinResult(task);
                return match (observed) { Result.Ok(v) => v, Result.Error(e) => n + e };
            }
            fn main() -> int32 {
                let first: Task<int32> = Task.Launch(inc, 7);
                let seed = await first;
                let middle = decorate(seed);
                let last: Task<int32> = Task.Launch(inc, middle);
                let value = await last;
                return value;
            }
        "#;
        let profile = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), profile).unwrap();
        let proof = crate::ir::CheckedTypedHelperCall::checked(&project).unwrap();
        use crate::ir::CheckedOwnerAction::{Call, Pair};
        let [Pair(first), Call(0), Pair(last)] = proof.entry.as_slice() else { panic!("exact mixed root order"); };
        assert_eq!(proof.calls[0].input, crate::ir::CheckedHelperInput::RootRetired(first.wait().site));
        assert!(matches!(&last.capture().kind, ExprKind::Ident(name) if name == "middle"));
        let main = &project.functions[&project.main_key().unwrap()];
        assert!(crate::ir::CheckedRootTasks::deadline(&project, main).is_none());
        for bad in [
            src.replace("let middle = decorate(seed);", "let alias = seed; let middle = decorate(alias);"),
            src.replace("let seed = await first;", "var seed = await first;"),
            src.replace("let seed = await first;", "").replace("decorate(seed)", "decorate(8)"),
            src.replace("let value = await last;", "").replace("return value;", "return middle;"),
            src.replace("decorate(seed)", "decorate(seed + 1)"),
            src.replace("let middle = decorate(seed);", "if (true) { Assert(true); } let middle = decorate(seed);"),
        ] { assert!(checked(bad.clone(), profile).is_err(), "unexpectedly accepted: {bad}"); }
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    #[test]
    fn stock_mixed_choice_keeps_receipts_lexical_and_selects_exact_calls() {
        let src = r#"
            async fn inc(n: int32) -> int32 { return n + 1; }
            fn step(n: int32) -> int32 {
                let t: Task<int32> = Task.Launch(inc, n);
                let r = Task.JoinResult(t);
                return match (r) { Result.Ok(v) => v, Result.Error(e) => e };
            }
            fn main() -> int32 {
                let t: Task<int32> = Task.Launch(inc, 7);
                let seed = await t;
                if (seed > 5) {
                    let local = step(seed);
                    let more = step(local);
                } else {
                    let local = step(3);
                }
                let finish = step(seed);
                return finish;
            }
        "#;
        let profile = ExecutorProfile::FreshSourceTypedDeadline;
        let project = checked(src.into(), profile).unwrap();
        let plan = crate::ir::CheckedTypedHelperCall::checked(&project).unwrap();
        use crate::ir::CheckedOwnerAction::{Call, Choose, Pair};
        let [Pair(first), Choose { yes, no, .. }, Call(3)] = plan.entry.as_slice()
            else { panic!("original selected mixed action plan"); };
        assert!(matches!(yes.as_slice(), [Call(0), Call(1)]));
        assert!(matches!(no.as_slice(), [Call(2)]));
        assert_eq!(plan.calls[0].input, crate::ir::CheckedHelperInput::RootRetired(first.wait().site));
        assert_eq!(plan.calls[1].input, crate::ir::CheckedHelperInput::Retired(0));
        assert_eq!(plan.calls[3].input, crate::ir::CheckedHelperInput::RootRetired(first.wait().site));
        for bad in [
            src.replace("let finish = step(seed);", "let finish = step(local);"),
            src.replace("let more = step(local);", "let alias = local; let more = step(alias);"),
            src.replace("if (seed > 5)", "if (step(seed) > 5)"),
            src.replace("let seed = await t;", "").replace("seed", "8"),
            src.replace("let more = step(local);", "return local;"),
        ] { assert!(checked(bad.clone(), profile).is_err(), "unexpectedly accepted: {bad}"); }
        // The caller loop is valid Wang (no while/else); checked() first
        // asserts a clean parse, so only a semantic owner refusal satisfies it.
        let looped = src.replace("let finish = step(seed);",
            "while (seed > 5) { let one = step(seed); break; } let finish = step(seed);");
        let errors = checked(looped, profile).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_TYPED_TASK_CONTEXT")), "{errors:?}");
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed, ExecutorProfile::Ordinary]
        { assert!(checked(src.into(), profile).is_err()); }
    }

    const DEADLINE_WORKER: &str = r#"async fn echo(n: int32) -> int32 {
        let deadline: Task = Task.AfterMs(n);
        let ready: bool = await deadline.Join();
        Assert(ready);
        return n;
    }"#;
    const LEAF_REFUSAL: &str =
        "typed worker must return a bounded pure int32 expression over its parameter; an optional Assert can be false or compare that parameter with one exact int32 literal";

    type StagedWitness = [ExprId; 12];

    thread_local! {
        static PROOF_PROBE: std::cell::Cell<Option<Option<StagedWitness>>> =
            const { std::cell::Cell::new(None) };
    }

    pub(super) fn observe_deadline_proof(project: &CheckedProject, launch: &CheckedTypedLaunch) {
        PROOF_PROBE.with(|probe| {
            if probe.get().is_none() {
                return;
            }
            probe.set(Some(launch.deadline_proof(project).map(|proof| {
                assert_eq!(proof.owner_entry, "m0::main");
                assert_eq!(proof.worker, "m0::echo");
                assert_eq!((proof.launch, proof.capture), (launch.site, launch.capture));
                [
                    proof.launch, proof.target, proof.capture, proof.root_await,
                    proof.producer, proof.duration, proof.worker_await, proof.join, proof.receiver,
                    proof.assertion, proof.condition, proof.returned,
                ]
            })));
        });
    }

    fn checked_before_refusal(
        source: String,
        profile: ExecutorProfile,
    ) -> (Result<CheckedProject, Vec<Diagnostic>>, Option<StagedWitness>) {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                PROOF_PROBE.with(|probe| probe.set(None));
            }
        }
        PROOF_PROBE.with(|probe| assert!(probe.replace(Some(None)).is_none()));
        let _reset = Reset;
        let result = checked(source, profile);
        let staged = PROOF_PROBE.with(|probe| probe.get().flatten());
        (result, staged)
    }

    fn assert_leaf_refusal(result: Result<CheckedProject, Vec<Diagnostic>>) {
        let errors = result.unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].code.as_deref(), Some("E_TYPED_TASK_LEAF"));
        assert_eq!(errors[0].message, LEAF_REFUSAL);
    }

    #[test]
    fn staged_typed_deadline_proves_exact_checked_sites_without_granting_execution() {
        let source = format!("{DEADLINE_WORKER}\n{MAIN}");
        let mut canonical = None;
        for profile in [
            ExecutorProfile::FreshSourceTyped,
            ExecutorProfile::ColdTypedRoot,
            ExecutorProfile::FreestandingWin64Typed,
        ] {
            let (result, staged) = checked_before_refusal(source.clone(), profile);
            assert_leaf_refusal(result);
            let sites = staged.expect("exact source earned an inert proof");
            assert_eq!(sites.into_iter().collect::<HashSet<_>>().len(), sites.len());
            if let Some(old) = canonical {
                assert_eq!(old, sites);
            }
            canonical = Some(sites);
        }
        let (result, staged) = checked_before_refusal(source, ExecutorProfile::Ordinary);
        assert!(result.unwrap_err().iter().any(|d| d.code.as_deref() == Some("E_TYPED_TASK_EXECUTOR")));
        assert!(staged.is_none());

        let (result, staged) = checked_before_refusal(format!("{WORKER}{MAIN}"), ExecutorProfile::FreshSourceTyped);
        assert!(result.is_ok(), "existing pure worker changed: {result:?}");
        assert!(staged.is_none());
    }

    #[test]
    fn staged_typed_deadline_rejects_alternate_operand_await_and_escaping_worker() {
        for replacement in [
            DEADLINE_WORKER.replace("AfterMs(n)", "AfterMs(0)"),
            DEADLINE_WORKER.replace("deadline.Join()", "Task.Join(deadline)"),
            DEADLINE_WORKER.replace("Assert(ready)", "Assert(true)"),
            DEADLINE_WORKER.replace("return n;", "return n + 1;"),
            DEADLINE_WORKER.replace("let ready: bool", "let copied: Task = deadline; let ready: bool")
                .replace("deadline.Join()", "copied.Join()"),
        ] {
            let (result, staged) = checked_before_refusal(
                format!("{replacement}\n{MAIN}"), ExecutorProfile::FreshSourceTyped,
            );
            assert_leaf_refusal(result);
            assert!(staged.is_none(), "{replacement}");
        }
        let (result, staged) = checked_before_refusal(
            format!("{DEADLINE_WORKER}\n{MAIN}\nfn other() {{ let alias = echo; }}"),
            ExecutorProfile::FreshSourceTyped,
        );
        let errors = result.unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_ASYNC_RESULT_ERASURE")), "{errors:?}");
        assert!(staged.is_none());
    }

    #[test]
    fn exact_context_binds_launch_and_await_but_default_refuses() {
        let text = format!("{WORKER}{MAIN}");
        let errors = checked(text.clone(), ExecutorProfile::Ordinary).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_TYPED_TASK_EXECUTOR")));
        let project = checked(text, ExecutorProfile::FreshSourceTyped).unwrap();
        let body = project.functions[&project.main_key().unwrap()].body.as_ref().unwrap();
        let [Stmt::Let { init: launch, .. }, Stmt::Let { init: wait, .. }, _] = body.stmts.as_slice()
            else { panic!("fixture sites changed") };
        let launch = project.typed_task_launch(launch).unwrap();
        let wait = project.typed_task_await(wait).unwrap();
        assert_eq!(launch.worker, "m0::echo");
        assert_eq!(launch.site, wait.launch);
        assert_eq!(launch.result, wait.result);
        assert_ne!(launch.capture, wait.task_use);
    }

    #[test]
    fn typed_handoff_binds_exact_generation_and_both_scalar_layouts() {
        use crate::ir::{executable_body, CheckedTypedHandoff, Statement, TypedTaskValueLayout};

        fn sites(project: &CheckedProject) -> (&crate::checker::FnDef, &crate::ast::Expr, &crate::ast::Expr) {
            let owner = &project.functions[&project.main_key().unwrap()];
            let body = executable_body(project, owner).unwrap().unwrap();
            let [launch, wait, ..] = body.executable_prefix() else { panic!("typed fixture sites") };
            let Statement::Bind { init: launch, .. } = &launch.op else { panic!("typed fixture launch") };
            let Statement::Bind { init: wait, .. } = &wait.op else { panic!("typed fixture await") };
            (owner, launch, wait)
        }

        let text = format!("{WORKER}{MAIN}");
        let vm = checked(text.clone(), ExecutorProfile::FreshSourceTyped).unwrap();
        let native = checked(text, ExecutorProfile::FreestandingWin64Typed).unwrap();
        let (owner, launch, wait) = sites(&vm);
        let (other_owner, other_launch, other_wait) = sites(&native);
        let handoff = CheckedTypedHandoff::checked(&vm, owner, launch, wait).unwrap();
        assert!(handoff.matches_generation(&vm) && !handoff.matches_generation(&native));
        assert_eq!(handoff.launch().capture, handoff.capture().id);
        assert_eq!(handoff.wait().launch, handoff.launch().site);
        assert_eq!(handoff.worker().key, "m0::echo");
        let scalar = TypedTaskValueLayout { bytes: 4, alignment: 4 };
        assert_eq!(handoff.capture_layout(), scalar);
        assert_eq!(handoff.result_layout(), scalar);
        assert_eq!((launch.id, wait.id), (other_launch.id, other_wait.id));
        assert!(CheckedTypedHandoff::checked(&vm, other_owner, launch, wait).is_none());
        assert!(CheckedTypedHandoff::checked(&vm, owner, other_launch, wait).is_none());
        assert!(CheckedTypedHandoff::checked(&vm, owner, launch, other_wait).is_none());
        assert!(CheckedTypedHandoff::checked(&native, other_owner, other_launch, other_wait).is_some());
    }

    #[test]
    fn freestanding_profile_checks_the_same_sites_without_widening_default() {
        let text = format!("{WORKER}{MAIN}");
        let native = checked(text.clone(), ExecutorProfile::FreestandingWin64Typed).unwrap();
        let source = checked(text.clone(), ExecutorProfile::FreshSourceTyped).unwrap();
        assert_eq!(native.typed_task_sources, source.typed_task_sources);
        let errors = checked(text, ExecutorProfile::Ordinary).unwrap_err();
        assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_TYPED_TASK_EXECUTOR")));
    }

    #[test]
    fn bounded_int32_leaf_is_shared_and_fails_closed() {
        let checks = [
            ("-1 - n".into(), true),
            ("(n * 0) + -(2 + 3)".into(), true),
            ("-2147483648".into(), true),
            ("n + 1".into(), true),
            ("-n".into(), true),
            ("n * 2".into(), true),
            ("((n + 1) * 3) - 4".into(), true),
            ("2147483647 + 1".into(), true),
            ("12 / 3".into(), false), // even folded division is outside the contract
            ("n / n".into(), false),
            ("n as int32".into(), false),
            ("((n as int64) + 1) as int32".into(), false),
            ("other(n)".into(), false),
            ("-(".repeat(8) + "1" + &")".repeat(8), false),
            (balanced_sum(4), true), // 31 AST nodes
            (balanced_sum(5), false), // 63 nodes, still within depth
        ];
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::FreestandingWin64Typed] {
            for (expr, accepted) in &checks {
                let worker = format!("fn other(x:int32)->int32 {{ return x; }} async fn echo(n:int32)->int32 {{ return {expr}; }}");
                let checked = checked(format!("{worker}{MAIN}"), profile);
                if *accepted {
                    assert!(checked.is_ok(), "{expr}: {checked:?}");
                } else {
                    let errors = checked.unwrap_err();
                    assert!(errors.iter().any(|d| d.code.as_deref() == Some("E_TYPED_TASK_LEAF")), "{expr}: {errors:?}");
                }
            }
        }

        fn balanced_sum(level: u8) -> String {
            if level == 0 { return "1".into(); }
            let child = balanced_sum(level - 1);
            format!("({child} + {child})")
        }
    }

    #[test]
    fn signed_literal_typed_worker_assertions_require_exact_checked_operands() {
        for profile in [ExecutorProfile::FreshSourceTyped, ExecutorProfile::FreestandingWin64Typed] {
            for (condition, accepted) in [
                ("false", true),
                ("n >= 0", true),
                ("-2147483648 <= n", true),
                ("n == -1", true),
                ("n != 1", true),
                ("n < 10", true),
                ("0 > n", true),
                ("n == n", false),
                ("0 == 1", false),
                ("n >= (1 + 2)", false),
                ("helper(n) >= 0", false),
                ("(n as int64) >= 0", false),
                ("(n >= 0) && (n < 9)", false),
                ("true", false),
            ] {
                let worker = format!(
                    "fn helper(x:int32) -> int32 {{ return x; }} \
                     async fn echo(n:int32) -> int32 {{ Assert({condition}); return n; }}"
                );
                match (checked(format!("{worker}{MAIN}"), profile), accepted) {
                    (Ok(_), true) => {}
                    (Err(errors), false) => assert!(errors.iter().any(
                        |d| d.code.as_deref() == Some("E_TYPED_TASK_LEAF")
                    ), "{condition}: {errors:?}"),
                    (other, _) => panic!("{condition}: unexpected checked result: {other:?}"),
                }
            }
        }
    }

    #[test]
    fn escape_duplicate_and_unqualified_workers_are_refused() {
        for (worker, main, code) in [
            (WORKER, MAIN.replace("Io.Println(result);", "Task.Join(pending);"), "E_TYPED_TASK_CONTEXT"),
            (WORKER, MAIN.replace("Io.Println(result);", "let again = await pending;"), "E_TYPED_TASK_CONTEXT"),
            (WORKER, MAIN.replace("Task<int32>", "Task<bool>"), "E_TYPED_TASK_TYPE"),
            ("async fn echo(n:int32)->int32 { Io.Println(n); return n; }\n", MAIN.to_owned(), "E_TYPED_TASK_LEAF"),
        ] {
            let errors = checked(format!("{worker}{main}"), ExecutorProfile::FreshSourceTyped).unwrap_err();
            assert!(errors.iter().any(|d| d.code.as_deref() == Some(code)), "{errors:?}");
        }
    }
}
