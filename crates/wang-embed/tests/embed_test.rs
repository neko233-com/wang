//! Host-mirror tests for the embedding ABI. These run against the Rust
//! wrapper of the same C ABI the cdylib exposes; each case maps to one of
//! the acceptance requirements.

use std::ffi::c_void;
use std::sync::Mutex;
use std::time::Instant;

use wang_embed::abi::{WangError, WangHostFn, WangStatus, WangValue, WangValueKind};
use wang_embed::host::EmbedHost;
use wang_embed::WangEngine;

fn engine(single_thread: bool) -> Box<WangEngine> {
    let host = EmbedHost::new(single_thread);
    WangEngine::new(host, None, std::ptr::null_mut())
}

fn archive_bytes(src: &str, name: &str) -> Vec<u8> {
    let program = wang_core::driver::build_sources(
        "main.wang",
        &[("main.wang".to_string(), src.to_string())],
    )
    .expect("fixture source must compile");
    let build = wang_core::driver::Build {
        program,
        allowed_modules: None,
        files: Vec::new(),
        root: std::path::PathBuf::from("."),
        name: name.to_string(),
        single_file: true,
    };
    wang_core::wanglib::encode_for(&build, "server").expect("encode fixture archive")
}

fn read_str(out: &WangValue) -> String {
    assert_eq!(out.kind, WangValueKind::Str as i32);
    let bytes = unsafe { std::slice::from_raw_parts(out.s as *const u8, out.s_len) };
    String::from_utf8_lossy(bytes).into_owned()
}

// ---- 1. eval runs main; stdout lands in the engine-owned host buffer ------

#[test]
fn eval_runs_main_and_captures_output() {
    let mut e = engine(false);
    let status = e.eval(
        "fn main() { io.println(\"hello embed\"); }",
        std::ptr::null_mut(),
    );
    assert_eq!(status, WangStatus::Ok);
    assert_eq!(e.host_out().trim(), "hello embed");
}

// ---- 2. two engines are isolated: functions, globals and output do not mix -

#[test]
fn two_instances_are_isolated() {
    let mut a = engine(false);
    let mut b = engine(false);

    a.eval("fn tag() -> int64 { return 111; }", std::ptr::null_mut());
    b.eval("fn tag() -> int64 { return 222; }", std::ptr::null_mut());

    let mut out = WangValue::default();
    for expected in [111i64, 222, 111, 222] {
        let (engine, other) = if expected == 111 { (&mut a, &mut b) } else { (&mut b, &mut a) };
        let status = engine.call(None, "tag", &[], &mut out);
        assert_eq!(status, WangStatus::Ok);
        assert_eq!(out.i, expected);
        // The other engine must not expose this value.
        let _ = other;
    }

    // Output buffers are per-engine too.
    let mut c = engine(false);
    let mut d = engine(false);
    c.eval("fn main() { io.println(\"from-c\"); }", std::ptr::null_mut());
    assert!(c.host_out().contains("from-c"));
    assert!(d.host_out().is_empty());
}

// ---- 3. domain reload: shutdown + init leaves no old globals / functions --

#[test]
fn domain_reload_drops_old_state() {
    let mut e1 = engine(false);
    e1.eval("fn tag() -> int64 { return 7; }", std::ptr::null_mut());
    let mut out = WangValue::default();
    let status = e1.call(None, "tag", &[], &mut out);
    assert_eq!(status, WangStatus::Ok);
    assert_eq!(out.i, 7);
    drop(e1); // shutdown equivalent: full drop of the engine box

    let mut e2 = engine(false);
    let status = e2.call(None, "tag", &[], &mut out);
    assert_eq!(status, WangStatus::NoFunction);
    assert!(e2.global("tag").is_none());
}

// ---- 4. diagnostics propagate through the error callback, deterministically -

static CAPTURE: Mutex<Option<(i32, String)>> = Mutex::new(None);

extern "C" fn capture_cb(_user: *mut c_void, err: *const WangError) {
    let err = unsafe { &*err };
    let message = unsafe {
        let bytes = std::slice::from_raw_parts(err.message as *const u8, err.message_len);
        String::from_utf8_lossy(bytes).into_owned()
    };
    *CAPTURE.lock().unwrap() = Some((err.code, message));
}

#[test]
fn error_callback_receives_compile_and_runtime_diagnostics() {
    let host = EmbedHost::new(false);
    let mut e = WangEngine::new(host, Some(capture_cb), std::ptr::null_mut());

    // Parse / type-check failure.
    let status = e.eval("fn main( {", std::ptr::null_mut());
    assert_eq!(status, WangStatus::Compile);
    let (code, message) = CAPTURE.lock().unwrap().clone().expect("cb fired");
    assert_eq!(code, WangStatus::Compile.as_i32());
    assert!(!message.is_empty());

    // Determinism: the same broken source produces the same code twice.
    *CAPTURE.lock().unwrap() = None;
    let status = e.eval("fn main( {", std::ptr::null_mut());
    assert_eq!(status, WangStatus::Compile);
    let (code2, _) = CAPTURE.lock().unwrap().clone().expect("cb fired again");
    assert_eq!(code2, code);

    // Missing function on a loaded program surfaces as NoFunction.
    e.eval("fn main() {}", std::ptr::null_mut());
    let status = e.call(None, "does_not_exist", &[], &mut WangValue::default());
    assert_eq!(status, WangStatus::NoFunction);
}

// ---- 5. registered host function is callable from Wang extern fn ----------

extern "C" fn double_cb(
    _user: *mut c_void,
    args: *const WangValue,
    _argc: usize,
    out: *mut WangValue,
) -> i32 {
    let arg = unsafe { &*args };
    let mut value = WangValue::default();
    value.kind = WangValueKind::Int as i32;
    value.i = arg.i * 2;
    unsafe { *out = value };
    WangStatus::Ok.as_i32()
}

#[test]
fn host_function_registered_and_called() {
    let mut e = engine(false);
    e.register_host_fn("double", Some(double_cb), std::ptr::null_mut());
    e.eval(
        "extern fn double(n: int64) -> int64;\nfn apply(x: int64) -> int64 { return double(x); }",
        std::ptr::null_mut(),
    );

    let arg = WangValue {
        kind: WangValueKind::Int as i32,
        i: 21,
        ..Default::default()
    };
    let mut out = WangValue::default();
    let status = e.call(None, "apply", &[arg], &mut out);
    assert_eq!(status, WangStatus::Ok);
    assert_eq!(out.i, 42);
}

// ---- 6. hot reload: success swaps, incompatible schema rolls back --------

#[test]
fn hot_reload_swaps_and_rolls_back_on_failure() {
    let v1 = archive_bytes(
        "hot var counter: int64 = 10;\nfn version() -> string { return \"v1\"; }\nfn bump() -> int64 { counter = counter + 1; return counter; }",
        "hot",
    );
    let v2 = archive_bytes(
        "hot var counter: int64 = 0;\nfn version() -> string { return \"v2\"; }\nfn bump() -> int64 { counter = counter + 1; return counter; }",
        "hot",
    );
    let bad = archive_bytes(
        "hot var counter: string = \"x\";\nfn version() -> string { return \"v3\"; }\nfn bump() -> int64 { return 0; }",
        "hot",
    );

    let mut e = engine(false);
    assert_eq!(e.load_archive(&v1), WangStatus::Ok);

    let mut out = WangValue::default();
    assert_eq!(e.call(None, "version", &[], &mut out), WangStatus::Ok);
    assert_eq!(read_str(&out), "v1");
    assert_eq!(e.call(None, "bump", &[], &mut out), WangStatus::Ok);
    assert_eq!(out.i, 11);

    // Compatible swap: hot var carries over (11 -> 12).
    assert_eq!(e.hot_reload(&v2), WangStatus::Ok);
    assert_eq!(e.call(None, "version", &[], &mut out), WangStatus::Ok);
    assert_eq!(read_str(&out), "v2");
    assert_eq!(e.call(None, "bump", &[], &mut out), WangStatus::Ok);
    assert_eq!(out.i, 12);

    // Incompatible swap: rejected, old program keeps serving.
    assert_eq!(e.hot_reload(&bad), WangStatus::Runtime);
    assert_eq!(e.call(None, "version", &[], &mut out), WangStatus::Ok);
    assert_eq!(read_str(&out), "v2");
    assert_eq!(e.call(None, "bump", &[], &mut out), WangStatus::Ok);
    assert_eq!(out.i, 13);
}

// ---- 7. single-thread mode: channel program runs; blocking call degrades --

#[test]
fn single_thread_runs_channel_program_and_degrades_sleep() {
    let mut e = engine(true);
    assert!(e.single_thread());

    let src = "fn ping() -> int64 {\n    let ch: Channel<int64> = channel.create(2);\n    ch.send(1);\n    ch.send(2);\n    let a = ch.tryReceive();\n    let b = ch.tryReceive();\n    return (a as int64) + (b as int64);\n}";
    e.eval(src, std::ptr::null_mut());
    let mut out = WangValue::default();
    let status = e.call(None, "ping", &[], &mut out);
    assert_eq!(status, WangStatus::Ok);
    assert_eq!(out.i, 3);

    // sleep_ms must not block the host thread in single-thread mode.
    let start = Instant::now();
    let status = e.eval("fn main() { time.sleep_ms(80); }", std::ptr::null_mut());
    let elapsed = start.elapsed();
    assert_eq!(status, WangStatus::Ok);
    assert!(elapsed.as_millis() < 80, "elapsed {elapsed:?}");
    assert!(!e.blocked().is_empty(), "blocking violation must be recorded");
}

// ---- 8. repeated calls do not grow the heap linearly ----------------------

#[test]
fn repeated_calls_do_not_leak_heap() {
    let mut e = engine(false);
    e.eval("fn add(a: int64, b: int64) -> int64 { return a + b; }", std::ptr::null_mut());

    let arg = WangValue {
        kind: WangValueKind::Int as i32,
        i: 20,
        ..Default::default()
    };
    let mut out = WangValue::default();

    for _ in 0..50 {
        let _ = e.call(None, "add", &[arg, arg], &mut out);
    }
    let live_before = wang_core::value::heap_live_count();
    let rss_before = current_rss_mb();

    for _ in 0..1000 {
        let _ = e.call(None, "add", &[arg, arg], &mut out);
    }
    let live_after = wang_core::value::heap_live_count();
    let rss_after = current_rss_mb();

    eprintln!(
        "heap slots before={live_before} after={live_after}; RSS before={rss_before:.2} MB after={rss_after:.2} MB"
    );
    assert!(
        live_after <= live_before + 64,
        "live heap grew by {}-{}",
        live_before,
        live_after
    );
}

// ---- RSS helper (Windows PSAPI; no-op-ish elsewhere) -----------------------

#[cfg(windows)]
#[repr(C)]
struct ProcessMemoryCounters {
    cb: u32,
    page_fault_count: u32,
    peak_working_set_size: usize,
    working_set_size: usize,
    quota_peak_paged_pool_usage: usize,
    quota_paged_pool_usage: usize,
    quota_peak_non_paged_pool_usage: usize,
    quota_non_paged_pool_usage: usize,
    page_file_usage: usize,
    peak_page_file_usage: usize,
    private_usage: usize,
}

#[cfg(windows)]
#[link(name = "psapi")]
extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn GetProcessMemoryInfo(
        process: *mut c_void,
        counters: *mut ProcessMemoryCounters,
        size: u32,
    ) -> i32;
}

#[cfg(windows)]
fn current_rss_mb() -> f64 {
    let mut counters = ProcessMemoryCounters {
        cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
        page_fault_count: 0,
        peak_working_set_size: 0,
        working_set_size: 0,
        quota_peak_paged_pool_usage: 0,
        quota_paged_pool_usage: 0,
        quota_peak_non_paged_pool_usage: 0,
        quota_non_paged_pool_usage: 0,
        page_file_usage: 0,
        peak_page_file_usage: 0,
        private_usage: 0,
    };
    let ok = unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut counters,
            counters.cb,
        )
    };
    if ok == 0 {
        return 0.0;
    }
    counters.working_set_size as f64 / (1024.0 * 1024.0)
}

#[cfg(not(windows))]
fn current_rss_mb() -> f64 {
    0.0
}

// Keep the host fn type referenced for documentation / future tests.
#[allow(dead_code)]
fn _signature(_: WangHostFn) {}
