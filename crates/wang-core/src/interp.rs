use std::collections::{BTreeSet, HashMap};
#[cfg(target_arch = "wasm32")]
use std::collections::VecDeque;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::analysis::AnalysisSink;
use crate::ast::*;
use crate::checker::{CheckedProject, FnDef, Res};
use crate::host::Host;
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
}

impl RuntimeError {
    pub fn new(module: usize, span: Span, message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            module,
            span,
            trace: Vec::new(),
            reload: false,
        }
    }

    fn hot_reload() -> Self {
        Self {
            message: "hot reload requested".to_string(),
            module: 0,
            span: Span::default(),
            trace: Vec::new(),
            reload: true,
        }
    }

    pub fn diagnostic(&self, project: &CheckedProject) -> Diagnostic {
        let file = project.modules.get(self.module).map(|m| m.source.clone());
        let mut diag =
            Diagnostic::error(file, self.span, format!("runtime error: {}", self.message));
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

enum Flow {
    Normal,
    Break,
    Continue,
    Return(Value),
}

#[derive(Clone, Debug)]
pub(crate) enum SendValue {
    Void,
    Bool(bool),
    Int(i64),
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
            Value::UInt(v) => SendValue::Int(*v as i64),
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
    cancel: Option<Arc<AtomicBool>>,
}

/// Package imports and builtin namespaces of the checked program, deduplicated and
/// sorted. Used by the runtime capability assertion.
fn referenced_modules(project: &CheckedProject) -> Vec<String> {
    let mut modules: Vec<String> = project
        .resolutions
        .iter()
        .filter_map(|res| match res {
            Res::Builtin { name } => name.split('.').next().map(|ns| ns.to_string()),
            _ => None,
        })
        .collect();
    modules.extend(project.required_capabilities().map(str::to_owned));
    modules.sort();
    modules.dedup();
    modules
}

pub struct Vm<H: Host> {
    project: Option<Arc<CheckedProject>>,
    host: H,
    globals: HashMap<String, Value>,
    mocks: HashMap<String, Value>,
    call_depth: usize,
    profiler: Option<Profiler>,
    profiler_tag: String,
    analysis: Option<AnalysisSink>,
    analysis_stmts: u64,
    pub reload_count: u64,
    reload_slot: Arc<Mutex<Option<Arc<CheckedProject>>>>,
    cancel_flag: Option<Arc<AtomicBool>>,
    rng_state: u64,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fs_grants: Arc<crate::builtins::FsGrants>,
    #[cfg(not(target_arch = "wasm32"))]
    scheduler: Option<Arc<crate::scheduler::Scheduler>>,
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
            profiler: None,
            profiler_tag: "main".to_string(),
            analysis: None,
            analysis_stmts: 0,
            reload_count: 0,
            reload_slot: Arc::new(Mutex::new(None)),
            cancel_flag: None,
            rng_state: seed | 1,
            #[cfg(not(target_arch = "wasm32"))]
            fs_grants: Arc::default(),
            #[cfg(not(target_arch = "wasm32"))]
            scheduler: None,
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
    pub(crate) fn grow_scheduler(&self) {
        if self.in_worker {
            if let Some(scheduler) = &self.scheduler {
                scheduler.grow();
            }
        }
    }

    pub(crate) fn set_cancel_flag(&mut self, flag: Arc<AtomicBool>) {
        self.cancel_flag = Some(flag);
    }

    pub(crate) fn is_cancelled(&self) -> bool {
        self.cancel_flag
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed))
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
    /// checked program; the VM swaps it in at the next statement boundary and
    /// restarts `main`, preserving only `hot var` globals.
    pub fn reload_slot(&self) -> Arc<Mutex<Option<Arc<CheckedProject>>>> {
        self.reload_slot.clone()
    }

    pub fn publish_reload(
        slot: &Arc<Mutex<Option<Arc<CheckedProject>>>>,
        program: Arc<CheckedProject>,
    ) {
        if let Ok(mut pending) = slot.lock() {
            *pending = Some(program);
        }
    }

    fn take_pending_reload(&mut self) -> Option<Arc<CheckedProject>> {
        self.reload_slot
            .lock()
            .ok()
            .and_then(|mut slot| slot.take())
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
        // Check before migrating state or evaluating any initializer.
        if let Some(allowed) = &self.allowed_modules {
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
        let old_project = self.project.clone();
        let old_globals = self.globals.clone();
        let old_reloads = self.reload_count;

        let mut preserved: HashMap<String, Value> = HashMap::new();
        if preserve_hot {
            if let Some(old) = &old_project {
                for (key, global) in &old.globals {
                    if global.hot {
                        if let Some(value) = self.globals.get(key) {
                            preserved.insert(key.clone(), value.clone());
                        }
                    }
                }
            }
        }

        // Code and type metadata are immutable. Each call pins its generation
        // through the project Arc; only state is instantiated per VM.

        let mut globals = HashMap::new();
        let mut preserved_keys: Vec<String> = Vec::new();
        for (key, global) in &project.globals {
            let default = default_value(&global.ty);
            if preserve_hot && global.hot {
                if let Some(old) = preserved.get(key) {
                    let migrated = match old_project.as_deref() {
                        Some(previous) => check_hot_enum(previous, &project, key, &global.ty, old)
                            .and_then(|()| migrate_hot_value(&project, &global.ty, old, &global.name)),
                        None => Err("missing prior hot state".to_string()),
                    };
                    match migrated {
                        Ok(migrated) => {
                            globals.insert(key.clone(), migrated);
                            preserved_keys.push(key.clone());
                            continue;
                        }
                        Err(message) => {
                            // Schema mismatch: reject the whole swap and roll the
                            // VM back to the old project so it keeps serving.
                            self.project = old_project;
                            self.globals = old_globals;
                            self.reload_count = old_reloads;
                            return Err(vec![Diagnostic::error_plain(message)]);
                        }
                    }
                }
            }
            globals.insert(key.clone(), default);
        }

        self.project = Some(project.clone());
        self.globals = globals;
        self.reload_count = old_reloads + u64::from(old_project.is_some());
        #[cfg(target_arch = "wasm32")]
        {
            // Pending Web tasks point at the old project's module/function
            // indices. A reload replaces the project, so drop the old queue.
            self.coroutines.clear();
        }

        let mut init_globals: Vec<_> = project.globals.values().cloned().collect();
        init_globals.sort_by(|a, b| {
            b.module
                .cmp(&a.module)
                .then_with(|| a.span.start.cmp(&b.span.start))
        });
        for global in init_globals {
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
                    self.reload_count = old_reloads;
                    return Err(vec![diag]);
                }
            }
        }
        Ok(())
    }

    pub fn run(&mut self) -> Result<i32, Vec<Diagnostic>> {
        if let Some(sink) = &self.analysis {
            sink.set_heap(crate::value::heap_live_count());
        }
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

    fn run_inner(&mut self) -> Result<i32, Vec<Diagnostic>> {
        loop {
            let Some(project) = self.project.clone() else {
                return Err(vec![Diagnostic::error_plain("no program loaded")]);
            };
            let key = project.main_key().ok_or_else(|| {
                let file = project.modules.get(project.entry).map(|m| m.source.clone());
                vec![Diagnostic::error(
                    file,
                    Span::default(),
                    "no `fn main()` found in the entry module",
                )]
            })?;
            let f = match project.functions.get(&key) {
                Some(f) => f,
                None => {
                    return Err(vec![Diagnostic::error_plain(
                        "internal error: main function is missing",
                    )])
                }
            };
            let args = if f.params.is_empty() {
                Vec::new()
            } else if f.params.len() == 1 {
                let args = self.host.args();
                vec![Value::array(
                    args.into_iter().map(Value::str).collect::<Vec<_>>(),
                )]
            } else {
                return Err(vec![Diagnostic::error_plain(
                    "`main` must take zero parameters or one `[string]` parameter",
                )]);
            };
            let (module, name) = (f.module, f.name.clone());
            match self.call_function(module, &name, args, Span::default()) {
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
        let Some(project) = self.project.clone() else {
            return Err(vec![Diagnostic::error_plain("no program loaded")]);
        };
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
            let previous_cancel = self.cancel_flag.clone();
            self.cancel_flag = task.cancel.clone();
            if let Err(diagnostics) = self.run_function(task.module, &task.name, task.args) {
                let cancelled = task
                    .cancel
                    .as_ref()
                    .is_some_and(|flag| flag.load(Ordering::Relaxed));
                if !cancelled {
                    for diagnostic in diagnostics {
                        let line = format!(
                            "[wang] coroutine `{}` failed: {}\n",
                            task.name, diagnostic.message
                        );
                        self.host().eprint(&line);
                    }
                }
            }
            self.cancel_flag = previous_cancel;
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
        let key = format!("m{}::{}", module, name);
        let project = self.project.clone();
        let f = project.as_ref().and_then(|p| p.functions.get(&key)).ok_or_else(|| {
            RuntimeError::new(module, call_span, format!("unknown function `{}`", name))
        })?;
        if f.is_extern {
            if f.dll.is_some() {
                return crate::ffi::call_dll(f, &args, call_span);
            }
            return self
                .host
                .call_extern(&f.name, &args)
                .map_err(|e| RuntimeError::new(module, call_span, e));
        }
        if f.body.is_none() {
            return Err(RuntimeError::new(
                module,
                call_span,
                format!("function `{}` has no body", name),
            ));
        }
        if self.call_depth >= 512 {
            return Err(RuntimeError::new(
                module,
                call_span,
                "maximum call depth exceeded (possible infinite recursion)",
            ));
        }
        self.call_depth += 1;
        let result = self.invoke(f, args, None);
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
        if self.call_depth >= 512 {
            return Err(RuntimeError::new(
                f.module,
                call_span,
                "maximum call depth exceeded (possible infinite recursion)",
            ));
        }
        self.call_depth += 1;
        let result = self.invoke(f, args, Some(receiver));
        self.call_depth -= 1;
        match result {
            Ok(value) => Ok(value),
            Err(mut err) => {
                err.trace.push(TraceFrame {
                    function: f.name.clone(),
                    module: f.module,
                    span: call_span,
                });
                Err(err)
            }
        }
    }

    fn invoke(
        &mut self,
        f: &FnDef,
        args: Vec<Value>,
        receiver: Option<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut scopes = vec![HashMap::new()];
        if let Some(receiver) = receiver {
            scopes[0].insert("self".to_string(), receiver);
        }
        for (i, (name, _)) in f.params.iter().enumerate() {
            let value = args.get(i).cloned().unwrap_or(Value::Void);
            scopes[0].insert(name.clone(), value);
        }
        let body = f.body.as_ref().unwrap();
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
        let flow_result = self.exec_block(f.module, &mut scopes, body, false);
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
        let flow = flow_result?;
        Ok(match flow {
            Flow::Return(v) => v,
            Flow::Normal => Value::Void,
            Flow::Break | Flow::Continue => {
                return Err(RuntimeError::new(
                    f.module,
                    f.span,
                    "`break`/`continue` escaped a function body",
                ))
            }
        })
    }

    fn exec_block(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        block: &Block,
        push_scope: bool,
    ) -> Result<Flow, RuntimeError> {
        if push_scope {
            scopes.push(HashMap::new());
        }
        let mut result = Flow::Normal;
        for stmt in &block.stmts {
            if self.is_cancelled() {
                if push_scope {
                    scopes.pop();
                }
                return Err(RuntimeError::new(
                    module,
                    block.span,
                    "coroutine cancelled",
                ));
            }
            match self.exec_stmt(module, scopes, stmt)? {
                Flow::Normal => {}
                flow => {
                    result = flow;
                    break;
                }
            }
            if self.analysis.is_some() {
                self.analysis_stmts = self.analysis_stmts.wrapping_add(1);
                if self.analysis_stmts % 16 == 0 {
                    if let Some(sink) = &self.analysis {
                        sink.set_heap(crate::value::heap_live_count());
                    }
                }
            }
        }
        if push_scope {
            scopes.pop();
        }
        Ok(result)
    }

    fn exec_stmt(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        stmt: &Stmt,
    ) -> Result<Flow, RuntimeError> {
        if let Some(program) = self.take_pending_reload() {
            match self.load(program, true) {
                Ok(_) => return Err(RuntimeError::hot_reload()),
                Err(diagnostics) => {
                    let message = diagnostics
                        .first()
                        .map(|d| d.message.clone())
                        .unwrap_or_else(|| "hot reload failed".to_string());
                    self.host.eprint(&format!(
                        "[wang] hot-swap rejected: {}; old module kept serving",
                        message
                    ));
                    // The bad program is discarded; `load` already rolled the
                    // VM back to the old project. Continue the old module.
                }
            }
        }
        match stmt {
            Stmt::Let { name, init, .. } => {
                let value = self.eval(module, scopes, init)?;
                scopes
                    .last_mut()
                    .expect("scope stack is never empty")
                    .insert(name.clone(), value);
                Ok(Flow::Normal)
            }
            Stmt::Assign {
                target,
                op,
                value,
                span,
            } => {
                let target_ty = self.expr_type(target.id);
                let new_value = if *op == AssignOp::Set {
                    self.eval(module, scopes, value)?
                } else {
                    let left = self.eval(module, scopes, target)?;
                    let right = self.eval(module, scopes, value)?;
                    let bin = match op {
                        AssignOp::Add => BinOp::Add,
                        AssignOp::Sub => BinOp::Sub,
                        AssignOp::Mul => BinOp::Mul,
                        AssignOp::Div => BinOp::Div,
                        AssignOp::Mod => BinOp::Mod,
                        AssignOp::Set => unreachable!(),
                    };
                    self.binary_values(module, *span, bin, left, right, &target_ty)?
                };
                self.assign(module, scopes, target, new_value)?;
                Ok(Flow::Normal)
            }
            Stmt::Expr(e) => {
                self.eval(module, scopes, e)?;
                Ok(Flow::Normal)
            }
            Stmt::Spawn { call, span } => {
                self.spawn_coroutine(module, scopes, call, *span)?;
                Ok(Flow::Normal)
            }
            Stmt::If {
                cond,
                then_block,
                else_block,
                ..
            } => {
                let cond_value = self.eval(module, scopes, cond)?;
                if cond_truthy(&cond_value, module, cond.span)? {
                    self.exec_block(module, scopes, then_block, true)
                } else if let Some(else_block) = else_block {
                    self.exec_block(module, scopes, else_block, true)
                } else {
                    Ok(Flow::Normal)
                }
            }
            Stmt::While { cond, body, .. } => {
                loop {
                    self.check_cancelled(module, cond.span)?;
                    let value = self.eval(module, scopes, cond)?;
                    if !cond_truthy(&value, module, cond.span)? {
                        break;
                    }
                    match self.exec_block(module, scopes, body, true)? {
                        Flow::Normal | Flow::Continue => {}
                        Flow::Break => break,
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                    }
                }
                Ok(Flow::Normal)
            }
            Stmt::For {
                var,
                start,
                end,
                body,
                span,
            } => {
                let start_val = self.eval(module, scopes, start)?;
                let end_val = self.eval(module, scopes, end)?;
                let ty = self.expr_type(start.id);
                match ty {
                    Type::UInt(u) => {
                        let mut i = start_val.as_u64().unwrap_or(0);
                        let end = end_val.as_u64().unwrap_or(0);
                        while i < end {
                            self.check_cancelled(module, *span)?;
                            scopes.push(HashMap::new());
                            scopes
                                .last_mut()
                                .unwrap()
                                .insert(var.clone(), Value::UInt(u.wrap(i)));
                            let flow = self.exec_block(module, scopes, body, true)?;
                            scopes.pop();
                            match flow {
                                Flow::Normal | Flow::Continue => {}
                                Flow::Break => break,
                                Flow::Return(v) => return Ok(Flow::Return(v)),
                            }
                            i = i.wrapping_add(1);
                        }
                    }
                    _ => {
                        let mut i = start_val.as_i64().unwrap_or(0);
                        let end = end_val.as_i64().unwrap_or(0);
                        while i < end {
                            self.check_cancelled(module, *span)?;
                            scopes.push(HashMap::new());
                            scopes
                                .last_mut()
                                .unwrap()
                                .insert(var.clone(), Value::Int(i));
                            let flow = self.exec_block(module, scopes, body, true)?;
                            scopes.pop();
                            match flow {
                                Flow::Normal | Flow::Continue => {}
                                Flow::Break => break,
                                Flow::Return(v) => return Ok(Flow::Return(v)),
                            }
                            i = i.wrapping_add(1);
                        }
                    }
                }
                let _ = span;
                Ok(Flow::Normal)
            }
            Stmt::Break(_) => Ok(Flow::Break),
            Stmt::Continue(_) => Ok(Flow::Continue),
            Stmt::Return { value, .. } => {
                let value = match value {
                    Some(e) => self.eval(module, scopes, e)?,
                    None => Value::Void,
                };
                Ok(Flow::Return(value))
            }
            Stmt::Block(block) => self.exec_block(module, scopes, block, true),
        }
    }

    fn spawn_coroutine(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        call: &Expr,
        span: Span,
    ) -> Result<(), RuntimeError> {
        let ExprKind::Call { args, .. } = &call.kind else {
            return Err(RuntimeError::new(
                module,
                span,
                "`wang func` expects a function call",
            ));
        };
        let Res::Fn {
            module: target_module,
            name,
            is_extern,
            dll: _,
        } = self.resolution(call.id)
        else {
            return Err(RuntimeError::new(
                module,
                span,
                "`wang func` currently supports free functions declared in Wang code",
            ));
        };
        if is_extern {
            return Err(RuntimeError::new(
                module,
                span,
                "`wang func` cannot spawn an `extern fn`",
            ));
        }
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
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

    pub(crate) fn launch_task(
        &mut self,
        module: usize,
        function: Value,
        args: Vec<Value>,
        token: Option<Value>,
        span: Span,
    ) -> Result<Value, RuntimeError> {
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
        let (task_id, flag) = crate::builtins::create_task_state(cancel);
        #[cfg(target_arch = "wasm32")]
        {
            let _ = &values;
            self.coroutines.push_back(WebCoroutine {
                module: target.module,
                name: target.name.clone(),
                args,
                task_id: Some(task_id),
                cancel: Some(flag),
            });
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
            scheduler.submit_task(
                program,
                target.module,
                target.name.clone(),
                values,
                task_id,
                flag,
            );
            let _ = args;
        }
        Ok(crate::builtins::task_object(task_id))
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
        match &expr.kind {
            ExprKind::Int(v) => Ok(int_value(*v, &ty)),
            ExprKind::Float(v) => Ok(float_value(*v, &ty)),
            ExprKind::Bool(v) => Ok(Value::Bool(*v)),
            ExprKind::Str(segments) => {
                let mut out = String::new();
                for segment in segments {
                    match segment {
                        StrSeg::Text(text) => out.push_str(text),
                        StrSeg::Expr(inner) => {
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
            ExprKind::Await(inner) => self.eval(module, scopes, inner),
            ExprKind::Match { subject, arms } => {
                let subject = self.eval(module, scopes, subject)?;
                for arm in arms {
                    if !self.match_pattern(module, scopes, &subject, &arm.pattern)? { continue; }
                    if let Some(guard) = &arm.guard {
                        let pass = self.eval(module, scopes, guard)?;
                        if !cond_truthy(&pass, module, guard.span)? { continue; }
                    }
                    return self.eval(module, scopes, &arm.result);
                }
                Err(RuntimeError::new(module, expr.span, "unmatched value in exhaustive match"))
            }
            ExprKind::Unary { op, expr: inner } => {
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
            ExprKind::Binary { op, left, right } => {
                if *op == BinOp::And {
                    let lhs = self.eval(module, scopes, left)?;
                    if !cond_truthy(&lhs, module, left.span)? {
                        return Ok(Value::Bool(false));
                    }
                    let rhs = self.eval(module, scopes, right)?;
                    return Ok(Value::Bool(cond_truthy(&rhs, module, right.span)?));
                }
                if *op == BinOp::Or {
                    let lhs = self.eval(module, scopes, left)?;
                    if cond_truthy(&lhs, module, left.span)? {
                        return Ok(Value::Bool(true));
                    }
                    let rhs = self.eval(module, scopes, right)?;
                    return Ok(Value::Bool(cond_truthy(&rhs, module, right.span)?));
                }
                let lhs = self.eval(module, scopes, left)?;
                let rhs = self.eval(module, scopes, right)?;
                self.binary_values(module, expr.span, *op, lhs, rhs, &ty)
            }
            ExprKind::Range { .. } => Err(RuntimeError::new(
                module,
                expr.span,
                "range expressions are only valid in `for` loops",
            )),
            ExprKind::Call { callee, args } => {
                let res = self.resolution(expr.id);
                match res {
                    Res::Fn {
                        module: target,
                        name,
                        ..
                    } => {
                        let values = self.eval_args(module, scopes, args)?;
                        self.call_function(target, &name, values, expr.span)
                    }
                    Res::Builtin { name } => {
                        let values = self.eval_args(module, scopes, args)?;
                        crate::builtins::call_builtin(self, &name, values, module, expr.span)
                    }
                    Res::Simd { op } => {
                        let values = self.eval_args(module, scopes, op.operands(args))?;
                        crate::builtins::call_simd(op, &values, module, expr.span)
                    }
                    Res::Method { name } => {
                        let ExprKind::Field { base, .. } = &callee.kind else {
                            return Err(RuntimeError::new(
                                module,
                                expr.span,
                                "invalid method call",
                            ));
                        };
                        let receiver = self.eval(module, scopes, base)?;
                        let values = self.eval_args(module, scopes, args)?;
                        crate::builtins::call_method(
                            self, &name, receiver, values, module, expr.span,
                        )
                    }
                    Res::UserMethod { key, owner: _ } => {
                        let ExprKind::Field { base, .. } = &callee.kind else {
                            return Err(RuntimeError::new(
                                module,
                                expr.span,
                                "invalid method call",
                            ));
                        };
                        let receiver = self.eval(module, scopes, base)?;
                        let values = self.eval_args(module, scopes, args)?;
                        self.call_method(&key, receiver, values, expr.span)
                    }
                    Res::Extension {
                        module: target,
                        name,
                    } => {
                        let ExprKind::Field { base, .. } = &callee.kind else {
                            return Err(RuntimeError::new(
                                module,
                                expr.span,
                                "invalid extension call",
                            ));
                        };
                        let receiver = self.eval(module, scopes, base)?;
                        let mut values = vec![receiver];
                        values.extend(self.eval_args(module, scopes, args)?);
                        self.call_function(target, &name, values, expr.span)
                    }
                    Res::InterfaceMethod { method, .. } => {
                        let ExprKind::Field { base, .. } = &callee.kind else {
                            return Err(RuntimeError::new(
                                module,
                                expr.span,
                                "invalid interface method call",
                            ));
                        };
                        let receiver = self.eval(module, scopes, base)?;
                        let runtime_key = match &receiver {
                            Value::Obj(obj) => {
                                let key = obj.borrow().key.clone();
                                format!("{}::{}", key, method)
                            }
                            _ => {
                                return Err(RuntimeError::new(
                                    module,
                                    expr.span,
                                    "interface method receiver is not a class instance",
                                ))
                            }
                        };
                        let values = self.eval_args(module, scopes, args)?;
                        self.call_method(&runtime_key, receiver, values, expr.span)
                    }
                    _ => Err(RuntimeError::new(
                        module,
                        expr.span,
                        "unresolved function call",
                    )),
                }
            }
            ExprKind::Field { base, name } => {
                let res = self.resolution(expr.id);
                if let Res::EnumVariant { value, .. } = &res {
                    return Ok(Value::Int(*value));
                }
                if let Res::Global { module, name } = res {
                    let key = format!("m{}::{}", module, name);
                    return self.globals.get(&key).cloned().ok_or_else(|| {
                        RuntimeError::new(module, expr.span, format!("unknown global `{}`", name))
                    });
                }
                let target = self.eval(module, scopes, base)?;
                match target {
                    Value::Record(bits) => {
                        let Type::Struct(key) = self.expr_type(base.id) else {
                            return Err(RuntimeError::new(module, expr.span, "missing value struct type"));
                        };
                        let field = self.project.as_ref()
                            .and_then(|p| p.structs.get(&key))
                            .filter(|s| s.is_value)
                            .and_then(|s| s.fields.iter().enumerate().find(|(_, (n, _, _))| n == name));
                        match field {
                            Some((i, (_, Type::Int(_), _))) if i < bits.len() => {
                                Ok(Value::Int(i64::from(bits[i] as i32)))
                            }
                            Some((i, (_, Type::Float(FloatTy::F32), _))) if i < bits.len() => {
                                Ok(Value::Float(f64::from(f32::from_bits(bits[i]))))
                            }
                            _ => Err(RuntimeError::new(module, expr.span,
                                format!("invalid value struct field `{name}`"))),
                        }
                    }
                    Value::Obj(obj) => obj.borrow().get(name).cloned().ok_or_else(|| {
                        RuntimeError::new(
                            module,
                            expr.span,
                            format!("object has no field `{}`", name),
                        )
                    }),
                    other => Err(RuntimeError::new(
                        module,
                        expr.span,
                        format!("cannot read field `{}` from `{}`", name, other.type_name()),
                    )),
                }
            }
            ExprKind::Index { base, index } => {
                let target = self.eval(module, scopes, base)?;
                let idx = self.eval(module, scopes, index)?;
                let i = idx.as_i64().unwrap_or(-1);
                match target {
                    Value::Array(items) | Value::List(items) => {
                        let items = items.borrow();
                        if i < 0 || i as usize >= items.len() {
                            return Err(RuntimeError::new(
                                module,
                                expr.span,
                                format!("array index {} out of bounds (length {})", i, items.len()),
                            ));
                        }
                        Ok(items[i as usize].clone())
                    }
                    Value::Bytes(data) => {
                        let d = data.borrow();
                        if i < 0 || i as usize >= d.len() {
                            return Err(RuntimeError::new(
                                module,
                                expr.span,
                                format!("byte[] index {} out of bounds (length {})", i, d.len()),
                            ));
                        }
                        Ok(Value::Int(d[i as usize] as i64))
                    }
                    Value::MemView(view) => {
                        let d = view.data.borrow();
                        if i < 0 || i as usize >= view.len {
                            return Err(RuntimeError::new(
                                module,
                                expr.span,
                                format!(
                                    "memview index {} out of bounds (view length {})",
                                    i, view.len
                                ),
                            ));
                        }
                        Ok(Value::Int(d[view.offset + i as usize] as i64))
                    }
                    other => Err(RuntimeError::new(
                        module,
                        expr.span,
                        format!("cannot index `{}`", other.type_name()),
                    )),
                }
            }
            ExprKind::Array(items) => {
                let mut values = Vec::with_capacity(items.len());
                for item in items {
                    values.push(self.eval(module, scopes, item)?);
                }
                Ok(Value::array(values))
            }
            ExprKind::StructLit { fields, .. } => {
                let res = self.resolution(expr.id);
                let Res::StructCtor { key } = res else {
                    return Err(RuntimeError::new(
                        module,
                        expr.span,
                        "unresolved struct literal",
                    ));
                };
                let project = self.project.clone();
                let def = project.as_ref().and_then(|p| p.structs.get(&key)).ok_or_else(|| {
                    RuntimeError::new(module, expr.span, format!("unknown struct `{}`", key))
                })?;
                let mut values: Vec<(String, Value)> = Vec::new();
                let mut bits = [0u32; 4];
                for (index, (field_name, ty, _)) in def.fields.iter().enumerate() {
                    let value_expr = fields.iter().find(|(n, _)| n == field_name);
                    let value = if let Some((_, e)) = value_expr {
                        self.eval(module, scopes, e)?
                    } else {
                        return Err(RuntimeError::new(
                            module,
                            expr.span,
                            format!("missing field `{}`", field_name),
                        ));
                    };
                    if def.is_value {
                        let slot = bits.get_mut(index).ok_or_else(|| {
                            RuntimeError::new(module, expr.span, "too many value struct fields")
                        })?;
                        *slot = match (ty, value) {
                            (Type::Int(_), Value::Int(n)) => n as u32,
                            (Type::Float(FloatTy::F32), Value::Float(n)) => (n as f32).to_bits(),
                            _ => return Err(RuntimeError::new(module, expr.span,
                                format!("invalid value for field `{field_name}`"))),
                        };
                    } else {
                        values.push((field_name.clone(), value));
                    }
                }
                if def.is_value {
                    return Ok(Value::Record(bits));
                }
                Ok(Value::obj(Obj {
                    key,
                    name: def.name.clone(),
                    fields: values,
                }))
            }
            ExprKind::Cast { expr: inner, .. } => {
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

    fn match_pattern(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        subject: &Value,
        pattern: &MatchPattern,
    ) -> Result<bool, RuntimeError> {
        match pattern {
            MatchPattern::Any => Ok(true),
            MatchPattern::Constant(e) => Ok(values_equal(subject, &self.eval(module, scopes, e)?)),
            MatchPattern::Sequence { items, rest } => {
                let (Value::Array(values) | Value::List(values)) = subject else { return Ok(false) };
                let values = values.borrow();
                if values.len() < items.len() || (rest.is_none() && values.len() != items.len()) {
                    return Ok(false);
                }
                for (i, part) in items.iter().enumerate() {
                    if matches!(part, MatchPattern::Any) { continue; }
                    let at = if rest.is_some_and(|split| i >= split) {
                        values.len() - (items.len() - i)
                    } else { i };
                    if !self.match_pattern(module, scopes, &values[at], part)? { return Ok(false); }
                }
                Ok(true)
            }
        }
    }

    fn eval_args(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        args: &[Expr],
    ) -> Result<Vec<Value>, RuntimeError> {
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.eval(module, scopes, arg)?);
        }
        Ok(values)
    }

    fn assign(
        &mut self,
        module: usize,
        scopes: &mut Vec<HashMap<String, Value>>,
        target: &Expr,
        value: Value,
    ) -> Result<(), RuntimeError> {
        match &target.kind {
            ExprKind::Ident(name) => {
                for scope in scopes.iter_mut().rev() {
                    if let Some(slot) = scope.get_mut(name) {
                        *slot = value;
                        return Ok(());
                    }
                }
                let key = match self.resolution(target.id) {
                    Res::Global { module, name } => format!("m{}::{}", module, name),
                    _ => format!("m{}::{}", module, name),
                };
                if self.globals.contains_key(&key) {
                    self.globals.insert(key, value);
                    Ok(())
                } else {
                    Err(RuntimeError::new(
                        module,
                        target.span,
                        format!("unknown variable `{}`", name),
                    ))
                }
            }
            ExprKind::Field { base, name } => {
                if let Res::Global {
                    module: target_module,
                    name: global_name,
                } = self.resolution(target.id)
                {
                    let key = format!("m{}::{}", target_module, global_name);
                    if self.globals.contains_key(&key) {
                        self.globals.insert(key, value);
                        return Ok(());
                    }
                }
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
                                target.span,
                                format!("object has no field `{}`", name),
                            ))
                        }
                    }
                    other => Err(RuntimeError::new(
                        module,
                        target.span,
                        format!("cannot assign a field of `{}`", other.type_name()),
                    )),
                }
            }
            ExprKind::Index { base, index } => {
                let array = self.eval(module, scopes, base)?;
                let idx = self.eval(module, scopes, index)?;
                let i = idx.as_i64().unwrap_or(-1);
                match array {
                    Value::Array(items) | Value::List(items) => {
                        let mut items = items.borrow_mut();
                        if i < 0 || i as usize >= items.len() {
                            return Err(RuntimeError::new(
                                module,
                                target.span,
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
                                target.span,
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
                                target.span,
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
                        target.span,
                        format!("cannot assign an index of `{}`", other.type_name()),
                    )),
                }
            }
            _ => Err(RuntimeError::new(
                module,
                target.span,
                "expression is not assignable",
            )),
        }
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
                    (Value::Float(a), Value::Float(b)) => a
                        .partial_cmp(b)
                        .ok_or_else(|| RuntimeError::new(module, span, "cannot compare NaN"))?,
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
                Type::Int(int_ty) => {
                    let a = left.as_i64().unwrap_or(0);
                    let b = right.as_i64().unwrap_or(0);
                    let raw = match op {
                        Add => a.wrapping_add(b),
                        Sub => a.wrapping_sub(b),
                        Mul => a.wrapping_mul(b),
                        Div => {
                            if b == 0 {
                                return Err(RuntimeError::new(module, span, "division by zero"));
                            }
                            if a == i64::MIN && b == -1 {
                                i64::MIN
                            } else {
                                a / b
                            }
                        }
                        Mod => {
                            if b == 0 {
                                return Err(RuntimeError::new(module, span, "division by zero"));
                            }
                            if a == i64::MIN && b == -1 {
                                0
                            } else {
                                a % b
                            }
                        }
                        _ => unreachable!(),
                    };
                    Ok(Value::Int(int_ty.wrap(raw)))
                }
                Type::UInt(uint_ty) => {
                    let a = left.as_u64().unwrap_or(0);
                    let b = right.as_u64().unwrap_or(0);
                    let raw = match op {
                        Add => a.wrapping_add(b),
                        Sub => a.wrapping_sub(b),
                        Mul => a.wrapping_mul(b),
                        Div => {
                            if b == 0 {
                                return Err(RuntimeError::new(module, span, "division by zero"));
                            }
                            a / b
                        }
                        Mod => {
                            if b == 0 {
                                return Err(RuntimeError::new(module, span, "division by zero"));
                            }
                            a % b
                        }
                        _ => unreachable!(),
                    };
                    Ok(Value::UInt(uint_ty.wrap(raw)))
                }
                Type::Float(float_ty) => {
                    let a = left.as_f64().unwrap_or(0.0);
                    let b = right.as_f64().unwrap_or(0.0);
                    let raw = match op {
                        Add => a + b,
                        Sub => a - b,
                        Mul => a * b,
                        Div => a / b,
                        Mod => a % b,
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
        Type::Void => matches!(value, Value::Void),
        Type::Bool => matches!(value, Value::Bool(_)),
        Type::Int32x4 => matches!(value, Value::Int32x4(_)),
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
        Type::List(_) | Type::ReadOnlyList(_) => {
            matches!(value, Value::List(_) | Value::Array(_))
        }
        Type::Map(_, _) | Type::ReadOnlyMap(_, _) => matches!(value, Value::Map(_)),
        Type::Set(_) | Type::ReadOnlySet(_) => matches!(value, Value::Set(_)),
        Type::Queue(_) => matches!(value, Value::Queue(_)),
        Type::Channel(_) => match &value {
            Value::Obj(obj) => obj.borrow().name == "Channel",
            _ => false,
        },
        Type::Rc(_) => matches!(value, Value::Rc(_)),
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
        Type::Enum(_) => false, // an erased integer cannot prove its original enum identity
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

fn default_value(ty: &Type) -> Value {
    match ty {
        Type::Void => Value::Void,
        Type::Bool => Value::Bool(false),
        Type::Int(t) => Value::Int(t.wrap(0)),
        Type::Int32x4 => Value::Int32x4(Int32x4::default()),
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
        Type::Struct(_) | Type::Enum(_) => Value::Void,
        Type::Fn(_, _) => Value::Void,
        Type::Any | Type::TypeParam => Value::Void,
        Type::LitInt(v) => Value::Int(*v),
        Type::LitFloat(bits) => Value::Float(f64::from_bits(*bits)),
        Type::Error => Value::Void,
    }
}

// An enum occupies an integer slot. Consult both declaration tables before
// migrating a hot scalar so a renamed or recycled code cannot change meaning.
fn check_hot_enum(
    previous: &CheckedProject,
    next: &CheckedProject,
    key: &str,
    ty: &Type,
    value: &Value,
) -> Result<(), String> {
    let prior = previous.globals.get(key).map(|g| &g.ty);
    match (prior, ty, value) {
        (Some(Type::Enum(a)), Type::Enum(b), Value::Int(code)) => {
            if let (Some(old), Some(new)) = (previous.enums.get(a), next.enums.get(b)) {
                if old.name == new.name && previous.modules[old.module].path == next.modules[new.module].path
                    && old.variants.iter().find(|v| v.value == *code)
                        .and_then(|v| new.variant(&v.name)).is_some_and(|v| v.value == *code)
                {
                    return Ok(());
                }
            }
        }
        (Some(Type::Enum(_)), _, _) | (_, Type::Enum(_), _) => {}
        _ => return Ok(()),
    }
    Err(format!("`{key}`: incompatible hot enum type or variant"))
}

/// Migrate a preserved hot value onto the v2 schema.
///
/// Returns the migrated value on success. `Err` names the exact incompatible
/// slot (`<global>.<field>`) and the expected vs found types; the caller rolls
/// the whole VM back and keeps the old module serving.
fn migrate_hot_value(
    project: &CheckedProject,
    ty: &Type,
    old: &Value,
    path: &str,
) -> Result<Value, String> {
    match (ty, old) {
        (Type::Bool, Value::Bool(_)) => Ok(old.clone()),
        (Type::Enum(key), Value::Int(code)) if project.enums.get(key)
            .is_some_and(|def| def.variants.iter().any(|v| v.value == *code)) => Ok(old.clone()),
        (Type::Int(t), Value::Int(v)) if *v == t.wrap(*v) => Ok(old.clone()),
        (Type::UInt(t), Value::UInt(v)) if *v == t.wrap(*v) => Ok(old.clone()),
        (Type::Float(FloatTy::F32), Value::Float(v)) if *v == (*v as f32) as f64 => {
            Ok(old.clone())
        }
        (Type::Float(FloatTy::F64), Value::Float(_)) => Ok(old.clone()),
        (Type::Str, Value::Str(_)) => Ok(old.clone()),
        (Type::Json, Value::Json(_)) => Ok(old.clone()),
        (Type::Any, _) | (Type::TypeParam, _) => Ok(old.clone()),
        (Type::Array(elem), Value::Array(items)) => {
            let borrowed = items.borrow();
            let mut out = Vec::with_capacity(borrowed.len());
            for item in borrowed.iter() {
                out.push(migrate_hot_value(project, elem, item, path)?);
            }
            Ok(Value::array(out))
        }
        (Type::List(elem), Value::List(items)) | (Type::List(elem), Value::Array(items)) => {
            let borrowed = items.borrow();
            let mut out = Vec::with_capacity(borrowed.len());
            for item in borrowed.iter() {
                out.push(migrate_hot_value(project, elem, item, path)?);
            }
            Ok(Value::list(out))
        }
        (Type::ReadOnlyList(elem), Value::List(items))
        | (Type::ReadOnlyList(elem), Value::Array(items)) => {
            let borrowed = items.borrow();
            let mut out = Vec::with_capacity(borrowed.len());
            for item in borrowed.iter() {
                out.push(migrate_hot_value(project, elem, item, path)?);
            }
            Ok(Value::list(out))
        }
        (Type::Map(k, v), Value::Map(entries)) => {
            let borrowed = entries.borrow();
            let mut out = Vec::with_capacity(borrowed.len());
            for (key, value) in borrowed.iter() {
                let migrated_key = migrate_hot_value(project, k, key, &format!("{path}.<key>"))?;
                let migrated_value = migrate_hot_value(project, v, value, path)?;
                out.push((migrated_key, migrated_value));
            }
            Ok(Value::map(out))
        }
        (Type::ReadOnlyMap(k, v), Value::Map(entries)) => {
            let borrowed = entries.borrow();
            let mut out = Vec::with_capacity(borrowed.len());
            for (key, value) in borrowed.iter() {
                let migrated_key = migrate_hot_value(project, k, key, &format!("{path}.<key>"))?;
                let migrated_value = migrate_hot_value(project, v, value, path)?;
                out.push((migrated_key, migrated_value));
            }
            Ok(Value::map(out))
        }
        (Type::Set(_), Value::Set(_)) | (Type::ReadOnlySet(_), Value::Set(_)) => Ok(old.clone()),
        (Type::Queue(_), Value::Queue(_)) => Ok(old.clone()),
        (Type::Rc(_), Value::Rc(_))
        | (Type::Arc(_), Value::Arc(_))
        | (Type::Weak(_), Value::WeakRc(_) | Value::WeakArc(_))
        | (Type::Arena, Value::Arena(_))
        | (Type::ArenaRef(_), Value::ArenaRef(_)) => Ok(old.clone()),
        (Type::Struct(key), Value::Obj(object)) => {
            migrate_object(project, key, object, path)
        }
        _ => Err(format!(
            "`{path}`: expected {}, found {}",
            ty,
            old.type_name()
        )),
    }
}

/// Field-level migration for a class instance: keep fields that still exist by
/// name, recursively migrate them, fill new fields with the type zero value or
/// their `@default` annotation, and log dropped fields.
fn migrate_object(
    project: &CheckedProject,
    key: &str,
    object: &Rc<RefCell<Obj>>,
    path: &str,
) -> Result<Value, String> {
    let old = object.borrow();
    let Some(def) = project.structs.get(key) else {
        return Err(format!(
            "`{path}`: class `{}` was removed or renamed between versions",
            old.name
        ));
    };
    let mut fields: Vec<(String, Value)> = Vec::new();
    for (name, fty, annos) in &def.fields {
        let migrated = match old.get(name) {
            Some(old_field) => {
                migrate_hot_value(project, fty, old_field, &format!("{path}.{name}"))?
            }
            None if matches!(fty, Type::Enum(_)) => {
                return Err(format!("`{path}.{name}`: a new enum field has no implicit default"));
            }
            None => field_default(fty, annos, &format!("{path}.{name}"))?,
        };
        fields.push((name.clone(), migrated));
    }
    for (name, _) in &old.fields {
        if !def.fields.iter().any(|(n, _, _)| n == name) {
            eprintln!("[wang] hot-swap: dropped field {}", name);
        }
    }
    Ok(Value::obj(Obj {
        key: key.to_string(),
        name: def.name.clone(),
        fields,
    }))
}

/// Zero value for a new field, overridden by a `@default(<literal>)` annotation.
fn field_default(ty: &Type, annos: &[Annotation], path: &str) -> Result<Value, String> {
    let Some(anno) = annos.iter().find(|a| a.name == "default") else {
        return Ok(default_value(ty));
    };
    let literal = anno.args.iter().find_map(|arg| match arg {
        AnnoArg::Pos(value) => Some(value),
        AnnoArg::Named(name, value) if name == "value" => Some(value),
        _ => None,
    });
    let Some(literal) = literal else {
        return Ok(default_value(ty));
    };
    value_from_annotation(ty, literal, path)
}

fn value_from_annotation(
    ty: &Type,
    literal: &AnnoValue,
    path: &str,
) -> Result<Value, String> {
    match (ty, literal) {
        (Type::Bool, AnnoValue::Bool(b)) => Ok(Value::Bool(*b)),
        (Type::Int(_), AnnoValue::Int(i)) => Ok(Value::Int(*i)),
        (Type::UInt(_), AnnoValue::Int(i)) => Ok(Value::UInt(*i as u64)),
        (Type::Float(_), AnnoValue::Float(f)) => Ok(Value::Float(*f)),
        (Type::Float(_), AnnoValue::Int(i)) => Ok(Value::Float(*i as f64)),
        (Type::Str, AnnoValue::Str(s)) => Ok(Value::str(s.clone())),
        _ => Err(format!(
            "`{path}`: @default literal `{}` does not match field type {}",
            literal.as_string(),
            ty
        )),
    }
}
