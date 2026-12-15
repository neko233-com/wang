//! Embedded host: the [`Host`] implementation every [`crate::WangEngine`]
//! owns. All state lives on the engine; there are no process-global mutable
//! tables here.

use std::collections::HashMap;
use std::ffi::c_void;

use wang_core::host::Host;
use wang_core::types::Type;
use wang_core::value::Value;

use crate::abi::{WangHostFn, WangValue};
use crate::values::{borrowed_value, callback_result};

/// One registered native function bound to an `extern fn` declaration.
pub struct HostEntry {
    pub cb: WangHostFn,
    pub user: *mut c_void,
}

pub struct EmbedHost {
    pub out: String,
    pub err: String,
    pub args: Vec<String>,
    pub env_vars: Vec<(String, String)>,
    pub single_thread: bool,
    pub sandbox_root: Option<String>,
    pub allowed_modules: Vec<String>,
    pub registry: HashMap<String, HostEntry>,
    /// Blocking calls that were degraded instead of executed, in single-thread
    /// mode. Read by tests / host diagnostics; never exposed as fatal alone.
    pub blocked: Vec<String>,
}

impl EmbedHost {
    pub fn new(single_thread: bool) -> Self {
        EmbedHost {
            out: String::new(),
            err: String::new(),
            args: Vec::new(),
            env_vars: Vec::new(),
            single_thread,
            sandbox_root: None,
            allowed_modules: Vec::new(),
            registry: HashMap::new(),
            blocked: Vec::new(),
        }
    }

    pub fn register(&mut self, name: String, cb: WangHostFn, user: *mut c_void) {
        self.registry.insert(name, HostEntry { cb, user });
    }
}

impl Host for EmbedHost {
    fn print(&mut self, text: &str) {
        self.out.push_str(text);
    }

    fn eprint(&mut self, text: &str) {
        self.err.push_str(text);
    }

    fn now_ms(&mut self) -> i64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn sleep_ms(&mut self, ms: u64) {
        if self.single_thread {
            // WebGL / single-thread mode must never block the host thread.
            self.blocked
                .push(format!("time.sleep_ms({ms}) degraded: blocked in single-thread mode"));
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(ms));
    }

    fn read_line(&mut self) -> Option<String> {
        // Embedded hosts own their input channel; stdin is never reached.
        None
    }

    fn args(&self) -> Vec<String> {
        self.args.clone()
    }

    fn env(&self, key: &str) -> Option<String> {
        self.env_vars
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    }

    fn call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String> {
        self.call_extern_checked(name, args, &Type::Any)
    }

    fn call_extern_checked(
        &mut self,
        name: &str,
        args: &[Value],
        result: &Type,
    ) -> Result<Value, String> {
        let Some(entry) = self.registry.get(name) else {
            return Err(format!("extern function `{}` is not bound by the embed host", name));
        };
        let Some(cb) = entry.cb else {
            return Err(format!("extern function `{}` has no callback", name));
        };

        // Each string is backed by its own immutable argument, never by a
        // shared growable buffer. An echoed argument is copied below while
        // the original Wang values are still alive.
        let abi_args: Vec<WangValue> = args.iter().map(borrowed_value).collect();

        let mut out = WangValue::default();
        let status = cb(
            entry.user,
            abi_args.as_ptr(),
            abi_args.len(),
            &mut out,
        );
        if status != 0 {
            return Err(format!(
                "host function `{}` returned status {status}",
                name
            ));
        }
        callback_result(result, &out)
            .map_err(|reason| format!("host function `{name}` result expects {result}: {reason}"))
    }
}
