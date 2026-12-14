use std::collections::{BTreeSet, HashMap};
#[cfg(target_arch = "wasm32")]
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

mod register;
mod packed_local;
#[cfg(not(target_arch = "wasm32"))]
mod typed_scope;
#[cfg(not(target_arch = "wasm32"))]
mod typed_drain;
#[cfg(not(target_arch = "wasm32"))]
mod typed_failure;
#[cfg(not(target_arch = "wasm32"))]
mod typed_ancestor;
#[cfg(not(target_arch = "wasm32"))]
mod typed_select;
#[cfg(not(target_arch = "wasm32"))]
mod typed_scheduled;
#[cfg(not(target_arch = "wasm32"))]
mod typed_timer;
#[cfg(not(target_arch = "wasm32"))]
mod typed_local_deadline;
#[cfg(not(target_arch = "wasm32"))]
mod typed_deadline_scope;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use typed_drain::{DrainPermit, JobPermit};

use crate::analysis::AnalysisSink;
use crate::builtins::TaskCancellation;
use crate::ast::*;
use crate::checker::{CheckedProject, FnDef, Res};
use crate::host::Host;
use crate::ir::{
    executable_body, Body, Call, CallTarget, ConstructorPlan, FieldPlan, FloatRelation, IndexKind,
    IndexOutOfBounds, IndexPlan, Instruction, IntegerArithmeticError, Jump, MatchPlan, NumericTrap,
    PatternPlan, Place, SequenceEqualityPlan, SequenceKind, SequenceLiteralPlan, Statement, StoreValue, TextOperand,
    FixedFieldIndex, TextPlan, ValueFieldKind,
};
use crate::profiler::Profiler;
use crate::source::{Diagnostic, Span};
use crate::types::{FloatTy, Type};
use crate::value::{values_equal, Int32x4, Obj, Value};

#[cfg(not(target_arch = "wasm32"))]
use crate::net::NetRegistry;

#[derive(Clone, Debug)]
pub struct TraceFrame {
    pub function: String,
    pub module: usize,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct RuntimeError {
    pub message: String,
    pub module: usize,
    pub span: Span,
    pub trace: Vec<TraceFrame>,
    pub reload: bool,
    pub(crate) captured_task_panic: bool,
    diagnostic_code: Option<&'static str>,
}

impl RuntimeError {
    pub fn new(module: usize, span: Span, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            module,
            span,
            trace: Vec::new(),
            reload: false,
            captured_task_panic: false,
            diagnostic_code: None,
        }
    }

    fn hot_reload() -> Self {
        Self {
            message: "hot reload requested".to_string(),
            module: 0,
            span: Span::default(),
            trace: Vec::new(),
            reload: true,
            captured_task_panic: false,
            diagnostic_code: None,
        }
    }

    pub fn diagnostic(&self, project: &CheckedProject) -> Diagnostic {
        let file = project.modules.get(self.module).map(|m| m.source.clone());
        let message = format!("runtime error: {}", self.message);
        let code = if self.captured_task_panic {
            Some("E_TASK_PANIC")
        } else {
            self.diagnostic_code
        };
        let mut diag = match code {
            Some(code) => Diagnostic::error_code(file, self.span, code, message),
            None => Diagnostic::error(file, self.span, message),
        };
        for frame in &self.trace {
            if let Some(m) = project.modules.get(frame.module) {
                let (line, col) = m.source.line_col(frame.span.start);
                diag = diag.with_note(format!(
                    "in `{}` at {}:{}:{}",
                    frame.function,
                    m.source.display_path(),
                    line,
                    col
                ));
            }
        }
        diag
    }
}

const MAX_CALL_DEPTH: usize = 512;

#[derive(Clone, Copy)]
enum InvocationTier {
    Structured,
    Register,
    DirectRegisterLeaf,
}

enum Flow {
    Normal,
    Jump(Jump),
    Return(Value),
}

#[derive(Clone, Debug)]
pub(crate) enum SendValue {
    Void,
    Bool(bool),
    Int(i64),
    UInt(u64),
    Float(f64),
    Str(String),
    Array(Vec<SendValue>),
    /// Opaque runtime handle (channel, task, cancellation token). The object
    /// identity lives in a process-wide registry; only the numeric id crosses
    /// the thread boundary.
    Handle { name: String, id: i64 },
    /// Cross-thread strong reference (`arc<T>`). The `Arc` itself is
    /// `Send + Sync`; the inner payload is the Send-safe [`Shared`] subset.
    Arc(std::sync::Arc<std::sync::Mutex<crate::value::Shared>>),
}

impl SendValue {
    pub(crate) fn from_value(value: &Value) -> Result<Self, String> {
        Ok(match value {
            Value::Void => SendValue::Void,
            Value::Bool(v) => SendValue::Bool(*v),
            Value::Int(v) => SendValue::Int(*v),
            Value::UInt(v) => SendValue::UInt(*v),
            Value::Float(v) => SendValue::Float(*v),
            Value::Str(v) => SendValue::Str(v.to_string()),
            Value::Array(items) | Value::List(items) => SendValue::Array(
                items
                    .borrow()
                    .iter()
                    .map(SendValue::from_value)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
            Value::Obj(object) => {
                let object = object.borrow();
                if matches!(
                    object.name.as_str(),
                    "Channel" | "Task" | "CancellationToken"
                ) {
                    if let Some((_, Value::Int(id))) =
                        object.fields.iter().find(|(name, _)| name == "id")
                    {
                        return Ok(SendValue::Handle {
                            name: object.name.clone(),
                            id: *id,
                        });
                    }
                }
                return Err(format!(
                    "coroutine arguments must be copyable scalars or arrays, found `{}`",
                    object.name
                ));
            }
            Value::Arc(inner) => SendValue::Arc(inner.clone()),
            other => {
                return Err(format!(
                    "coroutine arguments must be copyable scalars or arrays, found `{}`",
                    other.type_name()
                ))
            }
        })
    }

    pub(crate) fn into_value(self) -> Value {
        match self {
            SendValue::Void => Value::Void,
            SendValue::Bool(v) => Value::Bool(v),
            SendValue::Int(v) => Value::Int(v),
            SendValue::UInt(v) => Value::UInt(v),
            SendValue::Float(v) => Value::Float(v),
            SendValue::Str(v) => Value::str(v),
            SendValue::Array(items) => {
                Value::array(items.into_iter().map(SendValue::into_value).collect())
            }
            SendValue::Handle { name, id } => Value::obj(crate::value::Obj {
                key: name.clone(),
                name,
                fields: vec![("id".to_string(), Value::Int(id))],
            }),
            SendValue::Arc(inner) => Value::Arc(inner),
        }
    }
}

/// A deferred `go` task for the single-threaded WebAssembly runtime.
#[cfg(target_arch = "wasm32")]
struct WebCoroutine {
    module: usize,
    name: String,
    args: Vec<Value>,
    task_id: Option<i64>,
    cancel: Option<Arc<TaskCancellation>>,
    fallible: bool,
}

/// Package imports and builtin namespaces of the checked program, deduplicated and
/// sorted. Used by the runtime capability assertion.
fn referenced_modules(project: &CheckedProject) -> Vec<String> {
    let mut modules: Vec<String> = project.referenced_capabilities().map(str::to_owned).collect();
    modules.sort();
    modules.dedup();
    modules
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PublicationPhase {
    Idle,
    RestartableMain,
    ColdInitialization,
    HotInitialization,
}

enum PublicationEffect<'a> {
    Worker,
    HostCallback(&'a str),
    Builtin(&'a str),
}

// Called on canonical builtin names, never on package aliases or source text.
// Even read-like Sys file/OS calls enter the shared lazy registry. The five
// raw Fs observations do not publish a handle or mutate persistent VM state.
fn requires_io_commit(name: &str) -> bool {
    match name {
        "Fs.ReadToString" | "Fs.Exists" | "Fs.ListDir" | "Fs.Cwd" | "Fs.Canonicalize" => false,
        "Sys.Exec" | "Io.ReadBytes" | "Io.WriteBytes" => true,
        _ => name.starts_with("Fs.") || name.starts_with("Sys.Fs") || name.starts_with("Sys.Os"),
    }
}

#[cfg(test)]
#[test]
fn hot_io_gate_classifies_operations_without_invoking_them() {
    for name in [
        "Fs.WriteString", "Fs.CreateDirAll", "Fs.Remove", "Fs.Future",
        "Sys.FsSetRoot", "Sys.FsRoot", "Sys.FsCaps", "Sys.FsGrant", "Sys.FsRevoke",
        "Sys.FsOpenReader", "Sys.FsReadChunk", "Sys.FsSeek", "Sys.FsClose",
        "Sys.FsWriteTextAtomic", "Sys.FsLockExclusive", "Sys.FsUnlock", "Sys.FsFuture",
        "Sys.OsSetCwd", "Sys.OsMonotonicMs", "Sys.OsExit", "Sys.OsFuture",
        "Io.ReadBytes", "Io.WriteBytes", "Sys.Exec",
    ] {
        assert!(requires_io_commit(name), "{name}");
    }
    for name in [
        "Fs.ReadToString", "Fs.Exists", "Fs.ListDir", "Fs.Cwd", "Fs.Canonicalize",
        "Io.Println", "Io.ReadLine", "Os.Platform", "Sys.SyncAtomI64Load", "Sys.Execution",
    ] {
        assert!(!requires_io_commit(name), "{name}");
    }
}

/// A source-watch candidate carries the effective policy of its checked
/// project. Archive and other host publications retain the installed policy.
pub struct PendingReload {
    program: Arc<CheckedProject>,
    policy: ReloadPolicy,
    commit_notice: Option<String>,
}

impl PendingReload {
    pub fn program(&self) -> &Arc<CheckedProject> {
        &self.program
    }
}

pub type ReloadSlot = Arc<Mutex<Option<PendingReload>>>;

enum ReloadPolicy {
    Keep,
    Source(Option<BTreeSet<String>>),
}

impl ReloadPolicy {
    fn preflight<'a>(
        &'a self,
        installed: &'a Option<BTreeSet<String>>,
    ) -> Result<Option<&'a BTreeSet<String>>, Vec<Diagnostic>> {
        let Self::Source(checked) = self else { return Ok(installed.as_ref()); };
        if let Some(previous) = installed {
            let escalation = match checked {
                None => Some("the candidate is unrestricted".to_string()),
                Some(next) if !next.is_subset(previous) => Some(format!(
                    "additional module(s): {}",
                    next.difference(previous).map(String::as_str).collect::<Vec<_>>().join(", "),
                )),
                Some(_) => None,
            };
            if let Some(detail) = escalation {
                return Err(vec![Diagnostic::error_code(
                    None,
                    Span::default(),
                    "E_HOT_RELOAD_POLICY_WIDEN",
                    format!("source watch cannot widen module policy ({detail}); restart to apply it"),
                )]);
            }
        }
        Ok(checked.as_ref())
    }
}

/// Distinguish a legacy boolean Join from both nominal await families.
/// The operand ID belongs to the checked site, not the runtime Task handle.
#[cfg(not(target_arch = "wasm32"))]
enum AwaitProjection {
    Join,
    ChildI32(ExprId),
    Unit(ExprId),
}

/// A resumed VM must never mistake a spent or missing delivery for an
/// ordinary await. Each worker step owns a fresh, non-cloneable slot.
#[cfg(not(target_arch = "wasm32"))]
enum AwaitDelivery {
    Ordinary,
    Armed {
        id: ExprId,
        projection: AwaitProjection,
        result: crate::builtins::ResumeJoin,
    },
    Closed,
}

#[derive(Clone, Copy)]
struct ScopeSite {
    launch: ExprId,
    worker: ExprId,
    token: Option<ExprId>,
}

// One ordinary scoped job owns the only delivery into the checked
// Channel<Task>. A name, function reference or Task id is not this permit.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) struct ScopePermit {
    site: ScopeSite,
    parent: i64,
    handles: [i64; 3],
    // Allocation identity only. The job / continuation owns the strong Arc.
    owner: Option<std::sync::Weak<Mutex<crate::value::Shared>>>,
    observer: Option<i64>,
    entered: bool,
    delivered: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl ScopePermit {
    fn handles(args: &[Value], slots: [usize; 3]) -> Option<[i64; 3]> {
        use crate::builtins::handle_id;
        let [target, children, effects] = slots;
        Some([
            handle_id(args.get(target)?, "Task")?,
            handle_id(args.get(children)?, "Channel")?,
            handle_id(args.get(effects)?, "Channel")?,
        ])
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for ScopePermit {
    fn drop(&mut self) {
        if !self.delivered {
            crate::builtins::abort_scope_handoff(self.parent, self.handles[1], self.observer);
        }
    }
}

// The queued callback and a suspended continuation have distinct grants.
// Bind to the new Task before registration can enqueue an immediate Ready.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) enum ResumePermit {
    Drain(DrainPermit),
    Ancestor(typed_ancestor::Child),
    Select(typed_select::Child),
    Deadline(typed_deadline_scope::Child),
}

#[cfg(not(target_arch = "wasm32"))]
impl ResumePermit {
    pub(crate) fn bind_frame(&mut self, id: i64) {
        match self {
            Self::Drain(permit) => permit.bind_frame(id),
            Self::Ancestor(permit) => permit.bind_frame(id),
            Self::Select(permit) => permit.bind_frame(id),
            Self::Deadline(permit) => permit.bind_frame(id),
        }
    }

    pub(crate) fn install<H: Host>(self, vm: &mut Vm<H>) {
        match self {
            Self::Drain(permit) => vm.drain_permit = Some(permit),
            Self::Ancestor(permit) => vm.ancestor_child = Some(permit),
            Self::Select(permit) => vm.select_child = Some(permit),
            Self::Deadline(permit) => vm.deadline_child = Some(permit),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntrySite {
    Host,
    #[cfg(not(target_arch = "wasm32"))]
    HttpCallback,
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) enum HttpCallbackResult {
    Respond(Result<Value, Vec<Diagnostic>>),
    Stop,
}

#[cfg(not(target_arch = "wasm32"))]
struct FailedRequest {
    owner: Arc<crate::scheduler::RootInvocation>,
    until: std::time::Instant,
    // Some until the enclosing root takes the original diagnostics. A
    // late retirement cannot restart the failed listener during unwinding.
    diagnostics: Option<Vec<Diagnostic>>,
}

// Scoped to one mutable VM borrow. Restoring the dynamic marker never waits
// or runs scheduler callbacks. Recoverable errors are handled outside Drop.
#[cfg(not(target_arch = "wasm32"))]
struct RootLease<'a, H: Host> {
    vm: &'a mut Vm<H>,
    previous: Option<Arc<crate::scheduler::RootInvocation>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl<H: Host> Drop for RootLease<'_, H> {
    fn drop(&mut self) {
        self.vm.root_owner = self.previous.take();
    }
}

pub struct Vm<H: Host> {
    project: Option<Arc<CheckedProject>>,
    host: H,
    globals: HashMap<String, Value>,
    mocks: HashMap<String, Value>,
    call_depth: usize,
    register_words: Vec<i64>,
    packed_local_words: packed_local::PackedLocalWords,
    profiler: Option<Profiler>,
    profiler_tag: String,
    analysis: Option<AnalysisSink>,
    analysis_stmts: u64,
    pub reload_count: u64,
    reload_slot: ReloadSlot,
    publication_phase: PublicationPhase,
    cancel_flag: Option<Arc<TaskCancellation>>,
    current_task: Option<i64>,
    fallible_task: bool,
    #[cfg(not(target_arch = "wasm32"))]
    await_delivery: AwaitDelivery,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) scope_permit: Option<ScopePermit>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) drain_permit: Option<DrainPermit>,
    #[cfg(not(target_arch = "wasm32"))]
    drain_root: Option<typed_drain::DrainRoot>,
    #[cfg(not(target_arch = "wasm32"))]
    failure_root: Option<typed_failure::FailureRoot>,
    #[cfg(not(target_arch = "wasm32"))]
    failure_job: Option<typed_failure::Entry>,
    #[cfg(not(target_arch = "wasm32"))]
    ancestor_driver: Option<typed_ancestor::Driver>,
    #[cfg(not(target_arch = "wasm32"))]
    ancestor_parent: Option<typed_ancestor::Parent>,
    #[cfg(not(target_arch = "wasm32"))]
    ancestor_child: Option<typed_ancestor::Child>,
    #[cfg(not(target_arch = "wasm32"))]
    select_root: Option<Box<typed_select::Root>>,
    #[cfg(not(target_arch = "wasm32"))]
    select_parent: Option<typed_select::Parent>,
    #[cfg(not(target_arch = "wasm32"))]
    scheduled_parent: Option<Box<typed_scheduled::Parent>>,
    #[cfg(not(target_arch = "wasm32"))]
    timer_origin: Option<Box<typed_timer::Origin>>,
    #[cfg(not(target_arch = "wasm32"))]
    local_deadline: Option<Box<typed_local_deadline::Root>>,
    #[cfg(not(target_arch = "wasm32"))]
    deadline_root: Option<Box<typed_deadline_scope::Root>>,
    #[cfg(not(target_arch = "wasm32"))]
    deadline_parent: Option<typed_deadline_scope::Parent>,
    #[cfg(not(target_arch = "wasm32"))]
    deadline_child: Option<typed_deadline_scope::Child>,
    #[cfg(not(target_arch = "wasm32"))]
    select_child: Option<typed_select::Child>,
    rng_state: u64,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fs_grants: Arc<crate::builtins::FsGrants>,
    #[cfg(not(target_arch = "wasm32"))]
    scheduler: Option<Arc<crate::scheduler::Scheduler>>,
    #[cfg(not(target_arch = "wasm32"))]
    root_owner: Option<Arc<crate::scheduler::RootInvocation>>,
    #[cfg(not(target_arch = "wasm32"))]
    failed_root: Option<Arc<crate::scheduler::RootInvocation>>,
    #[cfg(not(target_arch = "wasm32"))]
    failed_request: Option<FailedRequest>,
    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) root_budget: Option<std::time::Duration>,
    #[cfg(not(target_arch = "wasm32"))]
    in_worker: bool,
    #[cfg(target_arch = "wasm32")]
    coroutines: VecDeque<WebCoroutine>,
    #[cfg(target_arch = "wasm32")]
    coroutine_running: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) net: NetRegistry,
    /// Modules permitted by the project policy. `None` = unrestricted.
    allowed_modules: Option<BTreeSet<String>>,
}

impl<H: Host> Vm<H> {
    pub fn new(host: H) -> Self {
        #[cfg(not(target_arch = "wasm32"))]
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e3779b97f4a7c15);
        #[cfg(target_arch = "wasm32")]
        let seed = 0x9e3779b97f4a7c15u64;
        Self {
            project: None,
            host,
            globals: HashMap::new(),
            mocks: HashMap::new(),
            call_depth: 0,
            register_words: Vec::new(),
            packed_local_words: Default::default(),
            profiler: None,
            profiler_tag: "main".to_string(),
            analysis: None,
            analysis_stmts: 0,
            reload_count: 0,
            reload_slot: Arc::new(Mutex::new(None)),
            publication_phase: PublicationPhase::Idle,
            cancel_flag: None,
            current_task: None,
            fallible_task: false,
            #[cfg(not(target_arch = "wasm32"))]
            await_delivery: AwaitDelivery::Ordinary,
            #[cfg(not(target_arch = "wasm32"))]
            scope_permit: None,
            #[cfg(not(target_arch = "wasm32"))]
            drain_permit: None,
            #[cfg(not(target_arch = "wasm32"))]
            drain_root: None,
            #[cfg(not(target_arch = "wasm32"))]
            failure_root: None,
            #[cfg(not(target_arch = "wasm32"))]
            failure_job: None,
            #[cfg(not(target_arch = "wasm32"))]
            ancestor_driver: None,
            #[cfg(not(target_arch = "wasm32"))]
            ancestor_parent: None,
            #[cfg(not(target_arch = "wasm32"))]
            ancestor_child: None,
            #[cfg(not(target_arch = "wasm32"))]
            select_root: None,
            #[cfg(not(target_arch = "wasm32"))]
            select_parent: None,
            #[cfg(not(target_arch = "wasm32"))]
            scheduled_parent: None,
            #[cfg(not(target_arch = "wasm32"))]
            timer_origin: None,
            #[cfg(not(target_arch = "wasm32"))]
            local_deadline: None,
            #[cfg(not(target_arch = "wasm32"))]
            deadline_root: None,
            #[cfg(not(target_arch = "wasm32"))]
            deadline_parent: None,
            #[cfg(not(target_arch = "wasm32"))]
            deadline_child: None,
            #[cfg(not(target_arch = "wasm32"))]
            select_child: None,
            rng_state: seed | 1,
            #[cfg(not(target_arch = "wasm32"))]
            fs_grants: Arc::default(),
            #[cfg(not(target_arch = "wasm32"))]
            scheduler: None,
            #[cfg(not(target_arch = "wasm32"))]
            root_owner: None,
            #[cfg(not(target_arch = "wasm32"))]
            failed_root: None,
            #[cfg(not(target_arch = "wasm32"))]
            failed_request: None,
            #[cfg(all(test, not(target_arch = "wasm32")))]
            root_budget: None,
            #[cfg(not(target_arch = "wasm32"))]
            in_worker: false,
            #[cfg(target_arch = "wasm32")]
            coroutines: VecDeque::new(),
            #[cfg(target_arch = "wasm32")]
            coroutine_running: false,
            #[cfg(not(target_arch = "wasm32"))]
            net: NetRegistry::new(),
            allowed_modules: None,
        }
    }

    /// Inject the project's permitted module set. `None` leaves the VM
    /// unrestricted (open default policy).
    pub fn set_allowed_modules(&mut self, allowed: Option<&BTreeSet<String>>) {
        self.allowed_modules = allowed.cloned();
    }

    pub fn host(&mut self) -> &mut H {
        &mut self.host
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn attach_scheduler(&mut self, scheduler: Arc<crate::scheduler::Scheduler>) {
        self.fs_grants = scheduler.fs_grants.clone();
        self.scheduler = Some(scheduler);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn mark_worker(&mut self) {
        self.in_worker = true;
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn inherit_root(&mut self, owner: Arc<crate::scheduler::RootInvocation>) {
        debug_assert!(self.in_worker && self.root_owner.is_none());
        self.root_owner = Some(owner);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn grow_scheduler(&self) {
        if self.in_worker {
            if let Some(scheduler) = &self.scheduler {
                scheduler.grow();
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn enter_task(&mut self, task_id: Option<i64>, flag: Arc<TaskCancellation>) {
        self.current_task = task_id;
        self.cancel_flag = Some(flag);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn load_resume_project(&mut self, project: Arc<CheckedProject>) {
        // Known transitive callees cannot access globals. Do not replay
        // unrelated initializers on wake; the native resume entry never does.
        debug_assert!(self.in_worker && self.project.is_none() && project.uses_resumable_tasks());
        self.await_delivery = AwaitDelivery::Closed; // a start has no await delivery
        self.project = Some(project);
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn run_resume_start(
        &mut self, module: usize, name: &str, captures: &[Option<SendValue>; crate::ir::RESUME_SLOTS],
    ) -> Result<crate::scheduler::ResumeStep, Vec<Diagnostic>> {
        use crate::scheduler::ResumeStep;
        let project = self.project.clone().expect("resumed project");
        let result = (|| -> Result<ResumeStep, RuntimeError> {
            let key = format!("m{module}::{name}");
            let worker = &project.functions[&key];
            let fail = || RuntimeError::new(module, worker.span, "invalid checked continuation start");
            if project.is_async_producer(&key) {
                // This entry belongs to the queued child. Never invoke it via
                // ordinary calls, or replay module initializers on its worker.
                let [Some(SendValue::Int(n)), None, None, None] = captures else { return Err(fail()); };
                if !crate::ir::TYPED_ASYNC_ENABLED || i32::try_from(*n).is_err() {
                    return Err(fail());
                }
                self.check_cancelled(module, worker.span)?;
                let returned = self.with_named_call(worker, module, worker.span, |vm| {
                    vm.invoke(worker, vec![Value::Int(*n)], None)
                })?;
                let Value::Int(value) = returned else { return Err(fail()); };
                return Ok(ResumeStep::CompleteI32(i32::try_from(value).map_err(|_| fail())?));
            }
            let plan = project.continuation(&key).ok_or_else(fail)?;
            let body = executable_body(&project, worker)
                .map_err(|error| RuntimeError::new(module, error.span, error.to_string()))?
                .ok_or_else(fail)?;
            let local = worker.params.iter().zip(captures).map(|((name, _), capture)|
                capture.clone().map(|v| (name.clone(), v.into_value())).ok_or_else(fail))
                .collect::<Result<HashMap<_, _>, _>>()?;
            let mut scopes = vec![local];
            if let Some(child) = &plan.child_start {
                let start = project.async_start(child.producer).ok_or_else(fail)?;
                if !crate::ir::TYPED_ASYNC_ENABLED || plan.deadline_start.is_some()
                    || !child.matches(&project, worker, plan)
                    || start.target != child.target || start.result != crate::ir::AsyncOutput::Int32
                    || !project.is_async_producer(&child.target)
                {
                    return Err(fail());
                }
                let producer = project.functions.get(&child.target).ok_or_else(fail)?;
                let argument = child.argument(body).ok_or_else(fail)?;
                // PC0 owns the pure prefix and the sole evaluation of the
                // launch operand. Stage only the proven live scalars.
                for instruction in child.prefix(body).ok_or_else(fail)? {
                    self.check_cancelled(module, instruction.span)?;
                    if !matches!(self.exec_stmt(module, &mut scopes, instruction)?, Flow::Normal) {
                        return Err(fail());
                    }
                }
                self.check_cancelled(module, argument.span)?;
                let Value::Int(n) = self.eval(module, &mut scopes, argument)? else { return Err(fail()); };
                let argument = i32::try_from(n).map_err(|_| fail())?;
                let snapshot = crate::scheduler::ChildSnapshot::capture(
                    self.current_task.ok_or_else(fail)?, child, &scopes[0],
                ).ok_or_else(fail)?;
                return Ok(ResumeStep::ChildI32 {
                    module: producer.module,
                    name: producer.name.clone(),
                    argument,
                    snapshot,
                });
            }
            let start = plan.deadline_start.as_ref().ok_or_else(fail)?;
            if plan.unit_await.is_some() && !self.local_deadline_worker(&project, &key, start.producer, captures, true) {
                return Err(fail());
            }
            for instruction in start.prefix(body).ok_or_else(fail)? {
                self.check_cancelled(module, instruction.span)?;
                if !matches!(self.exec_stmt(module, &mut scopes, instruction)?, Flow::Normal) {
                    return Err(fail());
                }
            }
            let delay = start.delay(body).ok_or_else(fail)?;
            self.check_cancelled(module, delay.span)?;
            let Value::Int(delay) = self.eval(module, &mut scopes, delay)? else { return Err(fail()); };
            let delay = i32::try_from(delay).map_err(|_| fail())?;
            Ok(ResumeStep::Deadline(i64::from(delay)))
        })();
        result.map_err(|error| vec![error.diagnostic(&project)])
    }

    // The scalar-loop unit probes do not issue serial starts.
    #[cfg(all(test, target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
    pub(crate) fn run_resume_step(
        &mut self, module: usize, name: &str, pc: crate::ir::ResumePc, result: crate::builtins::ResumeJoin,
        captures: &[Option<SendValue>; crate::ir::RESUME_SLOTS],
        spills: &mut [Option<SendValue>; crate::ir::RESUME_SPILLS],
    ) -> Result<Option<crate::ir::ResumePc>, Vec<Diagnostic>> {
        self.advance_resume_step(module, name, pc, result, captures, spills, None)
            .map(|step| match step {
                crate::scheduler::ResumeStep::Await(next) => next,
                _ => panic!("expected ordinary loop transfer"),
            })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn advance_resume_step(
        &mut self, module: usize, name: &str, pc: crate::ir::ResumePc, result: crate::builtins::ResumeJoin,
        captures: &[Option<SendValue>; crate::ir::RESUME_SLOTS],
        spills: &mut [Option<SendValue>; crate::ir::RESUME_SPILLS],
        mut serial: Option<&mut crate::scheduler::SerialLease>,
    ) -> Result<crate::scheduler::ResumeStep, Vec<Diagnostic>> {
        use crate::scheduler::ResumeStep;
        let project = self.project.clone().expect("resumed project");
        let result = (|| -> Result<_, RuntimeError> {
            let key = format!("m{module}::{name}");
            let worker = project.functions.get(&key).ok_or_else(|| RuntimeError::new(module, Span::default(), "missing resumable worker"))?;
            let plan = project.continuation(&key).expect("checked continuation");
            let site = plan.site(pc).ok_or_else(|| RuntimeError::new(module, worker.span, "invalid checked resume PC"))?;
            let body = executable_body(&project, worker)
                .map_err(|e| RuntimeError::new(module, e.span, e.to_string()))?
                .ok_or_else(|| RuntimeError::new(module, worker.span, "missing resumable worker body"))?;
            let mut scopes = vec![HashMap::new()];
            let local = &mut scopes[0];
            for ((name, _), value) in worker.params.iter().zip(captures) {
                local.insert(name.clone(), value.clone().expect("initialized capture").into_value());
            }
            let present = spills.iter().enumerate().fold(0, |bits, (i, slot)| {
                bits | (i64::from(slot.is_some()) << i)
            });
            if present != site.incoming_mask {
                return Err(RuntimeError::new(module, worker.span, "invalid initialized resume slots"));
            }
            let child = plan.child_site(pc);
            if child.is_some() != plan.child_start.is_some()
                || serial.is_some() != (child.is_some() && plan.sites.len() == 2)
            {
                return Err(RuntimeError::new(module, worker.span, "invalid serial observer"));
            }
            if let Some(child) = child {
                // PC2 may have a hole or an unrelated type in an old slot.
                // Only this generation's rechecked layout can interpret it.
                if !crate::ir::TYPED_ASYNC_ENABLED || !child.matches(&project, worker, plan)
                    || !crate::scheduler::ChildSnapshot::valid(child, spills)
                {
                    return Err(RuntimeError::new(module, worker.span, "invalid checked child snapshot"));
                }
                for (index, value) in spills.iter().enumerate() {
                    if let Some(value) = value {
                        let live = child.live_at(index).ok_or_else(||
                            RuntimeError::new(module, worker.span, "missing live child binding"))?;
                        local.insert(live.binding.clone(), value.clone().into_value());
                    }
                }
            }
            let iteration = if matches!(site.edge, crate::ir::ResumeEdge::Repeat { .. }) {
                let control = plan.counted_loop.as_ref().ok_or_else(|| RuntimeError::new(module, worker.span, "missing checked loop"))?;
                match &spills[control.slot] {
                    Some(SendValue::Int(index)) if (0..control.trips).contains(index) => Some((control, *index)),
                    _ => return Err(RuntimeError::new(module, worker.span, "invalid checked loop index")),
                }
            } else { None };
            scopes.resize_with(site.region.depth() + 1, HashMap::new);
            if child.is_none() {
                for (i, (spill, value)) in plan.spills.iter().zip(spills.iter()).enumerate() {
                    if present & (1 << i) != 0 {
                        let scope = &mut scopes[spill.region.depth()];
                        scope.insert(spill.binding.clone(), value.clone().expect("checked spill mask").into_value());
                    }
                }
            }
            let instructions = site.instructions(body)
                .ok_or_else(|| RuntimeError::new(module, worker.span, "invalid checked resume region"))?;
            let invalid = || RuntimeError::new(module, worker.span, "invalid checked resume binding");
            let Some(Instruction { op: Statement::Bind { init, .. }, .. }) = instructions.first()
                else { return Err(invalid()); };
            let ExprKind::Await(operand) = &init.kind else { return Err(invalid()); };
            if site.pc != pc || init.id != site.await_id {
                return Err(invalid());
            }
            let projection = if plan.unit_await.is_some() {
                // Admission checked the whole graph. On wake bind only this
                // PC's proof, even if two parameters carry the same Task.
                // A missing leg is never a legacy Join or a synchronous read.
                let unit = plan.unit_site(pc).ok_or_else(invalid)?;
                if !crate::ir::TYPED_ASYNC_ENABLED || unit.await_id != site.await_id
                    || unit.operand != operand.id
                {
                    return Err(invalid());
                }
                if let Some(start) = &plan.deadline_start {
                    if pc != crate::ir::ResumePc::FIRST || site.task_slot != 0
                        || !self.local_deadline_worker(&project, &key, start.producer, captures, false)
                        || !project.async_local_deadline_for(&key).is_some_and(|d| {
                            d.await_id() == site.await_id && d.operand() == operand.id
                        })
                    {
                        return Err(invalid());
                    }
                } else if !matches!(worker.params.get(site.task_slot),
                    Some((name, Type::Task)) if name == &unit.binding)
                    || !plan.unit_operand_matches(pc, worker, operand)
                {
                    return Err(invalid());
                }
                AwaitProjection::Unit(unit.operand)
            } else if let Some(child) = child {
                if child.await_id != site.await_id || child.await_operand() != operand.id
                    || !matches!(&operand.kind, ExprKind::Ident(name) if name == &child.binding)
                {
                    return Err(invalid());
                }
                AwaitProjection::ChildI32(operand.id)
            } else {
                AwaitProjection::Join
            };
            if crate::ir::TYPED_ASYNC_ENABLED {
                let select = project.async_select_scope_for(&key).filter(|s| key == s.child_key());
                if select.is_some() || self.select_child.is_some() {
                    let (grant, s) = self.select_child.as_ref().zip(select).ok_or_else(invalid)?;
                    if !self.in_worker || !grant.enter(&project, s, self.current_task,
                        self.cancel_flag.as_ref(), captures, pc, site.task_slot, &spills[0], result)
                    {
                        return Err(invalid());
                    }
                }
                let ancestor = project.async_ancestor_for(&key).filter(|a| key == a.child_key());
                if ancestor.is_some() || self.ancestor_child.is_some() {
                    let (grant, a) = self.ancestor_child.as_mut().zip(ancestor).ok_or_else(invalid)?;
                    if !self.in_worker || pc != crate::ir::ResumePc::FIRST || site.task_slot != 0
                        || init.id != a.await_id() || operand.id != a.operand()
                        || !grant.accept(&project, a, self.current_task, self.cancel_flag.as_ref(), captures, result)
                    {
                        return Err(invalid());
                    }
                }
                let edge = typed_drain::NestedEdge::lookup(&project, &key)
                    .filter(|d| key == d.parent);
                if edge.is_some() || self.drain_permit.is_some() {
                    let (permit, d) = self.drain_permit.as_mut().zip(edge).ok_or_else(invalid)?;
                    if !self.in_worker || !permit.belongs_to(&project)
                        || pc != crate::ir::ResumePc::FIRST || site.task_slot != 0
                        || init.id != d.await_id || operand.id != d.operand || !permit.matches_edge(d)
                        || !permit.accept_delivery(self.current_task, captures, result)
                    {
                        return Err(invalid());
                    }
                }
            }
            self.await_delivery = AwaitDelivery::Armed { id: site.await_id, projection, result };
            let guard = iteration.and_then(|(loop_, _)| loop_.break_at);
            let break_target = guard.map(|ordinal| {
                site.loop_break_target(body, ordinal)
                    .ok_or_else(|| RuntimeError::new(module, worker.span, "invalid guarded loop break"))
            }).transpose()?;
            let mut broke = false;
            for (ordinal, instruction) in instructions.iter().enumerate() {
                self.check_cancelled(module, instruction.span)?;
                let flow = self.exec_stmt(module, &mut scopes, instruction)?;
                if ordinal == 0 {
                    if !matches!(self.await_delivery, AwaitDelivery::Closed) {
                        return Err(RuntimeError::new(module, instruction.span, "unclaimed resume delivery"));
                    }
                    // Only the actual terminal claim can be closed; neither
                    // the eventual arm nor an integer value is authority.
                    if let Some(lease) = serial.as_deref_mut() {
                        if !self.in_worker || !lease.consume(
                            self.scheduler.as_ref().ok_or_else(invalid)?, &project,
                            self.current_task.ok_or_else(invalid)?, self.cancel_flag.as_ref().ok_or_else(invalid)?,
                            pc, site.await_id, result,
                        ) { return Err(invalid()); }
                    }
                }
                match flow {
                    Flow::Normal => {}
                    Flow::Jump(crate::ir::Jump::Break(target))
                        if guard == Some(ordinal) && break_target == Some(target) =>
                    {
                        broke = true;
                        break;
                    }
                    Flow::Jump(_) => return Err(RuntimeError::new(module, instruction.span, "unproven resumed loop transfer")),
                    _ if serial.is_some() => return Err(invalid()),
                    _ => return Ok(ResumeStep::Await(None)),
                }
            }
            if serial.is_some() {
                let crate::ir::ResumeEdge::Jump(to) = site.edge else {
                    return if pc.number() == 2 && site.edge == crate::ir::ResumeEdge::Stop {
                        Ok(ResumeStep::Await(None))
                    } else { Err(invalid()) };
                };
                let edge = plan.child_edge(pc, to).ok_or_else(invalid)?;
                let second = plan.child_site(to).ok_or_else(invalid)?;
                let start = project.async_start(second.producer).ok_or_else(invalid)?;
                if edge.policy != crate::ir::ChildPolicy::AfterExhaustiveMatch
                    || !matches!(self.await_delivery, AwaitDelivery::Closed)
                    || start.target != second.target || start.result != crate::ir::AsyncOutput::Int32
                    || !project.is_async_producer(&second.target)
                {
                    return Err(invalid());
                }
                let producer = project.functions.get(&second.target).ok_or_else(invalid)?;
                let argument = second.argument(body).ok_or_else(invalid)?;
                self.check_cancelled(module, argument.span)?;
                let Value::Int(n) = self.eval(module, &mut scopes, argument)? else { return Err(invalid()); };
                let argument = i32::try_from(n).map_err(|_| invalid())?;
                let snapshot = crate::scheduler::ChildSnapshot::capture(
                    self.current_task.ok_or_else(invalid)?, second, &scopes[0],
                ).ok_or_else(invalid)?;
                // No writeback here. The old layout and closed observer
                // remain owned by this frame until the scheduler commits.
                return Ok(ResumeStep::NextChild {
                    to, module: producer.module, name: producer.name.clone(), argument, snapshot,
                });
            }
            let mut outgoing = site.outgoing_mask;
            let next = match site.edge {
                crate::ir::ResumeEdge::Stop => return Ok(ResumeStep::Await(None)),
                crate::ir::ResumeEdge::Jump(next) => next,
                crate::ir::ResumeEdge::Repeat { again, exit } => {
                    let (control, index) = iteration.expect("checked loop stage");
                    let next = index + 1;
                    if !broke && next < control.trips {
                        spills[control.slot] = Some(SendValue::Int(next));
                        outgoing = site.incoming_mask;
                        again
                    } else {
                        exit
                    }
                }
                crate::ir::ResumeEdge::Select { branch, on_true, on_false } => {
                    let condition = site.condition(body, branch)
                        .ok_or_else(|| RuntimeError::new(module, worker.span, "missing checked resume condition"))?;
                    self.check_cancelled(module, condition.span)?;
                    let value = self.eval(module, &mut scopes, condition)?;
                    if cond_truthy(&value, module, condition.span)? { on_true } else { on_false }
                }
            };
            for (i, (slot, spill)) in spills.iter_mut().zip(&plan.spills).enumerate() {
                if (site.new_spill_mask | site.writeback_mask) & (1 << i) != 0 {
                    *slot = Some(if plan.counted_loop.as_ref().is_some_and(|loop_| loop_.initializer == pc && loop_.slot == i) {
                        SendValue::Int(0)
                    } else {
                        SendValue::from_value(&scopes[spill.region.depth()][&spill.binding])
                            .map_err(|reason| RuntimeError::new(module, worker.span, reason))?
                    });
                } else if outgoing & (1 << i) == 0 {
                    // The plan can retire only scalar slots here; owned slots
                    // still belong to its existing terminal cleanup.
                    *slot = None;
                }
            }
            if self.select_child.as_mut().is_some_and(|grant| !grant.advance(next, &spills[0])) {
                return Err(invalid());
            }
            Ok(ResumeStep::Await(Some(next)))
        })();
        self.await_delivery = AwaitDelivery::Closed;
        result.map_err(|mut e| {
            e.trace.push(TraceFrame { function: name.to_owned(), module, span: Span::default() });
            vec![e.diagnostic(&project)]
        })
    }

    pub(crate) fn can_wait_on_channel_pair(&self) -> bool {
        !self.in_worker || (self.fallible_task && self.current_task.is_some())
    }

    pub(crate) fn set_fallible_task(&mut self, enabled: bool) {
        self.fallible_task = enabled;
    }

    pub(crate) fn capture_task_panic(&mut self, message: &str) -> bool {
        if let (true, Some(id)) = (self.fallible_task, self.current_task) {
            crate::builtins::task_mark_failed(id);
            self.host.eprint(&format!("wang: task panic: {message}\n"));
            true
        } else {
            false
        }
    }

    pub(crate) fn join_would_cycle(&self, target: &TaskCancellation) -> bool {
        self.cancel_flag.as_ref().is_some_and(|flag| flag.includes(target))
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancel_flag
            .as_ref()
            .is_some_and(|flag| flag.is_cancelled())
    }

    pub(crate) fn check_cancelled(&self, module: usize, span: Span) -> Result<(), RuntimeError> {
        if self.is_cancelled() {
            return Err(RuntimeError::new(module, span, "coroutine cancelled"));
        }
        Ok(())
    }

    pub(crate) fn available_parallelism(&self) -> usize {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(scheduler) = &self.scheduler {
                return scheduler.parallelism();
            }
            return std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(1);
        }
        #[cfg(target_arch = "wasm32")]
        {
            1
        }
    }

    /// Mock registry used by tests: replace a named dependency without
    /// requiring closures or function values.
    pub fn mock_set(&mut self, name: &str, value: Value) {
        self.mocks.insert(name.to_string(), value);
    }

    pub fn mock_get(&self, name: &str) -> Option<Value> {
        self.mocks.get(name).cloned()
    }

    pub fn mock_clear(&mut self) {
        self.mocks.clear();
    }

    /// Tag this VM's profiler samples (e.g. `worker-0`). Called by the
    /// scheduler before a worker job runs.
    pub fn set_profiler_tag(&mut self, tag: impl Into<String>) {
        self.profiler_tag = tag.into();
    }

    /// Enable the instrumented function profiler for subsequent calls.
    ///
    /// Attaches to the process-level shared sink so samples recorded by
    /// scheduler worker VMs are merged into the same report.
    pub fn enable_profiler(&mut self) {
        let shared = crate::profiler::activate_global();
        self.profiler = Some(Profiler::attach(shared, self.profiler_tag.clone()));
    }

    pub fn profiler(&self) -> Option<&Profiler> {
        self.profiler.as_ref()
    }

    /// Attach a thread-safe analysis sink. Enables function profiling and
    /// publishes stack/heap snapshots while the program runs.
    pub fn attach_analysis(&mut self, sink: AnalysisSink) {
        self.enable_profiler();
        self.analysis = Some(sink);
    }

    /// A handle shared with a file watcher. The watcher publishes a newly
    /// checked program; only the restartable `Vm::run` entry may consume it at
    /// its own statement boundary. Nested and named host calls finish on their
    /// installed project. A successful swap restarts `main`.
    pub fn reload_slot(&self) -> ReloadSlot {
        self.reload_slot.clone()
    }

    pub fn publish_reload(slot: &ReloadSlot, program: Arc<CheckedProject>) {
        Self::publish_candidate(slot, PendingReload {
            program, policy: ReloadPolicy::Keep, commit_notice: None,
        });
    }

    /// Offer a checked archive generation together with a line of CLI output
    /// to emit only if this exact generation commits at a safe point.
    pub fn publish_reload_with_notice(
        slot: &ReloadSlot,
        program: Arc<CheckedProject>,
        notice: String,
    ) {
        Self::publish_candidate(slot, PendingReload {
            program, policy: ReloadPolicy::Keep, commit_notice: Some(notice),
        });
    }

    /// Offer a checked filesystem generation and its resolved module policy
    /// as one candidate. Policy expansion is rejected at installation.
    pub fn publish_source_reload(
        slot: &ReloadSlot,
        program: Arc<CheckedProject>,
        allowed: Option<BTreeSet<String>>,
    ) {
        Self::publish_candidate(slot, PendingReload {
            program, policy: ReloadPolicy::Source(allowed), commit_notice: None,
        });
    }

    fn publish_candidate(slot: &ReloadSlot, candidate: PendingReload) {
        if let Ok(mut pending) = slot.lock() {
            *pending = Some(candidate);
        }
    }

    fn take_pending_reload(&mut self) -> Option<PendingReload> {
        // The restart sentinel belongs only to `run_inner`. Replacing the
        // project from a nested or hosted call would abort an in-flight
        // request and could feed its checked operands to another generation.
        if self.publication_phase != PublicationPhase::RestartableMain || self.call_depth != 1 {
            return None;
        }
        self.reload_slot
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
    }

    #[inline]
    pub(crate) fn admit_builtin(
        &self,
        name: &str,
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        self.require_committed_effect(PublicationEffect::Builtin(name), module, span)
    }

    #[inline]
    fn require_committed_effect(
        &self,
        effect: PublicationEffect<'_>,
        module: usize,
        span: Span,
    ) -> Result<(), RuntimeError> {
        if self.publication_phase != PublicationPhase::HotInitialization {
            return Ok(());
        }
        let (code, message) = match effect {
            PublicationEffect::Builtin(name) if requires_io_commit(name) => (
                "E_HOT_RELOAD_UNCOMMITTED_IO",
                format!("cannot call `{name}` in an uncommitted hot initializer; call it after the replacement is installed"),
            ),
            PublicationEffect::Builtin(_) => return Ok(()),
            PublicationEffect::Worker => (
                "E_HOT_RELOAD_UNCOMMITTED_TASK",
                "cannot start Wang work in an uncommitted hot initializer; launch it after the replacement is installed".into(),
            ),
            PublicationEffect::HostCallback(name) => (
                "E_HOT_RELOAD_UNCOMMITTED_HOST_CALL",
                format!("cannot call host function `{name}` in an uncommitted hot initializer; call it after the replacement is installed"),
            ),
        };
        let mut error = RuntimeError::new(module, span, message);
        error.diagnostic_code = Some(code);
        Err(error)
    }

    pub fn project(&self) -> Option<&Arc<CheckedProject>> {
        self.project.as_ref()
    }

    pub fn globals(&self) -> &HashMap<String, Value> {
        &self.globals
    }

    pub(crate) fn random_u64(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }

    pub(crate) fn random_f64(&mut self) -> f64 {
        (self.random_u64() >> 11) as f64 / ((1u64 << 53) as f64)
    }

    /// Load a checked project. Hot globals keep their previous values when the
    /// type still matches, which is what makes `wang run --watch` useful.
    pub fn load(
        &mut self,
        project: Arc<CheckedProject>,
        preserve_hot: bool,
    ) -> Result<(), Vec<Diagnostic>> {
        self.load_with_policy(project, preserve_hot, ReloadPolicy::Keep)
    }

    fn load_with_policy(
        &mut self,
        project: Arc<CheckedProject>,
        preserve_hot: bool,
        policy: ReloadPolicy,
    ) -> Result<(), Vec<Diagnostic>> {
        #[cfg(not(target_arch = "wasm32"))]
        self.check_root_reuse()?;
        #[cfg(target_arch = "wasm32")]
        if project.uses_resumable_tasks() {
            return Err(vec![Diagnostic::error_code(
                None, Span::default(), "E_TASK_RESUME_TARGET",
                "Task.LaunchResumable is not supported by the single-threaded WebAssembly runtime",
            )]);
        }
        if preserve_hot && (project.uses_resumable_tasks()
            || self.project.as_deref().is_some_and(CheckedProject::uses_resumable_tasks))
        {
            return Err(vec![Diagnostic::error_code(
                None, Span::default(), "E_TASK_RESUME_TARGET",
                "Task.LaunchResumable does not support hot reload",
            )]);
        }
        if project.uses_deadline_tasks()
            && !cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))
        {
            return Err(vec![Diagnostic::error_code(
                None, Span::default(), "E_TASK_DEADLINE_TARGET",
                "Task.AfterMs requires the Windows x64 MSVC VM",
            )]);
        }
        if preserve_hot && (project.uses_deadline_tasks()
            || self.project.as_deref().is_some_and(CheckedProject::uses_deadline_tasks))
        {
            return Err(vec![Diagnostic::error_code(
                None, Span::default(), "E_TASK_DEADLINE_TARGET",
                "Task.AfterMs does not support hot reload",
            )]);
        }
        if project.uses_channel_pair_select()
            && !cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))
        {
            return Err(vec![Diagnostic::error_code(
                None, Span::default(), "E_CHANNEL_SELECT_TARGET",
                "Channel.Select requires the Windows x64 MSVC VM",
            )]);
        }
        if preserve_hot && (project.uses_channel_pair_select()
            || self.project.as_deref().is_some_and(CheckedProject::uses_channel_pair_select))
        {
            return Err(vec![Diagnostic::error_code(
                None, Span::default(), "E_CHANNEL_SELECT_TARGET",
                "Channel.Select does not support hot reload",
            )]);
        }
        // Check before migrating state or evaluating any initializer.
        if let Some(allowed) = policy.preflight(&self.allowed_modules)? {
            let denied: Vec<_> = referenced_modules(&project)
                .into_iter()
                .filter(|module| !allowed.contains(module))
                .collect();
            if !denied.is_empty() {
                return Err(vec![Diagnostic::error_code(
                    None,
                    Span::default(),
                    "E_MODULE_DENIED",
                    format!(
                        "runtime module capability violation: module(s) {} are not allowed",
                        denied.join(", ")
                    ),
                )]);
            }
        }
        // An ordinary worker may run initializers while bootstrapping.
        // Its owner was installed before load; an unrelated earlier cold
        // load with no owner is intentionally outside this trial.
        #[cfg(not(target_arch = "wasm32"))]
        self.check_owned_graph(&project)?;
        // Stage the complete schema before installing any part of it. Module
        // indices can change when an import is added or reordered.
        let mut globals = HashMap::new();
        let mut preserved_keys = BTreeSet::new();
        let mut dropped = Vec::new();
        if let Some(previous) = self.project.as_deref().filter(|_| preserve_hot) {
            let schemas = crate::hot_schema::preflight(previous, &project)
                .map_err(|diagnostic| vec![diagnostic])?;
            let mut migration = HotMigration::new(previous, &project, schemas);
            let mut sources = HashMap::new();
            for global in previous.globals_in_initialization_order().filter(|g| g.hot) {
                sources.insert((hot_module(previous, global.module), global.name.as_str()), global);
            }
            // Migration stops at the first conflict. Use the same candidate
            // order as cold initialization, not the globals lookup table.
            for global in project.globals_in_initialization_order().filter(|g| g.hot) {
                let identity = (hot_module(&project, global.module), global.name.as_str());
                let Some(prior) = sources.get(&identity) else { continue };
                let Some(value) = self.globals.get(&prior.key) else { continue };
                let migrated = migration
                    .migrate_hot_value(&prior.ty, &global.ty, value, &global.name, 0)
                    .map_err(|message| {
                        vec![Diagnostic::error_code(
                            Some(project.modules[global.module].source.clone()),
                            global.span,
                            "E_HOT_SCHEMA_INCOMPATIBLE",
                            message,
                        )]
                    })?;
                globals.insert(global.key.clone(), migrated);
                preserved_keys.insert(global.key.clone());
            }
            dropped = migration.dropped;
        }
        for global in project.globals_in_initialization_order() {
            globals.entry(global.key.clone()).or_insert_with(|| default_value(&global.ty));
        }

        let old_policy = match policy {
            ReloadPolicy::Keep => None,
            ReloadPolicy::Source(next) => Some(std::mem::replace(&mut self.allowed_modules, next)),
        };
        #[cfg(not(target_arch = "wasm32"))]
        if crate::ir::TYPED_ASYNC_ENABLED {
            self.clear_unclaimed_timer();
            self.local_deadline = None;
            self.deadline_root = None;
        }
        let old_project = self.project.replace(project.clone());
        let old_globals = std::mem::replace(&mut self.globals, globals);
        let old_rng = self.rng_state;
        #[cfg(target_arch = "wasm32")]
        let old_coroutines = std::mem::take(&mut self.coroutines);
        let previous_phase = self.publication_phase;
        self.publication_phase = if preserve_hot && old_project.is_some() {
            PublicationPhase::HotInitialization
        } else {
            PublicationPhase::ColdInitialization
        };

        for global in project.globals_in_initialization_order() {
            if preserved_keys.contains(&global.key) {
                continue;
            }
            let Some(init) = &global.init else {
                continue;
            };
            let mut scopes = Vec::new();
            match self.eval(global.module, &mut scopes, init) {
                Ok(value) => {
                    self.globals.insert(global.key.clone(), value);
                }
                Err(mut err) => {
                    if self.globals.get(&global.key).is_some() {
                        err.message = format!(
                            "failed to initialize global `{}`: {}",
                            global.name, err.message
                        );
                    }
                    let diag = err.diagnostic(project.as_ref());
                    self.project = old_project;
                    self.globals = old_globals;
                    if let Some(previous) = old_policy {
                        self.allowed_modules = previous;
                    }
                    self.rng_state = old_rng;
                    self.publication_phase = previous_phase;
                    #[cfg(target_arch = "wasm32")]
                    { self.coroutines = old_coroutines; }
                    return Err(vec![diag]);
                }
            }
        }
        self.publication_phase = previous_phase;
        self.reload_count += u64::from(old_project.is_some());
        for name in dropped {
            eprintln!("[wang] hot-swap: dropped field {}", name);
        }
        Ok(())
    }

    pub fn run(&mut self) -> Result<i32, Vec<Diagnostic>> {
        if let Some(sink) = &self.analysis {
            sink.set_heap(crate::value::heap_live_count());
        }
        #[cfg(not(target_arch = "wasm32"))]
        let result = self.run_invocation();
        #[cfg(target_arch = "wasm32")]
        let result = self.run_inner();
        if let Some(sink) = &self.analysis {
            let elapsed_ms = self
                .profiler
                .as_ref()
                .map(|profiler| profiler.elapsed().as_secs_f64() * 1000.0)
                .unwrap_or(0.0);
            match &result {
                Ok(code) => sink.finish(
                    "exited",
                    Some(*code as i64),
                    None,
                    None,
                    elapsed_ms,
                    self.profiler
                        .as_ref()
                        .map(|profiler| profiler.report())
                        .unwrap_or_default(),
                ),
                Err(diags) => sink.finish(
                    "error",
                    None,
                    diags.first().map(|diag| diag.message.clone()),
                    Some(crate::source::render_diagnostics(diags)),
                    elapsed_ms,
                    self.profiler
                        .as_ref()
                        .map(|profiler| profiler.report())
                        .unwrap_or_default(),
                ),
            }
        }
        result
    }

    // Decide on the checked graph *before* an ordinary launch at the
    // beginning of an unsupported driver can publish anything. Only the
    // direct int32-child consumer (one or two sites) has joint proof.
    // Legacy resumables and programs with no installed owner keep their
    // own gates; this never authorizes new source or crosses schedulers.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn check_owned_graph(&self, p: &CheckedProject) -> Result<(), Vec<Diagnostic>> {
        if self.root_owner.is_none() || !crate::ir::TYPED_ASYNC_ENABLED {
            return Ok(());
        }
        if !p.async_scopes.is_empty()
            || p.async_select_scope.is_some()
            || p.async_scheduled.is_some()
            || p.async_drain.is_some()
            || p.async_failure.is_some()
            || p.async_ancestor.is_some()
            || !p.async_timer_observers.is_empty()
            || p.async_local_deadline.is_some()
            || p.resumable_tasks.values().any(|plan| {
                plan.unit_await.is_some()
                    || (plan.child_start.is_some()
                        && (self.in_http_request() || !matches!(plan.sites.len(), 1 | 2)))
            })
        {
            return Err(vec![Diagnostic::error_code(
                None, Span::default(), "E_VM_ROOT_ROLE",
                "typed role not proven for this root invocation",
            )]);
        }
        Ok(())
    }

    // Private trial for host entry only. Depth alone is insufficient:
    // a detached worker and a callback from a cold initializer can be at 0.
    #[cfg(not(target_arch = "wasm32"))]
    fn entry_budget(&self, site: EntrySite) -> Option<std::time::Duration> {
        if site != EntrySite::Host || self.in_worker || self.root_owner.is_some()
            || self.call_depth != 0 || self.publication_phase != PublicationPhase::Idle
        {
            return None;
        }
        self.trial_budget()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn trial_budget(&self) -> Option<std::time::Duration> {
        let budget = (option_env!("WANG_VM_ROOT_QUIESCENCE") == Some("1"))
            .then_some(std::time::Duration::from_secs(5));
        #[cfg(test)]
        let budget = self.root_budget.or(budget);
        budget
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn run_invocation(&mut self) -> Result<i32, Vec<Diagnostic>> {
        self.check_root_reuse()?;
        let Some(budget) = self.entry_budget(EntrySite::Host) else { return self.run_inner() };
        // The internal reload sentinel is consumed by run_inner, not here.
        self.with_root(budget, Self::run_inner)
    }

    #[cfg(all(test, not(target_arch = "wasm32")))]
    pub(crate) fn probe_host_scope<T>(
        &mut self,
        run: impl FnOnce(&mut Self) -> Result<T, Vec<Diagnostic>>,
    ) -> Result<T, Vec<Diagnostic>> {
        self.check_root_reuse()?;
        let budget = self.entry_budget(EntrySite::Host).expect("trial host entry");
        let result = self.with_root(budget, run);
        if let Some(request) = &self.failed_request {
            let outer = self.failed_root.as_ref().expect("enclosing owner retained");
            assert!(!Arc::ptr_eq(&request.owner, outer));
            assert_eq!(request.owner.close_deadline(), Some(request.until));
            assert_eq!(outer.close_deadline(), Some(request.until));
        }
        result
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn with_owner<T>(
        &mut self,
        owner: Arc<crate::scheduler::RootInvocation>,
        run: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let previous = self.root_owner.replace(owner);
        let lease = RootLease { vm: self, previous };
        run(&mut *lease.vm)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn with_root<T>(
        &mut self,
        budget: std::time::Duration,
        run: impl FnOnce(&mut Self) -> Result<T, Vec<Diagnostic>>,
    ) -> Result<T, Vec<Diagnostic>> {
        let owner = Arc::new(crate::scheduler::RootInvocation::default());
        let mut result = self.with_owner(owner.clone(), run);
        let mut carried = None;
        if let Some(request) = &mut self.failed_request {
            if let Some(original) = request.diagnostics.take() {
                // Http.Serve propagated a stop signal, not a new primary error.
                result = Err(original);
                carried = Some(request.until);
            }
        }
        if let Err(diagnostics) = &mut result {
            let until = carried.unwrap_or_else(|| std::time::Instant::now() + budget);
            let drained = owner.close_and_wait(until, self.scheduler.as_deref());
            self.failed_root = Some(owner);
            if !drained {
                diagnostics.push(Diagnostic::error_plain(
                    "root cleanup timed out; owned work has not retired",
                ));
            } else if let Err(more) = self.check_root_reuse() {
                diagnostics.extend(more);
            }
        }
        result
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn check_root_reuse(&mut self) -> Result<(), Vec<Diagnostic>> {
        if self.failed_root.is_none() && self.failed_request.is_none() {
            return Ok(());
        }
        if self.failed_request.as_ref().is_some_and(|r| r.diagnostics.is_some() || !r.owner.is_quiet())
            || self.failed_root.as_ref().is_some_and(|owner| !owner.is_quiet())
            || self.scheduler.as_ref().is_some_and(|s| !s.reusable_after_failure())
        {
            return Err(vec![Diagnostic::error_plain(
                "VM reuse refused: previous root failure has unretired work or unverified services",
            )]);
        }
        self.failed_request = None;
        self.failed_root = None;
        Ok(())
    }

    // A checked library is a valid hosted project, not necessarily a runnable
    // application. Resolve without touching the host or installing a generation.
    fn run_entry(project: &CheckedProject) -> Result<&FnDef, Diagnostic> {
        let file = || project.modules.get(project.entry).map(|m| m.source.clone());
        let key = project.main_key().ok_or_else(|| {
            Diagnostic::error(file(), Span::default(), "no `fn main()` found in the entry module")
        })?;
        let entry = project.functions.get(&key).ok_or_else(|| {
            Diagnostic::error_plain("internal error: main function is missing")
        })?;
        match entry.params.as_slice() {
            [] => Ok(entry),
            [(_, Type::Array(element))] if **element == Type::Str => Ok(entry),
            _ => Err(Diagnostic::error(
                file(),
                entry.span,
                "`main` must take zero parameters or one `[string]` parameter",
            )),
        }
    }

    fn run_inner(&mut self) -> Result<i32, Vec<Diagnostic>> {
        loop {
            let Some(project) = self.project.clone() else {
                return Err(vec![Diagnostic::error_plain("no program loaded")]);
            };
            let f = Self::run_entry(&project).map_err(|error| vec![error])?;
            #[cfg(not(target_arch = "wasm32"))]
            self.check_owned_graph(&project)?;
            let args = if f.params.is_empty() {
                Vec::new()
            } else {
                let args = self.host.args();
                vec![Value::array(
                    args.into_iter().map(Value::str).collect::<Vec<_>>(),
                )]
            };
            let (module, name) = (f.module, f.name.clone());
            let previous_phase = self.publication_phase;
            self.publication_phase = PublicationPhase::RestartableMain;
            let outcome = self.call_function(module, &name, args, Span::default());
            self.publication_phase = previous_phase;
            match outcome {
                Ok(Value::Int(code)) => {
                    self.join_coroutines();
                    return Ok(code as i32);
                }
                Ok(Value::UInt(code)) => {
                    self.join_coroutines();
                    return Ok(code as i32);
                }
                Ok(_) => {
                    self.join_coroutines();
                    return Ok(0);
                }
                Err(err) if err.reload => {
                    // A watcher published a new program at a safe point.
                    // `main` restarts below against the swapped-in project.
                    continue;
                }
                Err(err) => {
                    // Keep the exact primary error before requesting cancellation.
                    #[cfg(not(target_arch = "wasm32"))]
                    if self.root_owner.is_some() {
                        return Err(vec![err.diagnostic(&project)]);
                    }
                    self.join_coroutines();
                    return Err(vec![err.diagnostic(&project)]);
                }
            }
        }
    }

    pub fn run_function(
        &mut self,
        module: usize,
        name: &str,
        args: Vec<Value>,
    ) -> Result<Value, Vec<Diagnostic>> {
        self.run_named(EntrySite::Host, module, name, args)
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn in_http_request(&self) -> bool {
        self.root_owner.as_ref().is_some_and(|owner| owner.is_request())
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn run_http_callback(
        &mut self,
        module: usize,
        handler: &str,
        request: String,
    ) -> HttpCallbackResult {
        use HttpCallbackResult::{Respond, Stop};
        if self.failed_request.is_some() {
            return Stop;
        }
        let run = |vm: &mut Self| {
            vm.run_named(EntrySite::HttpCallback, module, handler, vec![Value::str(request)])
        };
        // Only an active, non-worker host invocation can suspend its owner.
        // Worker and initialization entry, and nested servers, are not
        // supported request-isolation contexts in this trial.
        let Some(budget) = self.trial_budget().filter(|_| {
            self.root_owner.is_some() && !self.in_worker && !self.in_http_request()
                && matches!(self.publication_phase, PublicationPhase::Idle | PublicationPhase::RestartableMain)
        }) else {
            return Respond(run(self));
        };
        let request = Arc::new(crate::scheduler::RootInvocation::request());
        match self.with_owner(request.clone(), run) {
            Ok(value) => {
                request.finish_request();
                Respond(Ok(value))
            }
            Err(mut diagnostics) => {
                let until = std::time::Instant::now() + budget;
                if request.close_and_wait(until, self.scheduler.as_deref()) {
                    return Respond(Err(diagnostics));
                }
                diagnostics.push(Diagnostic::error_plain(
                    "HTTP request cleanup timed out; stopping server before another request",
                ));
                self.failed_request = Some(FailedRequest {
                    owner: request,
                    until,
                    diagnostics: Some(diagnostics),
                });
                Stop
            }
        }
    }

    fn run_named(
        &mut self,
        _site: EntrySite,
        module: usize,
        name: &str,
        args: Vec<Value>,
    ) -> Result<Value, Vec<Diagnostic>> {
        #[cfg(not(target_arch = "wasm32"))]
        self.check_root_reuse()?;
        let Some(project) = self.project.clone() else {
            return Err(vec![Diagnostic::error_plain("no program loaded")]);
        };
        if args.iter().any(|value| matches!(value, Value::PayloadEnum(..)))
            || project.functions.get(&format!("m{module}::{name}")).is_some_and(FnDef::has_payload_signature)
        {
            return Err(vec![Diagnostic::error_plain("named payload enum signatures require a checked Wang source call")]);
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.root_owner.is_some() {
                self.check_owned_graph(&project)?;
                // Inherited worker or nested call. Only the installer of
                // the current owner may drain it or close its admission.
                return self.call_function(module, name, args, Span::default())
                    .map_err(|err| vec![err.diagnostic(&project)]);
            }
            if let Some(budget) = self.entry_budget(_site) {
                return self.with_root(budget, |vm| {
                    vm.check_owned_graph(&project)?;
                    let value = vm.call_function(module, name, args, Span::default())
                        .map_err(|err| vec![err.diagnostic(&project)])?;
                    vm.join_coroutines();
                    Ok(value)
                });
            }
        }
        // Disabled trial, initialization, detached workers and Wasm retain
        // their original return and drain rules.
        match self.call_function(module, name, args, Span::default()) {
            Ok(value) => {
                self.join_coroutines();
                Ok(value)
            }
            Err(err) => {
                self.join_coroutines();
                Err(vec![err.diagnostic(&project)])
            }
        }
    }

    fn join_coroutines(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self.in_worker {
                return;
            }
            if let Some(scheduler) = &self.scheduler {
                scheduler.wait();
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            self.drain_coroutines();
        }
    }

    /// Run deferred WebAssembly `go` tasks on the only available thread.
    /// `time.sleep_ms` and `thread.yield_now()` call this at cooperative
    /// yield points; `run`/`run_function` also drain at exit.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn drain_coroutines(&mut self) {
        if self.coroutine_running {
            return;
        }
        self.coroutine_running = true;
        while let Some(task) = self.coroutines.pop_front() {
            let previous_task = self.current_task;
            self.current_task = task.task_id;
            let previous_fallible = self.fallible_task;
            self.fallible_task = task.fallible;
            let previous_cancel = self.cancel_flag.clone();
            self.cancel_flag = task.cancel.clone();
            if let Err(diagnostics) = self.run_function(task.module, &task.name, task.args) {
                let cancelled = task
                    .cancel
                    .as_ref()
                    .is_some_and(|flag| flag.is_cancelled());
                if !cancelled {
                    for diagnostic in diagnostics {
                        if diagnostic.code.as_deref() == Some("E_TASK_PANIC") { continue; }
                        let line = format!(
                            "[wang] coroutine `{}` failed: {}\n",
                            task.name, diagnostic.message
                        );
                        self.host().eprint(&line);
                    }
                }
            }
            self.cancel_flag = previous_cancel;
            self.current_task = previous_task;
            self.fallible_task = previous_fallible;
            if let Some(id) = task.task_id {
                crate::builtins::task_finish(id);
            }
        }
        self.coroutine_running = false;
    }

    pub(crate) fn call_function(
        &mut self,
        module: usize,
        name: &str,
        args: Vec<Value>,
        call_span: Span,
    ) -> Result<Value, RuntimeError> {
        self.invoke_function(module, name, args, call_span, false, None)
    }

    fn invoke_function(
        &mut self,
        module: usize,
        name: &str,
        args: Vec<Value>,
        call_span: Span,
        checked_direct_call: bool,
        direct_site: Option<ExprId>,
    ) -> Result<Value, RuntimeError> {
        let key = format!("m{}::{}", module, name);
        let project = self.project.clone();
        #[cfg(not(target_arch = "wasm32"))]
        if crate::ir::TYPED_ASYNC_ENABLED {
            let drain = project.as_ref().and_then(|p| p.async_drain_for(&key));
            if self.drain_permit.is_some() || drain.is_some() {
                let valid = self.in_worker && self.drain_permit.as_mut().zip(drain)
                    .is_some_and(|(permit, proof)| project.as_deref().is_some_and(|p| permit.belongs_to(p))
                        && permit.enter(proof, &key, self.current_task, &args));
                if !valid {
                    return Err(RuntimeError::new(module, call_span, "missing checked nested drain entry"));
                }
            }
            if let Some(p) = project.as_deref() {
                self.enter_failure_job(p, &key, &args, module, call_span)?;
                self.enter_ancestor_job(p, &key, &args, module, call_span)?;
                self.enter_select_parent(p, &key, &args, module, call_span)?;
                self.enter_scheduled_parent(p, &key, &args, module, call_span)?;
                self.enter_deadline_parent(p, &key, &args, module, call_span)?;
            }
            let scope = project.as_ref().and_then(|p| p.async_scope_parent(&key));
            match (&mut self.scope_permit, scope) {
                (Some(permit), Some(proof)) if !permit.entered && self.in_worker
                    && self.current_task == Some(permit.parent)
                    && permit.site.matches(proof)
                    && args.len() == 3 + usize::from(proof.owner_slot().is_some())
                    && ScopePermit::handles(&args, proof.parent_slots()) == Some(permit.handles)
                    && permit.matches_owner(proof.owner_slot().and_then(|i| args.get(i))) =>
                {
                    permit.entered = true;
                }
                (None, None) => {}
                _ => return Err(RuntimeError::new(module, call_span, "missing checked scoped parent entry")),
            }
        }
        // Only a checked edge from main may enter a scoped launch driver.
        // A host name, callback or unrelated checked ABI is not that edge.
        if crate::ir::TYPED_ASYNC_ENABLED && project.as_ref().is_some_and(|p| {
            p.is_async_driver(&key)
                && !direct_site.is_some_and(|id| p.is_async_driver_call(id, module, name))
        }) {
            return Err(RuntimeError::new(module, call_span, "async driver requires a checked direct call from main"));
        }
        let f = project.as_ref().and_then(|p| p.functions.get(&key)).ok_or_else(|| {
            RuntimeError::new(module, call_span, format!("unknown function `{}`", name))
        })?;
        self.invoke_resolved_function(f, module, args, call_span, checked_direct_call)
    }

    fn invoke_resolved_function(
        &mut self,
        f: &FnDef,
        module: usize,
        args: Vec<Value>,
        call_span: Span,
        checked_direct_call: bool,
    ) -> Result<Value, RuntimeError> {
        if f.is_async && self.project.as_ref().is_some_and(|project| {
            project.is_async_producer(&f.key)
                || project.continuation(&f.key).is_some_and(|plan| {
                    plan.child_start.is_some() || plan.unit_await.is_some()
                })
        }) {
            return Err(RuntimeError::new(module, call_span, "checked async worker requires a queued direct call"));
        }
        if self.project.as_ref().and_then(|p| p.continuation(&f.key))
            .is_some_and(|plan| plan.deadline_start.is_some())
        {
            return Err(RuntimeError::new(module, call_span, "locally produced deadline worker is continuation-only"));
        }
        if f.is_specialization_template() || (f.generic_instance.is_some() && !checked_direct_call) {
            return Err(RuntimeError::new(module, call_span,
                "specialized generic functions require a direct checked call"));
        }
        if !checked_direct_call && f.has_payload_signature() {
            return Err(RuntimeError::new(module, call_span,
                "named payload enum signatures require a checked Wang source call"));
        }
        if !f.take_params.is_empty() && !checked_direct_call {
            return Err(RuntimeError::new(module, call_span,
                "host or indirect calls cannot invoke a function with take parameters"));
        }
        if !f.mutable_params.is_empty() && !checked_direct_call {
            return Err(RuntimeError::new(module, call_span,
                "host or indirect calls cannot invoke a function with var parameters"));
        }
        if !checked_direct_call && std::iter::once(&f.ret).chain(f.params.iter().map(|(_, ty)| ty))
            .any(|ty| ty.direct_inline_sum().is_some_and(|layout| layout.owns_rc()))
        {
            return Err(RuntimeError::new(module, call_span,
                "Option<rc<int64>> requires a direct checked Wang call"));
        }
        if f.is_extern {
            if f.dll.is_some() {
                return crate::ffi::call_dll(f, &args, call_span);
            }
            // The declaration span is in the target module even for an imported call.
            self.require_committed_effect(PublicationEffect::HostCallback(&f.name), module, f.span)?;
            return self
                .host
                .call_extern(&f.name, &args)
                .map_err(|e| RuntimeError::new(module, call_span, e));
        }
        if f.body.is_none() {
            return Err(RuntimeError::new(
                module,
                call_span,
                format!("function `{}` has no body", f.name),
            ));
        }
        self.with_named_call(f, module, call_span, |vm| vm.invoke(f, args, None))
    }

    fn with_named_call<T>(
        &mut self,
        f: &FnDef,
        module: usize,
        call_span: Span,
        invoke: impl FnOnce(&mut Self) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        if self.call_depth >= MAX_CALL_DEPTH {
            return Err(RuntimeError::new(
                module,
                call_span,
                "maximum call depth exceeded (possible infinite recursion)",
            ));
        }
        self.call_depth += 1;
        let result = invoke(self);
        self.call_depth -= 1;
        match result {
            Ok(value) => Ok(value),
            Err(mut err) => {
                err.trace.push(TraceFrame {
                    function: f.name.clone(),
                    module,
                    span: call_span,
                });
                Err(err)
            }
        }
    }

    fn call_method(
        &mut self,
        key: &str,
        receiver: Value,
        args: Vec<Value>,
        call_span: Span,
    ) -> Result<Value, RuntimeError> {
        let project = self.project.clone();
        let f = project.as_ref().and_then(|p| p.functions.get(key)).ok_or_else(|| {
                RuntimeError::new(0, call_span, format!("unknown method `{}`", key))
            })?;
        if f.is_specialization_template() {
            return Err(RuntimeError::new(f.module, call_span,
                "specialized generic methods require a direct checked call"));
        }
        self.with_named_call(f, f.module, call_span, |vm| vm.invoke(f, args, Some(receiver)))
    }

    fn invoke(
        &mut self,
        f: &FnDef,
        args: Vec<Value>,
        receiver: Option<Value>,
    ) -> Result<Value, RuntimeError> {
        let program = if receiver.is_none() {
            self.eligible_register_program(f, &args)
        } else {
            None
        };
        let body = executable_body(self.project.as_deref().expect("loaded project"), f)
            .map_err(|e| RuntimeError::new(f.module, e.span, e.to_string()))?
            .ok_or_else(|| RuntimeError::new(f.module, f.span, "function has no body"))?;
        let tier = if program.is_some() {
            InvocationTier::Register
        } else {
            InvocationTier::Structured
        };
        let flow = self.observe_invocation(f, tier, |vm| match program {
            Some(program) => vm.invoke_register(f.module, program, &args).map(Flow::Return),
            None => vm.invoke_structured(f, args, receiver, body),
        })?;
        Ok(match flow {
            Flow::Return(v) => v,
            Flow::Normal => Value::Void,
            Flow::Jump(_) => {
                return Err(RuntimeError::new(
                    f.module,
                    f.span,
                    "`break`/`continue` escaped a function body",
                ))
            }
        })
    }

    fn observe_invocation<T>(
        &mut self,
        f: &FnDef,
        tier: InvocationTier,
        run: impl FnOnce(&mut Self) -> Result<T, RuntimeError>,
    ) -> Result<T, RuntimeError> {
        let analysis = self.analysis.clone();
        if let Some(sink) = &analysis {
            sink.enter(&f.key);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let profiling = self.profiler.is_some()
            || (self.in_worker && crate::profiler::global_active());
        #[cfg(target_arch = "wasm32")]
        let profiling = self.profiler.is_some();
        let profile = profiling.then(|| (f.key.clone(), std::time::Instant::now()));
        if crate::profiler::otel_enabled() {
            let otel = crate::profiler::otel_global();
            otel.counter_inc("wang.invocations", 1, Vec::new());
        }
        if let Some(sink) = &analysis {
            match tier {
                InvocationTier::Structured => {}
                InvocationTier::Register => sink.register_call(),
                InvocationTier::DirectRegisterLeaf => {
                    sink.register_call();
                    sink.direct_register_leaf_call();
                }
            }
        }
        let result = run(self);
        if let Some((key, started)) = profile {
            let elapsed = started.elapsed();
            if let Some(profiler) = self.profiler.as_mut() {
                profiler.record(&key, elapsed);
            } else if let Some(shared) = crate::profiler::global() {
                Profiler::record_shared(&shared, &self.profiler_tag, &key, elapsed);
            }
        }
        if let Some(sink) = &analysis {
            sink.exit();
            if sink.calls() % 128 == 0 {
                sink.set_heap(crate::value::heap_live_count());
            }
        }
        result
    }

    fn invoke_structured(
        &mut self,
        f: &FnDef,
        mut args: Vec<Value>,
        receiver: Option<Value>,
        body: &Body,
    ) -> Result<Flow, RuntimeError> {
        let mut scopes = vec![HashMap::new()];
        if let Some(receiver) = receiver {
            scopes[0].insert("self".to_string(), receiver);
        }
        for (index, (name, ty)) in f.params.iter().enumerate() {
            let value = match args.get_mut(index) {
                // The evaluated optional already owns its reference. Move that
                // owner into the parameter scope instead of keeping a redundant
                // strong reference in the caller's argument vector.
                Some(slot) if f.take_params.binary_search(&index).is_ok()
                    || ty.direct_inline_sum().is_some_and(|layout| layout.owns_rc()) =>
                    std::mem::replace(slot, Value::Void),
                Some(slot) => slot.clone(),
                None => Value::Void,
            };
            scopes[0].insert(name.clone(), value);
        }
        let parent = self.packed_local_words.enter();
        let outcome = self.exec_block(f.module, &mut scopes, body, false);
        #[cfg(not(target_arch = "wasm32"))]
        if self.call_depth == 1 {
            if crate::ir::TYPED_ASYNC_ENABLED {
                self.clear_unclaimed_timer();
                self.local_deadline = None;
                self.finish_deadline_scope(&f.key, outcome.is_err());
            }
            drop(self.select_root.take());
            if let Some(root) = self.drain_root.take() {
                root.finish(outcome.is_ok());
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.call_depth == 2 {
            // Close only outstanding private waits before main drains workers.
            drop(self.failure_root.take());
            drop(self.ancestor_driver.take());
        }
        self.packed_local_words.leave(parent);
        outcome
    }

    fn observe_statement(&mut self) {
        if let Some(sink) = &self.analysis {
            self.analysis_stmts = self.analysis_stmts.wrapping_add(1);
            if self.analysis_stmts % 16 == 0 {
                sink.set_heap(crate::value::heap_live_count());
            }
        }
    }

    fn exec_block(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        block: &Body,
        push_scope: bool,
    ) -> Result<Flow, RuntimeError> {
        if push_scope {
            scopes.push(HashMap::new());
        }
        let result = (|| {
            for instruction in block.executable_prefix() {
                self.check_cancelled(module, block.span)?;
                match self.exec_stmt(module, scopes, instruction)? {
                    Flow::Normal => {}
                    flow => return Ok(flow),
                }
                self.observe_statement();
            }
            Ok(Flow::Normal)
        })();
        if push_scope {
            scopes.pop();
        }
        result
    }

    fn exec_stmt(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        instruction: &Instruction,
    ) -> Result<Flow, RuntimeError> {
        if let Some(candidate) = self.take_pending_reload() {
            let source_watch = matches!(&candidate.policy, ReloadPolicy::Source(_));
            let installation = match Self::run_entry(&candidate.program) {
                Ok(_) => self.load_with_policy(candidate.program, true, candidate.policy),
                Err(mut diagnostic) => {
                    diagnostic.code = Some("E_HOT_RELOAD_ENTRY".into());
                    Err(vec![diagnostic])
                }
            };
            match installation {
                Ok(()) => {
                    if let Some(notice) = candidate.commit_notice {
                        self.host.eprint(&format!("{notice}\n"));
                    }
                    return Err(RuntimeError::hot_reload());
                }
                Err(diagnostics) => {
                    let message = diagnostics
                        .first()
                        .map(|diag| {
                            let mut summary = match (&diag.code, source_watch) {
                                (Some(code), true) => format!("{code}: {}", diag.message),
                                _ => diag.message.clone(),
                            };
                            if let (Some("E_HOT_SCHEMA_INCOMPATIBLE"), Some(file), Some(span)) =
                                (diag.code.as_deref(), diag.file.as_ref(), diag.span)
                            {
                                let (line, column) = file.line_col(span.start);
                                let path = file.display_path().replace(char::is_control, "?");
                                summary.push_str(&format!(" ({path}:{line}:{column})"));
                            }
                            summary
                        })
                        .unwrap_or_else(|| "hot reload failed".to_string());
                    self.host.eprint(&format!(
                        "[wang] hot-swap rejected: {}; old module kept serving\n",
                        message
                    ));
                    // A rejected candidate does not change the installed
                    // program, policy, or live hot state.
                }
            }
        }
        let span = instruction.span;
        match &instruction.op {
            Statement::Bind { name, init } => {
                let project = self.project.as_deref()
                    .ok_or_else(|| RuntimeError::new(module, init.span, "missing checked binding project"))?;
                if let Some(plan) = crate::ir::packed_record_init(project, init)
                    .map_err(|e| RuntimeError::new(module, init.span, e))?
                {
                    self.packed_local_words.reserve(init.id, plan.layout)
                        .ok_or_else(|| RuntimeError::new(module, init.span, "invalid packed local frame"))?;
                    for (index, item) in plan.items.iter().enumerate() {
                        let Value::Record(value) = self.eval(module, scopes, item)? else {
                            return Err(RuntimeError::new(module, item.span, "invalid packed local record"));
                        };
                        self.packed_local_words.write(init.id, plan.layout, index as i64, value)
                            .ok_or_else(|| RuntimeError::new(module, item.span, "invalid packed local initializer row"))?;
                    }
                    return Ok(Flow::Normal);
                }
                let value = self.eval(module, scopes, init)?;
                scopes
                    .last_mut()
                    .expect("scope stack is never empty")
                    .insert(name.clone(), value);
                Ok(Flow::Normal)
            }
            Statement::PropagateResult { success, operand, plan } => {
                use crate::ir::ResultSuccess;
                use crate::types::InlineVariant;
                use crate::value::InlineSumValue;

                let raw = self.eval(module, scopes, operand)?;
                let Value::InlineSum(sum) = raw else {
                    return Err(RuntimeError::new(module, operand.span, "missing checked Result payload"));
                };
                if sum.layout() != plan.input() {
                    return Err(RuntimeError::new(module, operand.span, "mismatched checked Result layout"));
                }
                let payload = sum.payload().expect("checked Result arms carry a scalar");
                let variant = sum.variant();
                if let (InlineVariant::Ok, ResultSuccess::Bind(name)) = (variant, success) {
                    scopes.last_mut().expect("scope stack is never empty")
                        .insert(name.clone(), payload);
                    return Ok(Flow::Normal);
                }
                let returned = InlineSumValue::new(plan.output(), variant, Some(&payload))
                    .expect("checked Result return has compatible payload codecs");
                Ok(Flow::Return(Value::InlineSum(returned)))
            }
            Statement::Assign(store) => {
                let value = match store.value_plan() {
                    StoreValue::Set(rhs) => self.eval(module, scopes, rhs)?,
                    StoreValue::Compound { read, operator, rhs } => {
                        let left = self.eval(module, scopes, read)?;
                        let right = self.eval(module, scopes, rhs)?;
                        self.binary_values(module, span, operator, left, right, &store.ty)?
                    }
                };
                self.write_place(module, scopes, store.destination(), store.target.span, value)?;
                Ok(Flow::Normal)
            }
            Statement::Evaluate(e) => {
                self.eval(module, scopes, e)?;
                Ok(Flow::Normal)
            }
            Statement::Spawn(call) => {
                self.spawn_coroutine(module, scopes, call, span)?;
                Ok(Flow::Normal)
            }
            Statement::Branch { condition, if_true, if_false } => {
                let value = self.eval(module, scopes, condition)?;
                if cond_truthy(&value, module, condition.span)? {
                    self.exec_block(module, scopes, if_true, true)
                } else if let Some(if_false) = if_false {
                    self.exec_block(module, scopes, if_false, true)
                } else {
                    Ok(Flow::Normal)
                }
            }
            Statement::While { id, condition, body } => {
                loop {
                    self.check_cancelled(module, condition.span)?;
                    let value = self.eval(module, scopes, condition)?;
                    if !cond_truthy(&value, module, condition.span)? {
                        break;
                    }
                    match self.exec_block(module, scopes, body, true)? {
                        Flow::Normal => {}
                        Flow::Jump(Jump::Continue(target)) if target == *id => {}
                        Flow::Jump(Jump::Break(target)) if target == *id => break,
                        flow => return Ok(flow),
                    }
                }
                Ok(Flow::Normal)
            }
            Statement::Range { id, binding, bounds, body } => {
                let start = self.eval(module, scopes, &bounds.start)?;
                let end = self.eval(module, scopes, &bounds.end)?;
                let mut index = start.as_i64().ok_or_else(|| {
                    RuntimeError::new(module, bounds.start.span, "range start is not an integer")
                })?;
                let end = end.as_i64().ok_or_else(|| {
                    RuntimeError::new(module, bounds.end.span, "range end is not an integer")
                })?;
                while bounds.less_than(index, end) {
                    self.check_cancelled(module, span)?;
                    scopes.push(HashMap::from([(
                        binding.clone(),
                        int_value(index, &bounds.integer.ty()),
                    )]));
                    let flow = self.exec_block(module, scopes, body, true);
                    scopes.pop();
                    match flow? {
                        Flow::Normal => {}
                        Flow::Jump(Jump::Continue(target)) if target == *id => {}
                        Flow::Jump(Jump::Break(target)) if target == *id => break,
                        flow => return Ok(flow),
                    }
                    index = index.wrapping_add(1);
                }
                Ok(Flow::Normal)
            }
            Statement::Jump(jump) => Ok(Flow::Jump(*jump)),
            Statement::Return(value) => {
                let value = match value {
                    Some(e) => {
                        use crate::ir::ConstantScalar;
                        let checked = self.project.as_ref().and_then(|p| p.const_eval_return(e.id));
                        match checked {
                            Some(ConstantScalar::Bool(v)) => Value::Bool(v),
                            Some(ConstantScalar::Integer { width, bits }) => int_value(bits, &width.ty()),
                            None => self.eval(module, scopes, e)?,
                        }
                    }
                    None => Value::Void,
                };
                Ok(Flow::Return(value))
            }
            Statement::Scope(block) => self.exec_block(module, scopes, block, true),
        }
    }

    fn spawn_coroutine(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        call: &Expr,
        span: Span,
    ) -> Result<(), RuntimeError> {
        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        #[cfg(not(target_arch = "wasm32"))]
        if self.in_http_request() {
            // Includes inherited request workers. Do not let untracked
            // work escape a request or change detached semantics elsewhere.
            return Err(RuntimeError::new(module, span,
                "detached work is unsupported in an isolated HTTP request"));
        }
        let resolution = self.resolution(call.id);
        let plan = Call::lower(call, &resolution).ok_or_else(|| {
            RuntimeError::new(module, span, "`wang func` expects a checked function call")
        })?;
        let (target_module, name) = plan
            .detached_target()
            .map_err(|e| RuntimeError::new(module, span, e.message()))?;
        let name = name.to_string();
        let mut values = Vec::with_capacity(plan.arguments().len());
        for arg in plan.operands() {
            let value = self.eval(module, scopes, arg)?;
            let value = SendValue::from_value(&value)
                .map_err(|e| RuntimeError::new(module, arg.span, e))?;
            values.push(value);
        }
        #[cfg(target_arch = "wasm32")]
        {
            let args = values.into_iter().map(SendValue::into_value).collect();
            self.coroutines.push_back(WebCoroutine {
                module: target_module,
                name,
                args,
                task_id: None,
                cancel: None,
                fallible: false,
            });
            Ok(())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(program) = self.project.clone() else {
                return Err(RuntimeError::new(module, span, "no program loaded"));
            };
            let scheduler = match &self.scheduler {
                Some(scheduler) => scheduler.clone(),
                None => {
                    let parallelism = std::thread::available_parallelism()
                        .map(|n| n.get())
                        .unwrap_or(1);
                    let scheduler = crate::scheduler::Scheduler::new(parallelism, self.fs_grants.clone());
                    self.scheduler = Some(scheduler.clone());
                    scheduler
                }
            };
            scheduler.submit(program, target_module, name, values);
            Ok(())
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn ensure_scheduler(&mut self) -> Arc<crate::scheduler::Scheduler> {
        self.scheduler.get_or_insert_with(|| {
            let parallelism = std::thread::available_parallelism().map_or(1, |n| n.get());
            crate::scheduler::Scheduler::new(parallelism, self.fs_grants.clone())
        }).clone()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn reserve_root_admission(
        &self,
        module: usize,
        span: Span,
    ) -> Result<Option<crate::scheduler::Admission>, RuntimeError> {
        // Before creating a task, linking a scoped child or dispatching.
        self.root_owner.as_ref().map(|owner| {
            owner.reserve().ok_or_else(|| RuntimeError::new(module, span, "root admission closed"))
        }).transpose()
    }

    // Private combined trial: only a checked main -> child-i32 consumer
    // has a typed root proof. Never submit a specialised unowned job as
    // a fallback when an invocation is installed, even before it closes.
    #[cfg(not(target_arch = "wasm32"))]
    fn require_unowned_typed_site(&self, module: usize, span: Span) -> Result<(), RuntimeError> {
        if self.root_owner.is_some() {
            return Err(RuntimeError::new(module, span, "typed role not proven for this root invocation"));
        }
        Ok(())
    }

    pub(crate) fn launch_deadline(
        &mut self,
        module: usize,
        delay: i64,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        {
            let admission = self.reserve_root_admission(module, span)?;
            let scheduler = self.ensure_scheduler();
            let task = scheduler.produce_deadline(self.current_task, delay, admission);
            Ok(crate::builtins::task_object(task))
        }
        #[cfg(not(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc")))]
        {
            let _ = delay;
            Err(RuntimeError::new(module, span, "Task.AfterMs requires the Windows x64 MSVC VM"))
        }
    }

    pub(crate) fn launch_resumable(
        &mut self,
        module: usize,
        function: Value,
        args: impl ExactSizeIterator<Item = Value>,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        self.launch_frame(module, function, args, span, None)
    }

    fn launch_frame(
        &mut self,
        module: usize,
        function: Value,
        args: impl ExactSizeIterator<Item = Value>,
        span: Span,
        direct: Option<ExprId>,
    ) -> Result<Value, RuntimeError> {
        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (function, args, direct);
            Err(RuntimeError::new(module, span, "Task.LaunchResumable is not supported by the single-threaded WebAssembly runtime"))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Value::Fn(target) = function else {
                return Err(RuntimeError::new(module, span, "expected a named resumable worker"));
            };
            let program = self.project.clone().ok_or_else(|| RuntimeError::new(module, span, "no program loaded"))?;
            let key = format!("m{}::{}", target.module, target.name);
            let plan = program.continuation(&key).ok_or_else(|| RuntimeError::new(module, span, "missing checked continuation"))?;
            if plan.slots.len() != args.len() || args.len() > crate::ir::RESUME_SLOTS {
                return Err(RuntimeError::new(module, span, "invalid resumable capture count"));
            }
            if let Some(site) = direct {
                let valid = crate::ir::TYPED_ASYNC_ENABLED
                    && cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))
                    && (plan.deadline_start.is_none() || program.async_local_deadline_for(&key)
                        .is_some_and(|d| d.worker_key() == key && (d.is_direct_start(site)
                            || d.scope().is_some_and(|s| s.child_start() == site))))
                    && match (&plan.child_start, &plan.unit_await) {
                        (Some(child), None) => program.functions.get(&key)
                            .is_some_and(|worker| child.matches(&program, worker, plan)),
                        (None, Some(unit)) => program.functions.get(&key)
                            .is_some_and(|worker| unit.matches(&program, worker, plan)),
                        _ => false,
                    }
                    && program.async_start(site).is_some_and(|start| {
                        start.target == key && start.result == crate::ir::AsyncOutput::Unit
                    });
                if !valid {
                    return Err(RuntimeError::new(module, span, "invalid checked async start"));
                }
            } else if plan.child_start.is_some() || plan.unit_await.is_some() {
                return Err(RuntimeError::new(module, span, "typed async consumer requires a direct call"));
            }
            if direct.is_some() && (plan.child_start.is_none() || self.in_worker
                || self.current_task.is_some() || self.call_depth != 1 || self.in_http_request())
            {
                self.require_unowned_typed_site(module, span)?;
            }
            let starts = plan.deadline_start.is_some() || plan.child_start.is_some();
            // Captured awaits cannot select another scheduler. A checked start
            // instead owns the producer and may initialize its first scheduler.
            let scheduler = if starts { self.ensure_scheduler() } else {
                self.scheduler.clone().ok_or_else(|| RuntimeError::new(module, span, "no scheduler for awaited Task"))?
            };
            let mut targets = std::array::from_fn(|_| None);
            let mut slots = std::array::from_fn(|_| None);
            for (index, arg) in args.enumerate() {
                if plan.slots[index] == crate::ir::ResumeSlot::Task {
                    targets[index] = Some(crate::builtins::resume_target(&arg, scheduler.identity(), module, span)?);
                }
                let captured = SendValue::from_value(&arg)
                    .map_err(|message| RuntimeError::new(module, span, message))?;
                use crate::ir::ResumeSlot;
                let valid = match (&captured, plan.slots[index]) {
                    (SendValue::Int(_) | SendValue::UInt(_) | SendValue::Float(_) | SendValue::Bool(_), ResumeSlot::Scalar)
                    | (SendValue::Arc(_), ResumeSlot::RetainedArc) => true,
                    (SendValue::Handle { name, .. }, ResumeSlot::Task) => name == "Task",
                    (SendValue::Handle { name, id }, ResumeSlot::Channel) => name == "Channel" && *id > 0,
                    _ => false,
                };
                if !valid {
                    return Err(RuntimeError::new(module, span, "invalid resumable capture"));
                }
                slots[index] = Some(captured);
            }
            if let Some((primary, alternate)) = plan.sites.iter().find_map(|site| {
                site.alternate_task.map(|alternate| (site.task_slot, alternate.slot))
            }) {
                match (&targets[primary], &targets[alternate]) {
                    (Some(a), Some(b)) if !Arc::ptr_eq(a, b) => {}
                    _ => return Err(RuntimeError::new(module, span, "alternating waits require distinct captured Task handles")),
                }
            }
            let awaited = if starts { None } else {
                Some(targets[plan.sites[0].task_slot].clone().ok_or_else(|| RuntimeError::new(module, span, "missing captured Task"))?)
            };
            let admission = self.reserve_root_admission(module, span)?;
            let drain = crate::ir::TYPED_ASYNC_ENABLED.then(|| typed_drain::NestedEdge::lookup(&program, &key)).flatten();
            let grant = match drain {
                None if crate::ir::TYPED_ASYNC_ENABLED && program.async_local_deadline_for(&key)
                    .is_some_and(|d| d.scope().is_some()) =>
                {
                    let d = program.async_local_deadline_for(&key).expect("checked local scope");
                    Some(ResumePermit::Deadline(self.deadline_child_entry(&program, d, &slots, module, span)?))
                }
                Some(edge) => self.drain_frame_entry(edge, &key, direct, &slots, module, span)?
                    .map(ResumePermit::Drain),
                None if crate::ir::TYPED_ASYNC_ENABLED && program.async_select_scope_for(&key).is_some() => {
                    let select = program.async_select_scope_for(&key).expect("checked select role");
                    Some(ResumePermit::Select(self.select_frame_entry(select, &key, direct, &slots, module, span)?))
                }
                None if crate::ir::TYPED_ASYNC_ENABLED => match program.async_ancestor_for(&key) {
                    Some(a) => Some(ResumePermit::Ancestor(
                        self.ancestor_frame_entry(a, &key, direct, &slots, module, span)?)),
                    None => None,
                },
                None => None,
            };
            let nested_leaf = drain.is_some() && grant.is_none();
            let scheduled = if crate::ir::TYPED_ASYNC_ENABLED {
                self.scheduled_frame_entry(&program, &key, direct, &slots, module, span)?
            } else { None };
            if crate::ir::TYPED_ASYNC_ENABLED {
                if let Some(observer) = program.async_timer_observer_for(&key) {
                    self.claim_timer(observer, direct, &slots[0], targets[0].as_ref(), module, span)?;
                }
            }
            let deadline = if crate::ir::TYPED_ASYNC_ENABLED && plan.deadline_start.is_some() && direct.is_some() {
                let d = program.async_local_deadline_for(&key)
                    .ok_or_else(|| RuntimeError::new(module, span, "missing checked local deadline"))?;
                if d.scope().is_some() {
                    None
                } else {
                    Some(self.local_deadline_entry(d, direct, &slots, module, span)?)
                }
            } else { None };
            let scoped_deadline = matches!(grant, Some(ResumePermit::Deadline(_)));
            let id = scheduler.admit_resume(
                program, target.module, target.name.clone(), slots, targets, self.current_task, awaited, grant,
                admission,
            );
            if scoped_deadline {
                self.deadline_registered(id);
            }
            if let Some(mut root) = deadline {
                root.active = Some(id);
                self.local_deadline = Some(root);
            }
            if let Some(permit) = scheduled {
                // Includes real capacity failure: ownership was registered and drained.
                permit.registered();
            }
            if nested_leaf {
                // Registration or a real Failed ticket precedes the announcement.
                self.drain_permit.as_mut().expect("checked leaf grant").registered(id);
            }
            Ok(crate::builtins::task_object(id))
        }
    }

    pub(crate) fn launch_task(
        &mut self,
        module: usize,
        function: Value,
        args: Vec<Value>,
        token: Option<Value>,
        scoped: bool,
        fallible: bool,
        span: Span,
    ) -> Result<Value, RuntimeError> {
        self.launch_task_at(module, function, args, token, scoped, fallible, span, None)
    }

    fn launch_task_at(
        &mut self,
        module: usize,
        function: Value,
        args: Vec<Value>,
        token: Option<Value>,
        scoped: bool,
        fallible: bool,
        span: Span,
        site: Option<ScopeSite>,
    ) -> Result<Value, RuntimeError> {
        self.require_committed_effect(PublicationEffect::Worker, module, span)?;
        let Value::Fn(target) = function else {
            return Err(RuntimeError::new(
                module,
                span,
                "`task.launch` expects a function reference",
            ));
        };
        let mut values = Vec::with_capacity(args.len());
        for value in &args {
            values.push(
                SendValue::from_value(value)
                    .map_err(|message| RuntimeError::new(module, span, message))?,
            );
        }
        let cancel = token.as_ref().and_then(crate::builtins::token_flag_value);
        let parent = if scoped { self.current_task } else { None };
        #[cfg(target_arch = "wasm32")]
        {
            let (task_id, flag) = crate::builtins::create_task_state(cancel, parent);
            let _ = (&values, site);
            self.coroutines.push_back(WebCoroutine {
                module: target.module,
                name: target.name.clone(),
                args,
                task_id: Some(task_id),
                cancel: Some(flag),
                fallible,
            });
            Ok(crate::builtins::task_object(task_id))
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let Some(program) = self.project.clone() else {
                return Err(RuntimeError::new(module, span, "no program loaded"));
            };
            if site.is_some() { self.require_unowned_typed_site(module, span)?; }
            let admission = self.reserve_root_admission(module, span)?;
            let scheduler = self.ensure_scheduler();
            let proof = if crate::ir::TYPED_ASYNC_ENABLED {
                let key = format!("m{}::{}", target.module, target.name);
                if program.async_local_deadline_for(&key).is_some_and(|d| d.scope().is_some()) {
                    return Err(RuntimeError::new(module, span, "local deadline requires its certified scoped launch"));
                }
                if program.async_scheduled_for(&key).is_some() {
                    return Err(RuntimeError::new(module, span, "scheduled callback requires a certified launch"));
                }
                program.async_scope_parent(&key)
            } else { None };
            let checked = match (site, proof) {
                (None, None) => None,
                (Some(site), Some(scope))
                    if !fallible && self.current_task.is_none() && site.matches(scope)
                        && scoped == site.token.is_none()
                        && token.is_some() == site.token.is_some()
                        && cancel.is_some() == token.is_some() =>
                {
                    let invalid = || RuntimeError::new(module, span, "invalid scoped parent captures");
                    let slots = scope.parent_slots();
                    let handles = ScopePermit::handles(&args, slots).ok_or_else(invalid)?;
                    let [_, channel, effects] = handles;
                    let owner = match scope.owner_slot() {
                        Some(i) => {
                            let Some(Value::Arc(owner)) = args.get(i) else { return Err(invalid()); };
                            Some(Arc::downgrade(owner))
                        }
                        None => None,
                    };
                    if args.len() != 3 + usize::from(owner.is_some()) || channel == effects
                        || !crate::builtins::scope_handoff_available(channel)
                    {
                        return Err(invalid());
                    }
                    crate::builtins::resume_target(&args[slots[0]], scheduler.identity(), module, span)?;
                    Some((site, handles, owner))
                }
                _ => return Err(RuntimeError::new(module, span, "invalid checked scoped parent launch")),
            };
            let (task_id, flag) = crate::builtins::create_task_state(cancel, parent, scheduler.identity());
            let permit = checked.map(|(site, handles, owner)| ScopePermit {
                site, parent: task_id, handles, owner, observer: None, entered: false, delivered: false,
            });
            let accepted = scheduler.submit_task(
                program,
                target.module,
                target.name.clone(),
                values,
                task_id,
                flag,
                fallible,
                permit.map(JobPermit::Observer),
                admission,
            );
            if !accepted && site.is_some() {
                return Err(RuntimeError::new(module, span, "could not dispatch scoped parent"));
            }
            let _ = args;
            Ok(crate::builtins::task_object(task_id))
        }
    }

    fn expr_type(&self, id: ExprId) -> Type {
        self.project
            .as_ref()
            .and_then(|p| p.types.get(id as usize))
            .cloned()
            .unwrap_or(Type::Void)
    }

    fn resolution(&self, id: ExprId) -> Res {
        self.project
            .as_ref()
            .and_then(|p| p.resolutions.get(id as usize))
            .cloned()
            .unwrap_or(Res::None)
    }

    fn eval(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
    ) -> Result<Value, RuntimeError> {
        let ty = self.expr_type(expr.id);
        let concrete_list = matches!(ty, Type::List(_));
        let value = self.eval_checked(module, scopes, expr, ty)?;
        // Existing aliases and legal erased conversions can supply an Array
        // wrapper for a checked List. Retag the same storage, not its items.
        Ok(match (concrete_list, value) {
            (true, Value::Array(items)) => Value::List(items),
            (_, value) => value,
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn consume_delivery(
        &mut self, module: usize, expr: &Expr, inputs: crate::ir::Inputs<'_>, ty: &Type,
    ) -> Result<Value, RuntimeError> {
        use crate::builtins::{ResumeJoin, TaskOutcome};
        use crate::ir::{Inputs, TaskOutcomeCase};
        let invalid = || RuntimeError::new(module, expr.span, "invalid checked resume delivery");
        let AwaitDelivery::Armed { id, projection, result } =
            std::mem::replace(&mut self.await_delivery, AwaitDelivery::Closed)
        else { return Err(invalid()); };
        if id != expr.id {
            return Err(invalid());
        }
        let (descriptor, value) = match (inputs, projection) {
            (Inputs::AwaitTaskJoin(join), AwaitProjection::Join) if *ty == Type::Bool => {
                self.check_cancelled(module, join.join_span)?;
                return match result {
                    ResumeJoin::ReadyI32(_) => Err(invalid()),
                    other => Ok(Value::Bool(other == ResumeJoin::Terminal(TaskOutcome::Completed))),
                };
            }
            (Inputs::AwaitUnit(task), AwaitProjection::Unit(expected)) if task.id == expected => {
                self.check_cancelled(module, expr.span)?;
                let case = match result {
                    ResumeJoin::Terminal(TaskOutcome::Completed) => TaskOutcomeCase::Ready,
                    ResumeJoin::Terminal(TaskOutcome::Cancelled) => TaskOutcomeCase::Cancelled,
                    ResumeJoin::Terminal(TaskOutcome::Failed) => TaskOutcomeCase::Failed,
                    ResumeJoin::ReadyI32(_) | ResumeJoin::Cycle => return Err(invalid()),
                };
                (case.unit_descriptor(module), None)
            }
            (Inputs::AwaitChildI32(child), AwaitProjection::ChildI32(expected)) if child.id == expected => {
                self.check_cancelled(module, expr.span)?;
                let (case, value) = match result {
                    ResumeJoin::ReadyI32(n) => (TaskOutcomeCase::Ready, Some(Value::Int(i64::from(n)))),
                    ResumeJoin::Terminal(TaskOutcome::Cancelled) => (TaskOutcomeCase::Cancelled, None),
                    ResumeJoin::Terminal(TaskOutcome::Failed) => (TaskOutcomeCase::Failed, None),
                    ResumeJoin::Terminal(TaskOutcome::Completed) | ResumeJoin::Cycle => return Err(invalid()),
                };
                (case.descriptor(module), value)
            }
            _ => return Err(invalid()),
        };
        if !matches!(ty, Type::PayloadEnum(key) if key == descriptor.enum_key()) {
            return Err(invalid());
        }
        descriptor.encode(value).ok_or_else(invalid)
    }

    fn eval_checked(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
        ty: Type,
    ) -> Result<Value, RuntimeError> {
        match &expr.kind {
            ExprKind::Int(v) => Ok(int_value(*v, &ty)),
            ExprKind::Float(v) => Ok(float_value(*v, &ty)),
            ExprKind::Bool(v) => Ok(Value::Bool(*v)),
            ExprKind::Str(_) => {
                let plan = TextPlan::lower(expr).expect("checked text expression");
                let mut out = String::new();
                for operand in plan.operands() {
                    match operand {
                        TextOperand::Literal(text) => out.push_str(text),
                        TextOperand::Display(inner) => {
                            let value = self.eval(module, scopes, inner)?;
                            out.push_str(&value.display());
                        }
                    }
                }
                Ok(Value::str(out))
            }
            ExprKind::BytesLit(data) => Ok(Value::bytes(data.clone())),
            ExprKind::Ident(name) => {
                for scope in scopes.iter().rev() {
                    if let Some(value) = scope.get(name) {
                        return Ok(value.clone());
                    }
                }
                let key = format!("m{}::{}", module, name);
                if let Some(value) = self.globals.get(&key) {
                    return Ok(value.clone());
                }
                if let Res::FnRef { module, name } = self.resolution(expr.id) {
                    return Ok(Value::fn_ref(module, name));
                }
                Err(RuntimeError::new(
                    module,
                    expr.span,
                    format!("unknown variable `{}`", name),
                ))
            }
            ExprKind::EnumVariant { value, .. } => Ok(Value::Int(*value)),
            ExprKind::Match { subject: source, .. } => {
                let subject_type = self.expr_type(source.id);
                let project = matches!(subject_type, Type::PayloadEnum(_))
                    .then(|| self.project.as_ref().expect("loaded project").clone());
                let plan = match project.as_ref() {
                    Some(project) => MatchPlan::checked(expr, &project.resolutions),
                    None => MatchPlan::lower(expr),
                }.expect("checked match expression");
                let subject = self.eval(module, scopes, plan.subject)?;
                if let Some(layout) = subject_type.direct_inline_sum() {
                    if subject.inline_layout() != Some(layout) {
                        return Err(RuntimeError::new(module, expr.span, "invalid checked inline-sum layout"));
                    }
                }
                if let Type::PayloadEnum(key) = subject_type {
                    if !matches!(&subject, Value::PayloadEnum(actual, _) if actual.as_ref() == key) {
                        return Err(RuntimeError::new(module, expr.span, "invalid checked named enum identity"));
                    }
                }
                for arm in plan.arms() {
                    if !self.match_pattern(module, scopes, &subject, arm.pattern)? {
                        continue;
                    }
                    let binding = match arm.pattern {
                        PatternPlan::InlineSum(_, Some(name)) => Some((
                            name,
                            subject.inline_payload().expect("checked payload pattern"),
                        )),
                        PatternPlan::PayloadCase(case, Some(name)) => Some((
                            name,
                            case.payload(&subject).ok_or_else(|| RuntimeError::new(
                                module, arm.result.span, "invalid checked named enum payload",
                            ))?,
                        )),
                        _ => None,
                    };
                    let bound = if let Some((name, payload)) = binding {
                        scopes.push(HashMap::from([(name.to_owned(), payload)]));
                        true
                    } else { false };
                    let result = (|| {
                        if let Some(guard) = arm.guard {
                            let pass = self.eval(module, scopes, guard)?;
                            if !cond_truthy(&pass, module, guard.span)? {
                                return Ok(None);
                            }
                        }
                        self.eval(module, scopes, arm.result).map(Some)
                    })();
                    if bound { scopes.pop(); }
                    if let Some(value) = result? { return Ok(value); }
                }
                Err(RuntimeError::new(module, expr.span, "unmatched value in exhaustive match"))
            }
            ExprKind::WideInt(_) | ExprKind::Unary { .. } | ExprKind::Binary { .. }
            | ExprKind::Await(_) | ExprKind::Cast { .. } => {
                use crate::ir::Inputs;
                let Res::Compute { op } = self.resolution(expr.id) else {
                    return Err(RuntimeError::new(module, expr.span, "missing checked operation"));
                };
                let ty = op.integer.map_or(ty, |i| i.ty());
                let inputs = op.bind(expr).map_err(|e| RuntimeError::new(module, expr.span, e))?;
                #[cfg(not(target_arch = "wasm32"))]
                if matches!(expr.kind, ExprKind::Await(_))
                    && !matches!(self.await_delivery, AwaitDelivery::Ordinary)
                {
                    return self.consume_delivery(module, expr, inputs, &ty);
                }
                match inputs {
                    Inputs::Constant(bits) => Ok(int_value(bits, &ty)),
                    Inputs::AwaitSync(inner) => self.eval(module, scopes, inner),
                    Inputs::AwaitChildI32(_) | Inputs::AwaitUnit(_) => Err(RuntimeError::new(
                        module, expr.span, "typed await requires a checked resume delivery",
                    )),
                    Inputs::AwaitTaskJoin(join) => {
                        let task = self.eval(module, scopes, join.task)?;
                        crate::builtins::call_task_method(self, "Join", &task, module, join.join_span)
                    }
                    Inputs::StopOn(stop, left, right) => {
                        let lhs = self.eval(module, scopes, left)?;
                        if cond_truthy(&lhs, module, left.span)? == stop {
                            return Ok(Value::Bool(stop));
                        }
                        let rhs = self.eval(module, scopes, right)?;
                        Ok(Value::Bool(cond_truthy(&rhs, module, right.span)?))
                    }
                    Inputs::Binary(bin, left, right) => {
                        let lhs = self.eval(module, scopes, left)?;
                        let rhs = self.eval(module, scopes, right)?;
                        if matches!(bin, BinOp::Eq | BinOp::Ne) {
                            let plan = self.project.as_deref().and_then(|project| {
                                // Other shapes still use VM dynamic equality; only native
                                // lowering must reject an unsupported concrete shape.
                                SequenceEqualityPlan::lower(
                                    bin,
                                    project.types.get(left.id as usize)?,
                                    project.types.get(right.id as usize)?,
                                )
                                .ok()
                                .flatten()
                            });
                            if let Some(plan) = plan {
                                return Ok(Value::Bool(plan.evaluate(&lhs, &rhs)));
                            }
                        }
                        self.binary_values(module, expr.span, bin, lhs, rhs, &ty)
                    }
                    Inputs::Float32Arithmetic(op, left, right) => {
                        let lhs = self.eval(module, scopes, left)?;
                        let rhs = self.eval(module, scopes, right)?;
                        let (Value::Float(a), Value::Float(b)) = (lhs, rhs) else {
                            return Err(RuntimeError::new(module, expr.span, "invalid checked binary32 operands"));
                        };
                        Ok(Value::Float(op.evaluate(a, b)))
                    }
                    Inputs::Unary(op, inner) => {
                        let value = self.eval(module, scopes, inner)?;
                        match op {
                            UnOp::Neg => match value {
                                Value::Int(v) => Ok(int_value(v.wrapping_neg(), &ty)),
                                Value::UInt(v) => Ok(Value::UInt(uint_wrap(v.wrapping_neg(), &ty))),
                                Value::Float(v) => Ok(float_value(-v, &ty)),
                                other => Err(RuntimeError::new(
                                    module,
                                    expr.span,
                                    format!("cannot negate `{}`", other.type_name()),
                                )),
                            },
                            UnOp::Not => Ok(Value::Bool(!cond_truthy(&value, module, expr.span)?)),
                        }
                    }
                    Inputs::BooleanToInteger(inner) => {
                        let Value::Bool(flag) = self.eval(module, scopes, inner)? else {
                            return Err(RuntimeError::new(module, inner.span, "expected a boolean for the checked integer cast"));
                        };
                        Ok(int_value(crate::ir::boolean_integer_bits(flag), &ty))
                    }
                    Inputs::ToFloat32(cast, inner) => {
                        let value = self.eval(module, scopes, inner)?;
                        cast.evaluate(&value).map(Value::Float).ok_or_else(|| {
                            RuntimeError::new(module, inner.span, "invalid checked binary32 cast operand")
                        })
                    }
                    Inputs::Cast(inner) => {
                        let source_ty = self
                            .project
                            .as_ref()
                            .and_then(|project| project.types.get(inner.id as usize))
                            .cloned();
                        let value = self.eval(module, scopes, inner)?;
                        cast_value(
                            value,
                            &ty,
                            source_ty.as_ref(),
                            self.project.as_deref(),
                            module,
                            expr.span,
                        )
                    }
                }
            }
            ExprKind::Range { .. } => Err(RuntimeError::new(
                module,
                expr.span,
                "range expressions are only valid in `for` loops",
            )),
            ExprKind::Call { .. } => self.eval_call(module, scopes, expr),
            ExprKind::Field { .. } => {
                let project = self.project.as_deref()
                    .ok_or_else(|| RuntimeError::new(module, expr.span, "no program loaded"))?;
                let plan = FieldPlan::lower(project, expr)
                    .map_err(|message| RuntimeError::new(module, expr.span, message))?;
                match plan {
                    FieldPlan::EnumConstant { value, .. } => Ok(Value::Int(value)),
                    FieldPlan::Global { module, name } => {
                        let key = format!("m{module}::{name}");
                        self.globals.get(&key).cloned().ok_or_else(|| {
                            RuntimeError::new(module, expr.span, format!("unknown global `{name}`"))
                        })
                    }
                    FieldPlan::Instance(member) => {
                        // Keep only the operand and checked lane range across
                        // evaluation, never a stale project definition.
                        let (base, name, slot) = (member.receiver, member.name, member.record_slot());
                        match self.eval(module, scopes, base)? {
                            Value::Record(bits) => {
                                let slot = slot.ok_or_else(|| RuntimeError::new(
                                    module, expr.span, format!("invalid value struct field `{name}`"),
                                ))?;
                                let words = slot.words();
                                if matches!(slot.kind, ValueFieldKind::Record) {
                                    let mut copy = [0u32; 4];
                                    copy[..words.len()].copy_from_slice(&bits[words]);
                                    return Ok(Value::Record(copy));
                                }
                                unpack_record_scalar(slot.kind, bits[words.start]).ok_or_else(|| {
                                    RuntimeError::new(module, expr.span, "inline array requires a checked index")
                                })
                            },
                            Value::Obj(obj) => obj.borrow().get(name).cloned().ok_or_else(|| {
                                RuntimeError::new(
                                    module, expr.span, format!("object has no field `{name}`"),
                                )
                            }),
                            other => Err(RuntimeError::new(
                                module,
                                expr.span,
                                format!("cannot read field `{name}` from `{}`", other.type_name()),
                            )),
                        }
                    }
                }
            }
            ExprKind::Index { .. } => {
                let project = self.project.as_deref()
                    .ok_or_else(|| RuntimeError::new(module, expr.span, "no project for checked indexing"))?;
                if let Some(plan) = crate::ir::packed_record_read(project, expr)
                    .map_err(|e| RuntimeError::new(module, expr.span, e))?
                {
                    let Value::Int(index) = self.eval(module, scopes, plan.index)? else {
                        return Err(RuntimeError::new(module, plan.index.span, "expected signed packed record index"));
                    };
                    return self.packed_local_words.read(plan.declaration, plan.layout, index)
                        .map(Value::Record)
                        .ok_or_else(|| RuntimeError::new(module, expr.span, crate::ir::PACKED_INDEX_ERROR));
                }
                if let Some(fixed) = FixedFieldIndex::lower(project, expr)
                    .map_err(|e| RuntimeError::new(module, expr.span, e))?
                {
                    let Value::Record(bits) = self.eval(module, scopes, fixed.receiver)? else {
                        return Err(RuntimeError::new(module, expr.span, "inline array requires a value record"));
                    };
                    return unpack_record_scalar(fixed.slot.kind, bits[fixed.slot.words().start])
                        .ok_or_else(|| RuntimeError::new(module, expr.span, "invalid checked inline scalar"));
                }
                let plan = IndexPlan::lower(expr, &project.types)
                    .ok_or_else(|| RuntimeError::new(module, expr.span, "missing checked indexing plan"))?;
                let (base, index, kind) = (plan.base, plan.index, plan.storage.kind());
                let target = self.eval(module, scopes, base)?;
                let idx = self.eval(module, scopes, index)?;
                let i = idx.as_i64().unwrap_or(-1);
                let loaded = match (kind, target) {
                    (IndexKind::Sequence, Value::Array(items) | Value::List(items)) => {
                        let items = items.borrow();
                        kind.checked_offset(i, items.len()).map(|offset| items[offset].clone())
                    }
                    (IndexKind::Bytes, Value::Bytes(data)) => {
                        let data = data.borrow();
                        kind.checked_offset(i, data.len()).map(|offset| Value::Int(data[offset] as i64))
                    }
                    (IndexKind::View, Value::MemView(view)) => {
                        let data = view.data.borrow();
                        kind.checked_offset(i, view.len)
                            .map(|offset| Value::Int(data[view.offset + offset] as i64))
                    }
                    (_, other) => return Err(RuntimeError::new(
                        module,
                        expr.span,
                        format!("cannot index `{}`", other.type_name()),
                    )),
                };
                loaded.map_err(|bounds| self.index_bounds_failure(module, expr.span, bounds))
            }
            ExprKind::Array(_) => {
                let plan = SequenceLiteralPlan::lower(expr, &ty).ok_or_else(|| {
                    RuntimeError::new(module, expr.span, "missing checked sequence literal plan")
                })?;
                let mut values = Vec::with_capacity(plan.items.len());
                for item in plan.items {
                    values.push(self.eval(module, scopes, item)?);
                }
                Ok(match plan.kind {
                    SequenceKind::List => Value::list(values),
                    SequenceKind::Array | SequenceKind::ReadOnlyList => Value::array(values),
                })
            }
            ExprKind::StructLit { .. } => {
                let project = self.project.clone().ok_or_else(|| {
                    RuntimeError::new(module, expr.span, "no program loaded")
                })?;
                let plan = ConstructorPlan::lower(&project, expr)
                    .map_err(|e| RuntimeError::new(module, expr.span, e))?;
                let definition = plan.definition;
                let mut values = if definition.is_value {
                    Vec::new()
                } else {
                    Vec::with_capacity(definition.fields.len())
                };
                let mut bits = [0u32; 4];
                for field in plan.initializers() {
                    let field = field.map_err(|e| RuntimeError::new(module, expr.span, e))?;
                    let invalid_field = || RuntimeError::new(
                        module, expr.span, format!("invalid value for field `{}`", field.name)
                    );
                    if let Some(elements) = field.fixed_elements()
                        .map_err(|e| RuntimeError::new(module, expr.span, e))?
                    {
                        for (slot, item) in elements {
                            let value = self.eval(module, scopes, item)?;
                            bits[slot.words().start] = pack_record_scalar(slot.kind, value)
                                .ok_or_else(invalid_field)?;
                        }
                        continue;
                    }
                    let value = self.eval(module, scopes, field.expression)?;
                    if let Some(slot) = field.register {
                        let words = slot.words();
                        match (slot.kind, value) {
                            (ValueFieldKind::Record, Value::Record(child)) => {
                                let len = words.len();
                                bits[words].copy_from_slice(&child[..len]);
                            }
                            (kind, value) => {
                                bits[words.start] = pack_record_scalar(kind, value).ok_or_else(invalid_field)?;
                            }
                        }
                    } else {
                        values.push((field.name.to_string(), value));
                    }
                }
                if definition.is_value {
                    return Ok(Value::Record(bits));
                }
                Ok(Value::obj(Obj {
                    key: definition.key.clone(),
                    name: definition.name.clone(),
                    fields: values,
                }))
            }
        }
    }

    fn match_pattern(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        subject: &Value,
        pattern: PatternPlan<'_>,
    ) -> Result<bool, RuntimeError> {
        match pattern {
            PatternPlan::Any => Ok(true),
            PatternPlan::InlineSum(variant, _) => Ok(subject.inline_variant() == Some(variant)),
            PatternPlan::PayloadCase(case, _) => Ok(case.matches(subject)),
            PatternPlan::Constant(e) => Ok(values_equal(subject, &self.eval(module, scopes, e)?)),
            PatternPlan::Sequence(sequence) => {
                let (Value::Array(values) | Value::List(values)) = subject else {
                    return Ok(false);
                };
                let values = values.borrow();
                if !sequence.length().accepts(values.len()) {
                    return Ok(false);
                }
                for (index, part) in sequence.parts() {
                    let at = index.resolve(values.len()).expect("guarded match pattern index");
                    if !self.match_pattern(module, scopes, &values[at], part)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
        }
    }

    fn eval_call(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        expr: &Expr,
    ) -> Result<Value, RuntimeError> {
        let resolution = self.resolution(expr.id);
        let plan = Call::lower(expr, &resolution)
            .ok_or_else(|| RuntimeError::new(module, expr.span, "unresolved function call"))?;
        let span = expr.span;
        #[cfg(not(target_arch = "wasm32"))]
        if crate::ir::TYPED_ASYNC_ENABLED {
            let project = self.project.as_deref().expect("checked call");
            if project.async_local_deadline_service(expr.id).is_some()
                || project.async_local_deadline_site(expr.id).and_then(|d| d.scope())
                    .is_some_and(|s| [s.launch(), s.send(), s.receive()].contains(&expr.id))
            {
                return self.eval_deadline_scope(module, scopes, expr, plan);
            }
            if project.async_local_deadline_site(expr.id).is_some_and(|d| d.root_receives().contains(&expr.id)) {
                return self.receive_local_deadline(module, scopes, expr, plan);
            }
            if project.async_timer_observer_producer(expr.id).is_some() {
                return self.eval_observed_timer(module, scopes, expr, plan);
            }
            if let Some(observer) = project.async_timer_observer_site(expr.id) {
                if !matches!(plan.arguments(), [arg] if observer.operand(expr.id) == Some(arg.id)) {
                    return Err(RuntimeError::new(module, span, "invalid checked timer operand"));
                }
            }
            if project.async_scheduled_site(expr.id).is_some_and(|s| expr.id == s.launch()) {
                return self.launch_scheduled_parent(module, scopes, expr, plan);
            }
            if project.async_select_scope_site(expr.id).is_some_and(|s| expr.id != s.start()) {
                return self.eval_select_call(module, scopes, expr, plan);
            }
            if project.async_ancestor_site(expr.id).is_some_and(|a| expr.id != a.start()) {
                return self.eval_ancestor_call(module, scopes, expr, plan);
            }
            if project.async_failure_site(expr.id).is_some_and(|f| {
                expr.id != f.parent_start() && expr.id != f.leaf_start()
            }) {
                return self.eval_failure_call(module, scopes, expr, plan);
            }
            if project.async_drain_site(expr.id).is_some_and(|d| {
                expr.id != d.parent_start() && expr.id != d.leaf_start()
            }) {
                return self.eval_drain_call(module, scopes, expr, plan);
            }
            if project.async_scope_for_launch(expr.id).is_some() {
                return self.launch_scope_parent(module, scopes, expr, plan);
            }
            if project.async_scope_for_start(expr.id).is_some() || project.async_scope_for_send(expr.id).is_some() {
                return self.eval_scope_handoff(module, scopes, expr, plan);
            }
        }
        if let Some(assertion) = plan.assertion().map_err(|why| RuntimeError::new(module, span, why))? {
            let values = self.eval_args(module, scopes, assertion.operands())?;
            return crate::builtins::apply_assertion(self, assertion.failure, &values, module, span);
        }
        if crate::ir::TYPED_ASYNC_ENABLED
            && self.project.as_ref().is_some_and(|p| p.async_start(expr.id).is_some())
        {
            let CallTarget::Function { module: target, name, is_extern: false } = plan.target else {
                return Err(RuntimeError::new(module, span, "invalid checked direct async call"));
            };
            let values = self.eval_args(module, scopes, plan.operands())?;
            return self.launch_frame(module, Value::fn_ref(target, name), values.into_iter(), span, Some(expr.id));
        }
        match plan.target {
            CallTarget::Function { module: target, name, .. }
            | CallTarget::Extension { module: target, name, .. } => {
                let values = plan.operands().enumerate().map(|(i, operand)| {
                    if plan.takes_argument(i) {
                        if let ExprKind::Ident(name) = &operand.kind {
                            let slot = scopes.iter_mut().rev()
                                .find_map(|scope| scope.get_mut(name))
                                .ok_or_else(|| RuntimeError::new(module, operand.span, "invalid checked take local"))?;
                            return Ok(std::mem::replace(slot, Value::Void));
                        }
                    }
                    self.eval(module, scopes, operand)
                }).collect::<Result<Vec<_>, _>>()?;
                let owns_rc = |operand: &Expr| self.expr_type(operand.id)
                    .direct_inline_sum().is_some_and(|layout| layout.owns_rc());
                let checked = plan.requires_checked_direct_call() || owns_rc(expr) || plan.operands().any(owns_rc)
                    || self.project.as_ref().is_some_and(|project| {
                        plan.carries_direct_payload(expr.id, &project.types)
                    });
                let direct_site = (crate::ir::TYPED_ASYNC_ENABLED
                    && matches!(plan.target, CallTarget::Function { is_extern: false, .. })
                    && matches!(&expr.kind, ExprKind::Call { callee, .. }
                        if matches!(&callee.kind, ExprKind::Ident(n) if n == name)))
                    .then_some(expr.id);
                self.invoke_function(target, name, values, span, checked, direct_site)
            }
            CallTarget::Builtin("Channel.Select") => {
                let pair = crate::ir::ChannelSelectPair::bind(
                    plan.arguments(),
                    &self.project.as_ref().expect("checked project").types,
                ).map_err(|err| RuntimeError::new(module, span, err))?;
                let left = self.eval(module, scopes, pair.left)?;
                let right = self.eval(module, scopes, pair.right)?;
                crate::builtins::channel_select_pair(self, &left, &right, module, span)
            }
            CallTarget::Builtin(name @ ("Task.Launch" | "Task.LaunchScoped"))
                if cfg!(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))
                    && self.project.as_ref().and_then(|project| project.checked_task_leaf(expr.id)).is_some() =>
            {
                let [target] = plan.arguments() else {
                    return Err(RuntimeError::new(module, span, "invalid checked task leaf"));
                };
                let function = self.eval(module, scopes, target)?;
                let Some((worker, link)) = self.project.as_ref().and_then(|project| project.checked_task_leaf(expr.id)) else {
                    return Err(RuntimeError::new(module, span, "missing checked task leaf"));
                };
                if name != link.builtin()
                    || !matches!(&function, Value::Fn(f) if worker == format!("m{}::{}", f.module, f.name))
                {
                    return Err(RuntimeError::new(module, span, "invalid checked task leaf worker"));
                }
                let scoped = link == crate::checker::CheckedTaskLeafLink::Linked;
                self.launch_task(module, function, Vec::new(), None, scoped, true, span)
            }
            CallTarget::Builtin(name) => {
                let values = self.eval_args(module, scopes, plan.operands())?;
                if name == "Reflect.FieldSet" {
                    if let Some(write) = crate::reflection::FieldWrite::bind(
                        self.project.as_ref().expect("checked project"),
                        plan.arguments(),
                    ) {
                        return write.apply(values).map_err(|error| RuntimeError::new(module, span, error));
                    }
                }
                crate::builtins::call_builtin(self, name, values, module, span)
            }
            CallTarget::ReadWindow { module: target, reader } => {
                let operands = self.eval_args(module, scopes, plan.operands())?;
                let [Value::Bytes(owner), Value::Int(start), Value::Int(end)] = operands.as_slice() else {
                    return Err(RuntimeError::new(module, span, "invalid checked read window operands"));
                };
                let view = read_window_view(owner, *start, *end)
                    .ok_or_else(|| RuntimeError::new(module, span, "read window range out of bounds"))?;
                self.invoke_function(target, reader, vec![view], span, false, None)
            }
            CallTarget::PayloadCase(case) => {
                let payload = match plan.arguments() {
                    [] => None,
                    [arg] => Some(self.eval(module, scopes, arg)?),
                    _ => return Err(RuntimeError::new(module, span, "invalid checked named enum arity")),
                };
                case.encode(payload).ok_or_else(|| RuntimeError::new(module, span, "invalid checked named enum payload"))
            }
            CallTarget::InlineSum { variant, layout } => {
                if layout.owns_rc() {
                    return match (variant, plan.arguments()) {
                        (crate::types::InlineVariant::None, []) => Ok(Value::LocalRcOption(crate::value::LocalRcOption::None)),
                        _ => Err(RuntimeError::new(module, span, "an owned Some requires Weak.Upgrade")),
                    };
                }
                let payload = match plan.arguments() {
                    [] => None,
                    [arg] => Some(self.eval(module, scopes, arg)?),
                    _ => return Err(RuntimeError::new(module, span, "invalid checked inline-sum arity")),
                };
                crate::value::InlineSumValue::new(layout, variant, payload.as_ref())
                    .map(Value::InlineSum)
                    .ok_or_else(|| RuntimeError::new(module, span, "invalid checked inline-sum payload"))
            }
            CallTarget::Simd(op) => {
                let values = self.eval_args(module, scopes, plan.operands())?;
                crate::builtins::call_simd(op, &values, module, span)
            }
            CallTarget::BuiltinMethod { name, receiver } => {
                let receiver = self.eval(module, scopes, receiver)?;
                let values = self.eval_args(module, scopes, plan.arguments())?;
                crate::builtins::call_method(self, name, receiver, values, module, span)
            }
            CallTarget::UserMethod { key, receiver } => {
                let receiver = self.eval(module, scopes, receiver)?;
                let values = self.eval_args(module, scopes, plan.arguments())?;
                self.call_method(key, receiver, values, span)
            }
            CallTarget::InterfaceMethod { method, receiver, .. } => {
                let receiver = self.eval(module, scopes, receiver)?;
                let runtime_key = match &receiver {
                    Value::Obj(obj) => format!("{}::{}", obj.borrow().key, method),
                    _ => {
                        return Err(RuntimeError::new(
                            module,
                            span,
                            "interface method receiver is not a class instance",
                        ))
                    }
                };
                let values = self.eval_args(module, scopes, plan.arguments())?;
                self.call_method(&runtime_key, receiver, values, span)
            }
        }
    }

    fn eval_args<'a>(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        args: impl IntoIterator<Item = &'a Expr>,
    ) -> Result<Vec<Value>, RuntimeError> {
        args.into_iter()
            .map(|arg| self.eval(module, scopes, arg))
            .collect()
    }

    fn write_place(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        place: Place<'_>,
        span: Span,
        value: Value,
    ) -> Result<(), RuntimeError> {
        match place {
            Place::Local(name) => {
                let slot = scopes
                    .iter_mut()
                    .rev()
                    .find_map(|scope| scope.get_mut(name))
                    .ok_or_else(|| RuntimeError::new(module, span, format!("unknown local `{name}`")))?;
                *slot = value;
                Ok(())
            }
            Place::Global { module: target_module, name } => {
                let key = format!("m{target_module}::{name}");
                let slot = self.globals.get_mut(&key)
                    .ok_or_else(|| RuntimeError::new(module, span, format!("unknown global `{name}`")))?;
                *slot = value;
                Ok(())
            }
            Place::Field { base, name } => {
                let object = self.eval(module, scopes, base)?;
                match object {
                    Value::Obj(obj) => {
                        let mut obj = obj.borrow_mut();
                        if let Some(slot) = obj.get_mut(name) {
                            *slot = value;
                            Ok(())
                        } else {
                            Err(RuntimeError::new(
                                module,
                                span,
                                format!("object has no field `{}`", name),
                            ))
                        }
                    }
                    other => Err(RuntimeError::new(
                        module,
                        span,
                        format!("cannot assign a field of `{}`", other.type_name()),
                    )),
                }
            }
            Place::PackedRecord { declaration, layout, index } => {
                let Value::Record(words) = value else {
                    return Err(RuntimeError::new(module, span, "invalid packed row value"));
                };
                let index = self.eval(module, scopes, index)?;
                let Value::Int(index) = index else {
                    return Err(RuntimeError::new(module, span, "invalid packed row index"));
                };
                // Do not borrow a range across RHS or index evaluation: either
                // can enter another function and move the reusable arena.
                self.packed_local_words
                    .write(declaration, layout, index, words)
                    .ok_or_else(|| RuntimeError::new(module, span, crate::ir::PACKED_INDEX_ERROR))
            }
            Place::Index { base, index } => {
                let array = self.eval(module, scopes, base)?;
                let idx = self.eval(module, scopes, index)?;
                let i = idx.as_i64().unwrap_or(-1);
                match array {
                    Value::Array(items) | Value::List(items) => {
                        let mut items = items.borrow_mut();
                        if i < 0 || i as usize >= items.len() {
                            return Err(RuntimeError::new(
                                module,
                                span,
                                format!("array index {} out of bounds (length {})", i, items.len()),
                            ));
                        }
                        items[i as usize] = value;
                        Ok(())
                    }
                    Value::Bytes(data) => {
                        let mut d = data.borrow_mut();
                        if i < 0 || i as usize >= d.len() {
                            return Err(RuntimeError::new(
                                module,
                                span,
                                format!("byte[] index {} out of bounds (length {})", i, d.len()),
                            ));
                        }
                        let byte = value.as_u64().unwrap_or(0) as u8;
                        d[i as usize] = byte;
                        Ok(())
                    }
                    Value::MemView(view) => {
                        let mut d = view.data.borrow_mut();
                        if i < 0 || i as usize >= view.len {
                            return Err(RuntimeError::new(
                                module,
                                span,
                                format!(
                                    "memview index {} out of bounds (view length {})",
                                    i, view.len
                                ),
                            ));
                        }
                        let byte = value.as_u64().unwrap_or(0) as u8;
                        d[view.offset + i as usize] = byte;
                        Ok(())
                    }
                    other => Err(RuntimeError::new(
                        module,
                        span,
                        format!("cannot assign an index of `{}`", other.type_name()),
                    )),
                }
            }
        }
    }

    fn index_bounds_failure(
        &mut self, module: usize, span: Span, bounds: IndexOutOfBounds,
    ) -> RuntimeError {
        let mut error = RuntimeError::new(module, span, bounds.to_string());
        error.captured_task_panic = self.capture_task_panic(bounds.kind.task_bounds_message());
        error
    }

    fn numeric_failure(&mut self, module: usize, span: Span, trap: NumericTrap) -> RuntimeError {
        let message = trap.message();
        let mut error = RuntimeError::new(module, span, message);
        error.captured_task_panic = self.capture_task_panic(message);
        error
    }

    fn binary_values(
        &mut self,
        module: usize,
        span: Span,
        op: BinOp,
        left: Value,
        right: Value,
        ty: &Type,
    ) -> Result<Value, RuntimeError> {
        use BinOp::*;
        if let (Value::Float(left), Value::Float(right), Some(relation)) =
            (&left, &right, FloatRelation::lower(op))
        {
            return relation
                .evaluate(*left, *right)
                .map(Value::Bool)
                .map_err(|trap| self.numeric_failure(module, span, trap));
        }
        match op {
            Add if matches!(left, Value::Str(_)) || matches!(right, Value::Str(_)) => {
                Ok(Value::str(format!("{}{}", left.display(), right.display())))
            }
            Eq => Ok(Value::Bool(values_equal(&left, &right))),
            Ne => Ok(Value::Bool(!values_equal(&left, &right))),
            Lt | Le | Gt | Ge => {
                let ordering = match (&left, &right) {
                    (Value::Str(a), Value::Str(b)) => a.cmp(b),
                    (Value::Int(a), Value::Int(b)) => a.cmp(b),
                    (Value::UInt(a), Value::UInt(b)) => a.cmp(b),
                    _ => {
                        return Err(RuntimeError::new(
                            module,
                            span,
                            format!(
                                "cannot compare `{}` and `{}`",
                                left.type_name(),
                                right.type_name()
                            ),
                        ))
                    }
                };
                use std::cmp::Ordering::*;
                let result = match op {
                    Lt => ordering == Less,
                    Le => ordering != Greater,
                    Gt => ordering == Greater,
                    Ge => ordering != Less,
                    _ => unreachable!(),
                };
                Ok(Value::Bool(result))
            }
            Add | Sub | Mul | Div | Mod => match ty {
                Type::Int(_) | Type::UInt(_) => {
                    let integer = crate::ir::Integer::of(ty).unwrap();
                    let a = left.as_i64().ok_or_else(|| RuntimeError::new(module, span, "expected integer"))?;
                    let b = right.as_i64().ok_or_else(|| RuntimeError::new(module, span, "expected integer"))?;
                    let bits = integer.checked_arithmetic(op, a, b).map_err(|error| match error {
                        IntegerArithmeticError::Trap(trap) => self.numeric_failure(module, span, trap),
                        IntegerArithmeticError::InvalidOperator => {
                            RuntimeError::new(module, span, "invalid integer operation")
                        }
                    })?;
                    Ok(int_value(bits, ty))
                }
                Type::Float(float_ty) => {
                    let a = left.as_f64().unwrap_or(0.0);
                    let b = right.as_f64().unwrap_or(0.0);
                    let raw = match op {
                        Add => a + b,
                        Sub => a - b,
                        Mul => a * b,
                        Div => a / b,
                        Mod => crate::ir::float_remainder(a, b),
                        _ => unreachable!(),
                    };
                    Ok(float_value(raw, &Type::Float(*float_ty)))
                }
                _ => Err(RuntimeError::new(
                    module,
                    span,
                    format!("invalid arithmetic result type `{}`", ty),
                )),
            },
            And | Or => unreachable!(),
        }
    }
}

fn cond_truthy(value: &Value, module: usize, span: Span) -> Result<bool, RuntimeError> {
    match value {
        Value::Bool(v) => Ok(*v),
        other => Err(RuntimeError::new(
            module,
            span,
            format!("expected `bool`, found `{}`", other.type_name()),
        )),
    }
}

fn int_value(v: i64, ty: &Type) -> Value {
    match ty {
        Type::UInt(u) => Value::UInt(u.wrap(v as u64)),
        Type::Int(i) => Value::Int(i.wrap(v)),
        Type::Float(_) => float_value(v as f64, ty),
        _ => Value::Int(v),
    }
}

fn uint_wrap(v: u64, ty: &Type) -> u64 {
    match ty {
        Type::UInt(u) => u.wrap(v),
        _ => v,
    }
}

fn float_value(v: f64, ty: &Type) -> Value {
    match ty {
        Type::Float(FloatTy::F32) => Value::Float((v as f32) as f64),
        _ => Value::Float(v),
    }
}

fn cast_value(
    value: Value,
    ty: &Type,
    source: Option<&Type>,
    project: Option<&CheckedProject>,
    module: usize,
    span: Span,
) -> Result<Value, RuntimeError> {
    if source.is_some_and(|from| from.restores_erased_channel(ty)) {
        return Err(RuntimeError::new(
            module,
            span,
            "cannot restore a typed channel from an erased value",
        ));
    }
    if matches!(source, Some(Type::Any)) {
        return checked_any_cast(value, ty, project, module, span);
    }
    match ty {
        Type::Int(int_ty) => Ok(Value::Int(int_ty.wrap(value.as_i64().unwrap_or(0)))),
        Type::UInt(uint_ty) => Ok(Value::UInt(uint_ty.wrap(value.as_u64().unwrap_or(0)))),
        Type::Float(f) => Ok(float_value(value.as_f64().unwrap_or(0.0), &Type::Float(*f))),
        Type::Bool => match value {
            Value::Bool(v) => Ok(Value::Bool(v)),
            Value::Int(v) => Ok(Value::Bool(v != 0)),
            Value::UInt(v) => Ok(Value::Bool(v != 0)),
            other => Err(RuntimeError::new(
                module,
                span,
                format!("cannot cast `{}` to `bool`", other.type_name()),
            )),
        },
        _ => Ok(value),
    }
}

/// A cast out of `any` is a real runtime type assertion. Never silently turn a
/// mismatched dynamic value into a zero value or an unrelated object.
fn checked_any_cast(
    value: Value,
    ty: &Type,
    project: Option<&CheckedProject>,
    module: usize,
    span: Span,
) -> Result<Value, RuntimeError> {
    let ok = match ty {
        Type::Any | Type::TypeParam => true,
        Type::GenericSlot { .. } => false,
        Type::Void => matches!(value, Value::Void),
        Type::InlineSum(_) => false, // unavailable through the checked Any boundary
        Type::Bool => matches!(value, Value::Bool(_)),
        Type::Int32x4 => matches!(value, Value::Int32x4(_)),
        Type::Float32x4 => false, // a register vector cannot cross the Any boundary
        Type::Int(target) => match &value {
            Value::Int(v) => *v == target.wrap(*v),
            Value::UInt(v) => *v <= target.max() as u64,
            _ => false,
        },
        Type::UInt(target) => match &value {
            Value::UInt(v) => *v == target.wrap(*v),
            Value::Int(v) => *v >= 0 && *v as u64 <= target.max(),
            _ => false,
        },
        Type::Float(target) => match &value {
            Value::Float(v) => *target == FloatTy::F64 || *v == (*v as f32) as f64,
            _ => false,
        },
        Type::Str => matches!(value, Value::Str(_)),
        Type::Json => matches!(value, Value::Json(_)),
        Type::Bytes => matches!(value, Value::Bytes(_)),
        Type::MemView => matches!(value, Value::MemView(_)),
        Type::Ptr => matches!(value, Value::Ptr(_)),
        Type::Array(_) => matches!(value, Value::Array(_)),
        Type::FixedFieldArray(_) => false, // no standalone runtime value
        Type::List(_) | Type::ReadOnlyList(_) => {
            matches!(value, Value::List(_) | Value::Array(_))
        }
        Type::Map(_, _) | Type::ReadOnlyMap(_, _) => matches!(value, Value::Map(_)),
        Type::Set(_) | Type::ReadOnlySet(_) => matches!(value, Value::Set(_)),
        Type::Queue(_) => matches!(value, Value::Queue(_)),
        Type::Channel(_) => false, // the opaque handle cannot prove a payload type
        Type::Rc(_) => value.is_local_rc(),
        Type::Arc(_) => matches!(value, Value::Arc(_)),
        Type::Weak(_) => matches!(value, Value::WeakRc(_) | Value::WeakArc(_)),
        Type::Arena => matches!(value, Value::Arena(_)),
        Type::ArenaRef(_) => matches!(value, Value::ArenaRef(_)),
        Type::Task => match &value {
            Value::Obj(obj) => obj.borrow().name == "Task",
            _ => false,
        },
        Type::Cancellation => match &value {
            Value::Obj(obj) => obj.borrow().name == "CancellationToken",
            _ => false,
        },
        Type::Fn(_, _) => matches!(value, Value::Fn(_)),
        Type::Enum(_) | Type::PayloadEnum(_) => false, // nominal enum identity cannot be restored from erasure
        Type::Struct(key) => match &value {
            Value::Obj(obj) => {
                let obj = obj.borrow();
                match project {
                    Some(project) if project.structs.contains_key(key) => obj.key == *key,
                    Some(project) if project.interfaces.contains_key(key) => project
                        .structs
                        .get(&obj.key)
                        .map(|def| def.implements.iter().any(|implemented| implemented == key))
                        .unwrap_or(false),
                    _ => false,
                }
            }
            _ => false,
        },
        Type::LitInt(_) | Type::LitFloat(_) | Type::Error => true,
    };
    if ok {
        Ok(value)
    } else {
        Err(RuntimeError::new(
            module,
            span,
            format!(
                "cannot cast `any` holding `{}` to `{}`",
                value.type_name(),
                ty
            ),
        ))
    }
}

fn read_window_view(owner: &Rc<std::cell::RefCell<Vec<u8>>>, start: i64, end: i64) -> Option<Value> {
    if start < 0 || end < start || end as u64 > owner.borrow().len() as u64
        || end - start > i64::from(i32::MAX)
    {
        return None;
    }
    Some(Value::memview(Rc::clone(owner), start as usize, (end - start) as usize))
}

#[cfg(test)]
mod read_window_tests {
    use super::*;

    #[test]
    fn checked_window_points_to_the_existing_owner() {
        let data = Rc::new(std::cell::RefCell::new(vec![1, 2, 3, 4]));
        let Value::MemView(view) = read_window_view(&data, 1, 3).unwrap() else {
            panic!("expected the existing MemView representation");
        };
        assert!(Rc::ptr_eq(&view.data, &data));
        assert_eq!((view.offset, view.len), (1, 2));
        data.borrow_mut()[1] = 101;
        assert_eq!(view.data.borrow()[view.offset], 101);
        assert!(read_window_view(&data, 4, 4).is_some());
        assert!(read_window_view(&data, -1, 4).is_none());
        assert!(read_window_view(&data, 1, i64::MAX).is_none());
    }
}

fn pack_record_scalar(kind: ValueFieldKind, value: Value) -> Option<u32> {
    match (kind, value) {
        (ValueFieldKind::Int32, Value::Int(n)) => Some(n as u32),
        (ValueFieldKind::Float32, Value::Float(n)) => Some((n as f32).to_bits()),
        _ => None,
    }
}

fn unpack_record_scalar(kind: ValueFieldKind, bits: u32) -> Option<Value> {
    match kind {
        ValueFieldKind::Int32 => Some(Value::Int(i64::from(bits as i32))),
        ValueFieldKind::Float32 => Some(Value::Float(f64::from(f32::from_bits(bits)))),
        _ => None,
    }
}

fn default_value(ty: &Type) -> Value {
    match ty {
        Type::Void | Type::InlineSum(_) | Type::FixedFieldArray(_) => Value::Void, // no first-class default
        Type::Bool => Value::Bool(false),
        Type::Int(t) => Value::Int(t.wrap(0)),
        Type::Int32x4 => Value::Int32x4(Int32x4::default()),
        Type::Float32x4 => Value::Void, // concrete vectors require an initializer
        Type::UInt(t) => Value::UInt(t.wrap(0)),
        Type::Float(_) => Value::Float(0.0),
        Type::Str => Value::str(""),
        Type::Json => Value::json(serde_json::Value::Null),
        Type::Bytes => Value::bytes(Vec::new()),
        Type::MemView => Value::Void,
        Type::Ptr => Value::Void,
        Type::Array(_) => Value::array(Vec::new()),
        Type::List(_) => Value::list(Vec::new()),
        Type::Map(_, _) => Value::map(Vec::new()),
        Type::Set(_) => Value::set(Vec::new()),
        Type::Queue(_) => Value::queue(std::collections::VecDeque::new()),
        Type::Channel(_) | Type::Task | Type::Cancellation => Value::Void,
        Type::Rc(_) | Type::Arc(_) | Type::Weak(_) | Type::Arena | Type::ArenaRef(_) => {
            Value::Void
        }
        Type::ReadOnlyList(_) => Value::list(Vec::new()),
        Type::ReadOnlyMap(_, _) => Value::map(Vec::new()),
        Type::ReadOnlySet(_) => Value::set(Vec::new()),
        Type::Struct(_) | Type::Enum(_) | Type::PayloadEnum(_) => Value::Void,
        Type::Fn(_, _) => Value::Void,
        Type::Any | Type::TypeParam => Value::Void,
        Type::LitInt(v) => Value::Int(*v),
        Type::LitFloat(bits) => Value::Float(f64::from_bits(*bits)),
        Type::GenericSlot { .. } | Type::Error => Value::Void,
    }
}

// The entry module is a role: a v2 archive can rename its main file. Other
// modules keep the checked source path, never a transient mN index.
pub(crate) fn hot_module(project: &CheckedProject, module: usize) -> Option<&str> {
    (module != project.entry).then(|| project.modules[module].path.as_str())
}

const MAX_HOT_DEPTH: usize = 32;
const MAX_HOT_DEFAULTS: usize = 65_536;

struct HotMigration<'a> {
    previous: &'a CheckedProject,
    next: &'a CheckedProject,
    schemas: crate::hot_schema::Reload<'a>,
    // An address is only an identity within the live source graph. Neither
    // these keys nor the checked type IDs are written into archives.
    copies: HashMap<(usize, Type, Type), Value>,
    dropped: Vec<String>,
    defaults: usize,
}

impl<'a> HotMigration<'a> {
    fn new(
        previous: &'a CheckedProject,
        next: &'a CheckedProject,
        schemas: crate::hot_schema::Reload<'a>,
    ) -> Self {
        Self {
            previous,
            next,
            schemas,
            copies: HashMap::new(),
            dropped: Vec::new(),
            defaults: 0,
        }
    }

    fn migrate_hot_value(
        &mut self,
        prior: &Type,
        ty: &Type,
        old: &Value,
        path: &str,
        depth: usize,
    ) -> Result<Value, String> {
        if depth > MAX_HOT_DEPTH {
            return Err(format!("`{path}`: cyclic or too deeply nested hot state"));
        }
        // Enum slots carry an integer, not their nominal type. Check the
        // variant in both schemas even inside objects and collections.
        if matches!(prior, Type::Enum(_)) || matches!(ty, Type::Enum(_)) {
            if let (Type::Enum(a), Type::Enum(b), Value::Int(code)) = (prior, ty, old) {
                if let (Some(from), Some(to)) = (self.previous.enums.get(a), self.next.enums.get(b))
                {
                    if from.name == to.name
                        && hot_module(self.previous, from.module)
                            == hot_module(self.next, to.module)
                        && from
                            .variants
                            .iter()
                            .find(|v| v.value == *code)
                            .and_then(|v| to.variant(&v.name))
                            .is_some_and(|v| v.value == *code)
                    {
                        return Ok(old.clone());
                    }
                }
            }
            return Err(format!("`{path}`: incompatible hot enum type or variant"));
        }
        let address = match old {
            Value::Obj(v) => Rc::as_ptr(v) as usize,
            Value::Array(v) | Value::List(v) | Value::Set(v) => Rc::as_ptr(v) as usize,
            Value::Map(v) => Rc::as_ptr(v) as usize,
            Value::Queue(v) => Rc::as_ptr(v) as usize,
            Value::Json(v) => Rc::as_ptr(v) as usize,
            Value::Bytes(v) => Rc::as_ptr(v) as usize,
            _ => return self.convert(prior, ty, old, path, depth),
        };
        // Runtime bytes and JSON tags define self-contained snapshot layouts.
        // A typed slot and an erased alias must resolve to the same candidate
        // copy, regardless of which slot is migrated first.
        let (source, target) = match (ty, old) {
            (Type::Bytes | Type::Any | Type::TypeParam, Value::Bytes(_)) => {
                (&Type::Bytes, &Type::Bytes)
            }
            (Type::Json | Type::Any | Type::TypeParam, Value::Json(_)) => (&Type::Json, &Type::Json),
            _ => (prior, ty),
        };
        // A read-only contract restricts access, not ownership. Resolve only
        // the outer view against the actual backing tag, keeping both sets
        // of type arguments so a changed element still has to migrate.
        let storage = |contract: &Type| match (contract, old) {
            (Type::ReadOnlyList(t), Value::Array(_)) => Type::Array(t.clone()),
            (Type::ReadOnlyList(t), Value::List(_)) => Type::List(t.clone()),
            (Type::ReadOnlyMap(k, v), Value::Map(_)) => Type::Map(k.clone(), v.clone()),
            (Type::ReadOnlySet(t), Value::Set(_)) => Type::Set(t.clone()),
            _ => contract.clone(),
        };
        let id = (address, storage(source), storage(target));
        if let Some(copy) = self.copies.get(&id) {
            return Ok(copy.clone());
        }
        // Only completed objects enter the cache. A back-edge fails at the
        // depth bound without leaking a provisional Rc cycle on rejection.
        // Convert the same layout we cache. A view encountered first
        // must not turn an array into a list for its mutable owner.
        let value = self.convert(&id.1, &id.2, old, path, depth)?;
        self.copies.insert(id, value.clone());
        Ok(value)
    }

    fn convert(
        &mut self,
        prior: &Type,
        ty: &Type,
        old: &Value,
        path: &str,
        depth: usize,
    ) -> Result<Value, String> {
        let mismatch = || format!("`{path}`: expected {}, found {}", ty, old.type_name());
        match (ty, old) {
            (Type::Bool, Value::Bool(_)) | (Type::Str, Value::Str(_)) => Ok(old.clone()),
            (Type::Int(t), Value::Int(v)) if *v == t.wrap(*v) => Ok(old.clone()),
            (Type::UInt(t), Value::UInt(v)) if *v == t.wrap(*v) => Ok(old.clone()),
            (Type::Float(FloatTy::F32), Value::Float(v)) if *v == (*v as f32) as f64 => {
                Ok(old.clone())
            }
            (Type::Float(FloatTy::F64), Value::Float(_)) => Ok(old.clone()),
            (Type::Json, Value::Json(v)) => Ok(Value::json(v.borrow().clone())),
            (Type::Bytes, Value::Bytes(v)) => Ok(Value::bytes(v.borrow().clone())),
            (
                Type::Any | Type::TypeParam,
                Value::Void
                | Value::Bool(_)
                | Value::Int(_)
                | Value::UInt(_)
                | Value::Float(_)
                | Value::Str(_),
            ) => Ok(old.clone()),
            (Type::Any | Type::TypeParam, _) => Err(format!(
                "`{path}`: cannot isolate erased hot `{}` state; use a supported declared hot type or reinitialize it",
                old.type_name()
            )),
            (Type::Array(elem), Value::Array(items))
            | (
                Type::List(elem) | Type::ReadOnlyList(elem),
                Value::List(items) | Value::Array(items),
            )
            | (Type::Set(elem) | Type::ReadOnlySet(elem), Value::Set(items)) => {
                let from = match prior {
                    Type::Array(t)
                    | Type::List(t)
                    | Type::ReadOnlyList(t)
                    | Type::Set(t)
                    | Type::ReadOnlySet(t) => t,
                    _ => return Err(mismatch()),
                };
                let borrowed = items.borrow();
                let mut out = Vec::with_capacity(borrowed.len());
                for (index, item) in borrowed.iter().enumerate() {
                    out.push(self.migrate_hot_value(
                        from,
                        elem,
                        item,
                        &format!("{path}[{index}]"),
                        depth + 1,
                    )?);
                }
                Ok(match ty {
                    Type::Array(_) => Value::array(out),
                    Type::Set(_) | Type::ReadOnlySet(_) => Value::set(out),
                    _ => Value::list(out),
                })
            }
            (Type::Queue(elem), Value::Queue(items)) => {
                let Type::Queue(from) = prior else {
                    return Err(mismatch());
                };
                let items = items.borrow();
                let mut out = std::collections::VecDeque::with_capacity(items.len());
                for (index, item) in items.iter().enumerate() {
                    out.push_back(self.migrate_hot_value(
                        from,
                        elem,
                        item,
                        &format!("{path}[{index}]"),
                        depth + 1,
                    )?);
                }
                Ok(Value::queue(out))
            }
            (Type::Map(k, v) | Type::ReadOnlyMap(k, v), Value::Map(entries)) => {
                let (Type::Map(pk, pv) | Type::ReadOnlyMap(pk, pv)) = prior else {
                    return Err(mismatch());
                };
                let borrowed = entries.borrow();
                let mut out = Vec::with_capacity(borrowed.len());
                for (index, (key, value)) in borrowed.iter().enumerate() {
                    let key = self.migrate_hot_value(
                        pk,
                        k,
                        key,
                        &format!("{path}[{index}].<key>"),
                        depth + 1,
                    )?;
                    let value = self.migrate_hot_value(
                        pv,
                        v,
                        value,
                        &format!("{path}[{index}]"),
                        depth + 1,
                    )?;
                    out.push((key, value));
                }
                Ok(Value::map(out))
            }
            (Type::Rc(_), Value::Rc(_))
            | (Type::Arc(_), Value::Arc(_))
            | (Type::Weak(_), Value::WeakRc(_) | Value::WeakArc(_)) => {
                // Cloning shares the old allocation; the tag alone cannot
                // justify a new payload type, even for numeric widening.
                if prior != ty {
                    return Err(format!(
                        "`{path}`: incompatible hot handle type: {prior} -> {ty}"
                    ));
                }
                Ok(old.clone())
            }
            (Type::Arena, Value::Arena(_))
            | (Type::ArenaRef(_), Value::ArenaRef(_)) => Ok(old.clone()),
            (Type::Struct(key), Value::Obj(object)) => {
                self.migrate_object(key, &object.borrow(), path, depth)
            }
            _ => Err(mismatch()),
        }
    }

    fn migrate_object(
        &mut self,
        key: &str,
        old: &Obj,
        path: &str,
        depth: usize,
    ) -> Result<Value, String> {
        let incompatible = || {
            format!(
                "`{path}`: class `{}` was removed or renamed between versions",
                old.name
            )
        };
        let from = self
            .previous
            .structs
            .get(&old.key)
            .ok_or_else(incompatible)?;
        let def = self.next.structs.get(key).ok_or_else(incompatible)?;
        if def.is_value
            || from.name != def.name
            || hot_module(self.previous, from.module) != hot_module(self.next, def.module)
        {
            return Err(incompatible());
        }
        let mut fields = Vec::with_capacity(def.fields.len());
        for (name, fty, annos) in &def.fields {
            let field_path = format!("{path}.{name}");
            let source = match self.schemas.by_class.get(key) {
                Some(mapping) => mapping.sources.get(name.as_str()).copied(),
                None => old.get(name).map(|_| name.as_str()),
            };
            let value = match source {
                Some(prior_name) => {
                    let prior = from.field_type(prior_name).ok_or_else(incompatible)?;
                    let old = old.get(prior_name).ok_or_else(|| {
                        format!("`{field_path}`: missing retained hot field `{prior_name}`")
                    })?;
                    self.migrate_hot_value(prior, fty, old, &field_path, depth + 1)?
                }
                None => self.field_default(fty, annos, &field_path, depth + 1)?,
            };
            fields.push((name.clone(), value));
        }
        for (name, _) in &old.fields {
            let removed = match self.schemas.by_class.get(key) {
                Some(mapping) => !mapping.retained.contains(name.as_str()),
                None => def.field_type(name).is_none(),
            };
            if removed {
                self.dropped.push(name.clone());
            }
        }
        Ok(Value::obj(Obj {
            key: key.to_string(),
            name: def.name.clone(),
            fields,
        }))
    }

    // Implicit construction never invokes a Wang initializer or constructor.
    // The shared budget also bounds a branching graph of newly added types.
    fn field_default(
        &mut self,
        ty: &Type,
        annos: &[Annotation],
        path: &str,
        depth: usize,
    ) -> Result<Value, String> {
        self.defaults += 1;
        if self.defaults > MAX_HOT_DEFAULTS || depth > MAX_HOT_DEPTH {
            return Err(format!(
                "`{path}`: cyclic or excessive hot default expansion"
            ));
        }
        let mut defaults = annos.iter().filter(|a| a.name == "default");
        if let Some(anno) = defaults.next() {
            let literal = match anno.args.as_slice() {
                [AnnoArg::Pos(v)] if defaults.next().is_none() => v,
                [AnnoArg::Named(n, v)] if n == "value" && defaults.next().is_none() => v,
                [AnnoArg::Named(n, AnnoValue::Str(member))]
                    if n == "member" && defaults.next().is_none() =>
                {
                    let Type::Enum(key) = ty else {
                        return Err(format!(
                            "`{path}`: @default(member = ...) requires a regular enum field"
                        ));
                    };
                    // Only a newly constructed field reaches this point. The
                    // checker enforces unique names/codes within this exact
                    // declaration; never search by a display name or number.
                    let variant = self.next.enums.get(key)
                        .filter(|def| def.declared_type() == *ty)
                        .and_then(|def| def.variant(member))
                        .ok_or_else(|| format!(
                            "`{path}`: unknown @default member `{member}` for {ty}"
                        ))?;
                    return Ok(Value::Int(variant.value));
                }
                _ => return Err(format!("`{path}`: expected one @default literal")),
            };
            return value_from_annotation(ty, literal, path);
        }
        match ty {
            Type::Struct(key) => {
                let def = self
                    .next
                    .structs
                    .get(key)
                    .filter(|def| !def.is_value)
                    .ok_or_else(|| format!("`{path}`: no class default for {ty}"))?;
                let mut fields = Vec::with_capacity(def.fields.len());
                for (name, fty, annotations) in &def.fields {
                    let value =
                        self.field_default(fty, annotations, &format!("{path}.{name}"), depth + 1)?;
                    fields.push((name.clone(), value));
                }
                Ok(Value::obj(Obj {
                    key: key.clone(),
                    name: def.name.clone(),
                    fields,
                }))
            }
            Type::Enum(_) => Err(format!(
                "`{path}`: a new enum field has no implicit default"
            )),
            _ => match default_value(ty) {
                Value::Void => Err(format!("`{path}`: no implicit default for {ty}")),
                value => Ok(value),
            },
        }
    }
}

fn value_from_annotation(ty: &Type, literal: &AnnoValue, path: &str) -> Result<Value, String> {
    match (ty, literal) {
        (Type::Bool, AnnoValue::Bool(b)) => Ok(Value::Bool(*b)),
        (Type::Int(t), AnnoValue::Int(i)) if t.wrap(*i) == *i => Ok(Value::Int(*i)),
        (Type::UInt(t), AnnoValue::Int(i)) if *i >= 0 && (*i as u64) <= t.max() => {
            Ok(Value::UInt(*i as u64))
        }
        (Type::Float(t), AnnoValue::Float(_) | AnnoValue::Int(_)) => {
            let value = match literal {
                AnnoValue::Float(v) => *v,
                AnnoValue::Int(i) => *i as f64,
                _ => unreachable!(),
            };
            let value = if *t == FloatTy::F32 {
                (value as f32) as f64
            } else {
                value
            };
            if value.is_finite() {
                Ok(Value::Float(value))
            } else {
                Err(format!("`{path}`: @default literal exceeds {ty}"))
            }
        }
        (Type::Str, AnnoValue::Str(s)) => Ok(Value::str(s.clone())),
        _ => Err(format!(
            "`{path}`: @default literal `{}` does not match field type {}",
            literal.as_string(),
            ty
        )),
    }
}
