//! Actual checked C Embed entrypoints, with no native workers or external I/O.
use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    mem::size_of,
    ptr,
};

use wang_embed::*;

const LIVE: &str = r#"
    var saved: int64 = 17;
    fn snapshot() -> [int64] { return [saved]; }
    fn current() -> int64 { return saved; }
"#;

const BYTES: &str = r#"
    extern fn mark_effect(value: int64) -> int64;
    var installed: int64 = mark_effect(11);
    fn main() -> byte[] {
        installed = mark_effect(22);
        return Bytes.New(2);
    }
    fn current() -> int64 { return installed; }
"#;

#[derive(Default)]
struct Observation {
    effects: RefCell<Vec<i64>>,
    diagnostics: Cell<usize>,
}

fn integer(i: i64) -> WangValue {
    WangValue {
        kind: WangValueKind::Int as i32,
        i,
        ..WangValue::default()
    }
}

extern "C" fn mark(
    user: *mut c_void,
    args: *const WangValue,
    argc: usize,
    out: *mut WangValue,
) -> i32 {
    if argc != 1 || args.is_null() || out.is_null() {
        return WangStatus::Invalid.as_i32();
    }
    // Synchronous callback, all storage belongs to this live test engine.
    unsafe {
        let value = *args;
        if value.kind != WangValueKind::Int as i32 {
            return WangStatus::Invalid.as_i32();
        }
        let state = &*user.cast::<Observation>();
        state.effects.borrow_mut().push(value.i);
        *out = value;
    }
    WangStatus::Ok.as_i32()
}

extern "C" fn diagnostic(user: *mut c_void, _error: *const WangError) {
    let state = unsafe { &*user.cast::<Observation>() };
    state.diagnostics.set(state.diagnostics.get() + 1);
}

struct Engine(*mut WangEngine);

impl Drop for Engine {
    fn drop(&mut self) {
        wang_embed_shutdown(self.0);
    }
}

impl Engine {
    fn eval(&self, source: &str, out: *mut WangValue) -> i32 {
        wang_embed_eval(self.0, source.as_ptr().cast(), source.len(), out)
    }

    fn call(&self, name: &str) -> WangValue {
        let mut out = integer(-111);
        assert_eq!(
            wang_embed_call(
                self.0,
                ptr::null(),
                0,
                name.as_ptr().cast(),
                name.len(),
                ptr::null(),
                0,
                &mut out,
            ),
            WangStatus::Ok.as_i32(),
            "{name}",
        );
        out
    }

    fn reload_count(&self) -> u64 {
        // This exclusive owned engine is live and no other call is active.
        unsafe { (&*self.0).reload_count() }
    }
}

#[test]
fn eval_refuses_an_explicit_bytes_result_before_installing_but_allows_discard() {
    let state = Observation::default();
    let user = ptr::from_ref(&state).cast_mut().cast();
    let config = WangConfig {
        error_cb: Some(diagnostic),
        error_user: user,
        ..WangConfig::default()
    };
    let mut engine = ptr::null_mut();
    // Exact v1 layout and a separate live output slot.
    assert_eq!(
        unsafe {
            wang_embed_init_checked(
                WANG_EMBED_ABI_VERSION,
                size_of::<WangConfig>(),
                size_of::<WangValue>(),
                size_of::<WangError>(),
                &config,
                &mut engine,
            )
        },
        WangStatus::Ok.as_i32()
    );
    assert!(!engine.is_null());
    let engine = Engine(engine);
    let name = "mark_effect";
    assert_eq!(
        wang_embed_register_host_fn(engine.0, name.as_ptr().cast(), name.len(), Some(mark), user),
        WangStatus::Ok.as_i32()
    );
    assert_eq!(engine.eval(LIVE, ptr::null_mut()), WangStatus::Ok.as_i32());
    assert_eq!(engine.call("snapshot").kind, WangValueKind::Array as i32);
    let held = wang_embed_result_handle(engine.0);
    assert_ne!(held, 0);
    assert_eq!(engine.reload_count(), 0);

    let mut output = integer(73);
    assert_eq!(
        engine.eval(BYTES, &mut output),
        WangStatus::UnsupportedValue.as_i32()
    );
    assert_eq!((output.kind, output.i), (WangValueKind::Int as i32, 73));
    assert!(state.effects.borrow().is_empty());
    assert_eq!(state.diagnostics.get(), 0);
    assert_eq!(engine.reload_count(), 0);
    assert_eq!(wang_embed_result_handle(engine.0), held);
    assert_eq!(
        wang_embed_value_get_index(engine.0, held, 0, &mut output),
        WangStatus::Ok.as_i32()
    );
    assert_eq!((output.kind, output.i), (WangValueKind::Int as i32, 17));
    assert_eq!(engine.call("current").i, 17);

    // The exact same checked Wang body still runs if there is no ABI result.
    assert_eq!(engine.eval(BYTES, ptr::null_mut()), WangStatus::Ok.as_i32());
    assert_eq!(&*state.effects.borrow(), &[11, 22]);
    assert_eq!(state.diagnostics.get(), 0);
    assert_eq!(engine.reload_count(), 1);
    assert_eq!(engine.call("current").i, 22);
    assert_eq!(
        wang_embed_value_release(engine.0, held),
        WangStatus::Ok.as_i32()
    );

    assert_eq!(
        engine.eval("fn main() -> int64 { return 31; }", &mut output),
        WangStatus::Ok.as_i32()
    );
    assert_eq!((output.kind, output.i), (WangValueKind::Int as i32, 31));
}
