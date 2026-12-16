use super::{sync_atoms_bool, sync_atoms_i64};
use crate::{driver::build_sources, BufferHost, CheckedProject, Diagnostic, Value, Vm};
use std::sync::{
    atomic::{AtomicI64, Ordering},
    Arc,
};

struct OwnedAtom {
    id: i64,
    value: Arc<AtomicI64>,
}

impl OwnedAtom {
    fn capture(id: i64) -> Self {
        let value = sync_atoms_i64().lock().unwrap()[&id].clone();
        Self { id, value }
    }
}

impl Drop for OwnedAtom {
    fn drop(&mut self) {
        let mut table = sync_atoms_i64().lock().unwrap();
        if table.get(&self.id).is_some_and(|entry| Arc::ptr_eq(entry, &self.value)) {
            table.remove(&self.id);
        }
    }
}

fn checked(source: &str) -> Arc<CheckedProject> {
    build_sources("main.wang", &[("main.wang".into(), source.into())])
        .unwrap_or_else(|errors| panic!("{source}: {errors:?}"))
}

fn integer(value: &Value) -> i64 {
    match value {
        Value::Int(value) => *value,
        other => panic!("expected int64, found {other:?}"),
    }
}

fn read(vm: &mut Vm<BufferHost>, function: &str) -> i64 {
    integer(&vm.run_function(0, function, Vec::new()).unwrap())
}

fn require_refusal(errors: &[Diagnostic], builtin: &str) {
    let [error] = errors else { panic!("{errors:?}") };
    assert_eq!(error.code.as_deref(), Some("E_HOT_RELOAD_UNCOMMITTED_SYNC"), "{errors:?}");
    let file = error.file.as_ref().unwrap();
    assert!(file.path.ends_with("main.wang"));
    let span = error.span.expect("located atomic operation");
    assert!(file.text[span.start as usize..span.end as usize].starts_with(builtin), "{errors:?}");
    assert!(error.message.contains(builtin), "{errors:?}");
}

const HEADER: &str = r#"
    fn value(reply: json) -> int64 {
        Assert(Json.AsBool(Json.Get(reply, "ok")));
        return Json.AsI64(Json.Get(reply, "value"));
    }
    fn store(id: int64, v: int64) {
        Assert(Json.AsBool(Json.Get(Sys.SyncAtomI64Store(id, v, "release"), "ok")));
    }
    fn load(id: int64) -> int64 {
        return value(Sys.SyncAtomI64Load(id, "acquire"));
    }
    fn probe() -> int64 { return load(handle); }
"#;

#[test]
fn staged_atomic_effects_cannot_change_the_installed_atom() {
    let old = checked(&format!(
        r#"{HEADER}
        fn cold() -> int64 {{
            let id = value(Sys.SyncAtomI64New(7));
            store(id, 11);
            return id;
        }}
        hot var handle: int64 = cold();"#
    ));
    let mut vm = Vm::new(BufferHost::new());
    vm.load(old.clone(), false).unwrap();
    let owned = OwnedAtom::capture(integer(&vm.globals()["m0::handle"]));
    assert_eq!(read(&mut vm, "probe"), 11);

    let bad = checked(&format!(
        r#"{HEADER}
        hot var handle: int64 = 0;
        fn stage() -> int64 {{
            Assert(Json.AsBool(Json.Get(Sys.SyncAtomI64Store(handle, 99, "release"), "ok")));
            Panic("failure after speculative store");
            return 0;
        }}
        let attempted = stage();"#
    ));
    let errors = vm.load(bad, true).expect_err("staged atom mutation must be refused");
    // Observe the shared cell even if the failure was mapped to the wrong
    // diagnostic. The old route returned a failure but left this value at 99.
    assert_eq!(owned.value.load(Ordering::Acquire), 11);
    assert_eq!(read(&mut vm, "probe"), 11);
    require_refusal(&errors, "Sys.SyncAtomI64Store");
    assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
    assert_eq!(vm.reload_count, 0);

    for (builtin, operand) in [("Sys.SyncAtomI64New", "17"), ("Sys.SyncAtomBoolNew", "true")] {
        let bad = checked(&format!(
            "{HEADER}\nhot var handle: int64 = 0; let opened = value({builtin}({operand}));"
        ));
        match vm.load(bad, true) {
            Err(errors) => require_refusal(&errors, builtin),
            Ok(()) => {
                // A regression that actually installs our candidate exposes
                // its own concrete new handle. Retire only that record.
                let id = integer(&vm.globals()["m0::opened"]);
                if builtin == "Sys.SyncAtomI64New" {
                    drop(OwnedAtom::capture(id));
                } else {
                    sync_atoms_bool().lock().unwrap().remove(&id);
                }
                panic!("staged allocation was admitted: {builtin}");
            }
        }
        assert!(Arc::ptr_eq(vm.project().unwrap(), &old));
        assert_eq!(vm.reload_count, 0);
        assert_eq!(owned.value.load(Ordering::Acquire), 11);
    }

    let accepted = checked(&format!(
        r#"{HEADER}
        hot var handle: int64 = 0;
        let observed = load(handle);
        fn initialize_result() -> int64 {{ return observed; }}
        fn committed() -> int64 {{ store(handle, 22); return load(handle); }}"#
    ));
    vm.load(accepted.clone(), true).unwrap();
    assert!(Arc::ptr_eq(vm.project().unwrap(), &accepted));
    assert_eq!(vm.reload_count, 1);
    assert_eq!(read(&mut vm, "initialize_result"), 11);
    assert_eq!(read(&mut vm, "committed"), 22);
    assert_eq!(owned.value.load(Ordering::Acquire), 22);
}
