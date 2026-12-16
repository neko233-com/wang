use super::{PayloadCopy, SendValue, Value, MAX_PAYLOAD_DEPTH};

#[test]
fn rejects_a_cyclic_sequence_without_retaining_or_mutating_it() {
    let input = Value::list(vec![]);
    let Value::List(items) = &input else { unreachable!() };
    // One backing can be observed through different sequence tags. Identity,
    // not static shape, decides whether this visit is on its own ancestor path.
    items.borrow_mut().push(Value::Array(items.clone()));
    let result = SendValue::from_value(&input);
    let len = items.borrow().len();
    items.borrow_mut().clear();
    assert_eq!(len, 1);
    assert_eq!(std::rc::Rc::strong_count(items), 1);
    assert_eq!(
        result.unwrap_err(),
        "worker or channel payload contains a cyclic sequence"
    );
    assert!(matches!(SendValue::from_value(&input), Ok(SendValue::List(v)) if v.is_empty()));
}

#[test]
fn copies_each_acyclic_alias_but_bounds_depth_values_and_text() {
    let mut nested = Value::Int(9);
    for _ in 0..MAX_PAYLOAD_DEPTH {
        nested = Value::array(vec![nested]);
    }
    assert!(SendValue::from_value(&nested).is_ok());
    let too_deep = Value::array(vec![nested]);
    assert!(SendValue::from_value(&too_deep).unwrap_err().contains("sequence nesting limit"));

    let shared = Value::list(vec![Value::str("\u{e9}")]);
    let input = Value::array(vec![shared.clone(), shared]);
    let mut exact = PayloadCopy { remaining_values: 5, remaining_text_bytes: 4, ..PayloadCopy::new() };
    let Value::Array(result) = exact.copy(&input).unwrap().into_value() else { unreachable!() };
    let result = result.borrow();
    let [Value::List(left), Value::List(right)] = result.as_slice() else { unreachable!() };
    assert!(!std::rc::Rc::ptr_eq(left, right));
    assert!(matches!(left.borrow().as_slice(), [Value::Str(s)] if s.as_ref() == "\u{e9}"));
    assert!(matches!(right.borrow().as_slice(), [Value::Str(s)] if s.as_ref() == "\u{e9}"));
    assert_eq!((exact.remaining_values, exact.remaining_text_bytes), (0, 0));

    let mut fewer_values = PayloadCopy { remaining_values: 4, ..PayloadCopy::new() };
    assert!(fewer_values.copy(&input).unwrap_err().contains("copied value limit"));
    let mut fewer_bytes = PayloadCopy { remaining_text_bytes: 3, ..PayloadCopy::new() };
    assert!(fewer_bytes.copy(&input).unwrap_err().contains("copied text byte limit"));
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn ordinary_owned_offer_rolls_back_before_admission_when_later_handle_is_borrowed() {
    use crate::{
        driver::build_sources, host::BufferHost,
        scheduler::ordinary_ownership::Ledger,
        value::{CancellationToken, Shared},
        Span, Vm,
    };
    use std::sync::{Arc, Mutex};

    let source = r#"
        fn channel() -> Channel<int64> {
            let data: Channel<int64> = Channel.Create(2);
            return data;
        }
        fn consume(value: Arc<int64>, token: CancellationToken, out: Channel<int64>) {}
        fn main() {}
    "#;
    let program = build_sources("main.wang", &[("main.wang".into(), source.into())]).unwrap();
    let mut vm = Vm::new(BufferHost::new());
    vm.load(program, false).unwrap();
    let channel = vm.run_function(0, "channel", vec![]).unwrap();
    let Value::Obj(object) = &channel else { panic!("ordinary checked channel") };
    let (ledger, entry) = Ledger::test_entry();
    vm.ordinary_owner = Some(entry);

    let kept = Arc::new(Mutex::new(Shared::Int(41)));
    let token = CancellationToken::new(71);
    let token_owner = Arc::downgrade(token.flag());
    let borrowed = object.borrow_mut();
    let result = vm.launch_task(0, Value::fn_ref(0, "consume"),
        vec![Value::Arc(kept.clone()), Value::CancellationToken(token), channel.clone()],
        None, false, false, Span::default());
    drop(borrowed);

    let error = result.expect_err("late borrowed resource must refuse before submission");
    assert!(error.message.contains("payload object is already mutably borrowed"));
    assert!(vm.scheduler.is_none());
    let (reserved, live, events) = ledger.snapshot();
    assert_eq!((reserved, live), (0, 0));
    assert!(events.is_empty());
    assert!(token_owner.upgrade().is_none());
    assert_eq!(Arc::strong_count(&kept), 1, "only the caller's original Arc remains");
    assert!(matches!(&*kept.lock().unwrap(), Shared::Int(41)));

    // Each moved occurrence still spends one value from the old cap.
    let mut budget = PayloadCopy { remaining_values: 1, ..PayloadCopy::new() };
    let SendValue::Arc(moved) = budget.take_worker_input(Value::Arc(kept.clone())).unwrap()
        else { panic!("ordinary strong owner not preserved") };
    assert!(Arc::ptr_eq(&kept, &moved));
    assert!(budget.take_worker_input(Value::Int(3)).unwrap_err().contains("copied value limit"));
}
