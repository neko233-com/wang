use wang_core::json_order::{parse, WangJson};

#[test]
fn strict_parse_and_duplicate_keys() {
    assert_eq!(parse(r#"{"b":0,"a":2,"b":3}"#).unwrap().stringify(), r#"{"b":3,"a":2}"#);
    for text in ["01", "1.", "-.1", "1e9999", "[true,]", "\"\n\"", r#""\udc00""#, r#""\ud800""#] {
        assert!(parse(text).is_err(), "{text}");
    }
    assert!(parse(&"[".repeat(2048)).is_err());
}

#[test]
fn keys_preserve_insertion_order() {
    let v = parse(r#"{"b":1,"a":2}"#).expect("valid json");
    let keys: Vec<&str> = v.keys();
    assert_eq!(keys, vec!["b", "a"], "keys must follow insertion order, not alphabetical");
    assert_eq!(v.get("b"), Some(&WangJson::Int(1)));
    assert_eq!(v.get("a"), Some(&WangJson::Int(2)));
}

#[test]
fn nested_object_array_numbers_and_escapes() {
    let src = r#"{"b":1,"a":2,"nested":{"y":9,"x":8},"tags":["one","two"],"pi":3.14,"flag":true,"quote":"he said \"hi\"","tab":"a\tb","ctrl":"\u001F"}"#;
    let v = parse(src).expect("valid json");

    assert_eq!(v.keys(), vec!["b", "a", "nested", "tags", "pi", "flag", "quote", "tab", "ctrl"]);

    let nested = v.get("nested").expect("nested object");
    assert_eq!(nested.keys(), vec!["y", "x"]);

    let tags = match v.get("tags").expect("tags") {
        WangJson::Array(items) => items,
        other => panic!("tags is array, got {:?}", other),
    };
    assert_eq!(tags.len(), 2);

    assert_eq!(v.get("pi"), Some(&WangJson::Float(3.14)));
    assert_eq!(v.get("flag"), Some(&WangJson::Bool(true)));

    let quote = match v.get("quote").expect("quote") {
        WangJson::Str(s) => s.to_string(),
        other => panic!("quote is string, got {:?}", other),
    };
    assert_eq!(quote, "he said \"hi\"");

    let ctrl = match v.get("ctrl").expect("ctrl") {
        WangJson::Str(s) => s.to_string(),
        other => panic!("ctrl is string, got {:?}", other),
    };
    assert_eq!(ctrl, "\u{001F}");
}

#[test]
fn stringify_round_trip_is_idempotent_and_ordered() {
    let src = r#"{"b" : 1 , "a" : 2 , "nested" : { "y" : 9 , "x" : 8 } }"#;
    let v = parse(src).expect("valid json");
    let once = v.stringify();
    let twice = parse(&once).expect("round-trip valid").stringify();
    assert_eq!(once, twice, "stringify must be idempotent");

    // Canonical compact form keeps textual/insertion order.
    assert_eq!(once, r#"{"b":1,"a":2,"nested":{"y":9,"x":8}}"#);

    // int carries no decimal point; f64 uses shortest round-trip.
    let mixed = parse(r#"{"i":42,"f":1.5}"#).expect("valid json");
    assert_eq!(mixed.stringify(), r#"{"i":42,"f":1.5}"#);
}

#[test]
fn numeric_array_round_trip() {
    let v = parse(r#"{"arr":[1,2,3]}"#).expect("valid json");
    let arr = match v.get("arr").expect("arr") {
        WangJson::Array(items) => items,
        other => panic!("arr is array, got {:?}", other),
    };
    assert_eq!(arr.len(), 3);
    assert_eq!(v.stringify(), r#"{"arr":[1,2,3]}"#);
}

#[test]
fn demo_full_string() {
    let cases = vec![
        r#"{"quote":"he said \"hi\"","arr":[1,2,3]}"#,
        r#"{"tab":"a\tb","arr":[1,2,3]}"#,
        r#"{"emoji":"你好 🎮","arr":[1,2,3]}"#,
        r#"{"ok":true,"arr":[1,2,3]}"#,
        r#"{"quote":"he said \"hi\"","tab":"a\tb","arr":[1,2,3]}"#,
    ];
    for src in cases {
        let v = parse(src);
        println!("{} => {:?}", src, v.as_ref().map(|_| "ok"));
        assert!(v.is_ok(), "failed: {}", src);
    }
}

#[test]
fn non_ascii_passes_through_untouched() {
    let v = parse(r#"{"emoji":"你好 🎮"}"#).expect("valid json");
    assert_eq!(v.stringify(), r#"{"emoji":"你好 🎮"}"#);
}
