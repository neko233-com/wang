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
    assert!(matches!(SendValue::from_value(&input), Ok(SendValue::Array(v)) if v.is_empty()));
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
    let [Value::Array(left), Value::Array(right)] = result.as_slice() else { unreachable!() };
    assert!(!std::rc::Rc::ptr_eq(left, right));
    assert!(matches!(left.borrow().as_slice(), [Value::Str(s)] if s.as_ref() == "\u{e9}"));
    assert!(matches!(right.borrow().as_slice(), [Value::Str(s)] if s.as_ref() == "\u{e9}"));
    assert_eq!((exact.remaining_values, exact.remaining_text_bytes), (0, 0));

    let mut fewer_values = PayloadCopy { remaining_values: 4, ..PayloadCopy::new() };
    assert!(fewer_values.copy(&input).unwrap_err().contains("copied value limit"));
    let mut fewer_bytes = PayloadCopy { remaining_text_bytes: 3, ..PayloadCopy::new() };
    assert!(fewer_bytes.copy(&input).unwrap_err().contains("copied text byte limit"));
}
