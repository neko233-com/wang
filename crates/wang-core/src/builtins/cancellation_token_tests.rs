use super::*;
use crate::{driver::build_sources, BufferHost};

#[test]
fn ordinary_token_lives_only_in_vm_values_transfers_and_active_consumers() {
    let source = r#"
fn make() -> CancellationToken { return Cancel.Token(); }
fn main() {
    let token = Cancellation.Token();
    let alias: CancellationToken = token;
    let erased: any = alias;
    let restored = erased as CancellationToken;
    Assert(Reflect.IsType(restored, "CancellationToken"));
    Assert(!Cancel.IsCancelled(token));
    restored.Cancel();
    Assert(Cancellation.IsCancelled(alias));
    Cancellation.Cancel(token);
    Assert(token.IsCancelled());
    Io.Println("cancelled aliases");
}
"#;
    let project = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(project.clone(), false).unwrap();
    assert_eq!(vm.run().unwrap(), 0);
    assert_eq!(vm.host().take_out(), "cancelled aliases\n");

    let original = vm.run_function(project.entry, "make", vec![]).unwrap();
    let weak = Arc::downgrade(&token_flag_value(&original).unwrap());
    let transfer = SendValue::from_value(&original).unwrap();
    let restored = transfer.clone().into_value();
    assert!(values_equal(&original, &restored));
    assert!(!values_equal(&original, &new_token()));
    assert_eq!(original.display(), restored.display());
    drop(restored);
    drop(original);
    drop(vm);
    assert!(weak.upgrade().is_some(), "only the queued transfer still owns the flag");
    let restored = transfer.into_value();
    let (slot, consumer) = task_slot_parts(
        token_flag_value(&restored), None,
        #[cfg(not(target_arch = "wasm32"))]
        0,
        #[cfg(not(target_arch = "wasm32"))]
        None,
        #[cfg(not(target_arch = "wasm32"))]
        None,
        #[cfg(all(target_os = "windows", target_arch = "x86_64", target_env = "msvc"))]
        false,
    );
    assert!(!consumer.is_cancelled());
    call_token_method("Cancel", &restored, project.entry, Span::default()).unwrap();
    assert!(consumer.is_cancelled());
    drop(restored);
    drop(consumer);
    assert!(weak.upgrade().is_some(), "only the active task state still owns the flag");

    // Publish an unindexed consumer's terminal state, with no worker or
    // scheduler. The drop must not leave a process-table owner behind.
    task_finish_slot(None, Some(slot), None, |_, _| {});
    assert!(weak.upgrade().is_none());

    let bare = Value::obj(Obj {
        key: Obj::TOKEN_KEY.into(),
        name: Obj::TOKEN_KEY.into(),
        fields: vec![("id".into(), Value::Int(1))],
    });
    assert!(token_flag_value(&bare).is_none());
    assert!(SendValue::from_value(&bare).is_err());
}
