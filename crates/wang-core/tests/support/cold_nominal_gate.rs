pub const FORMS: [(&str, &str, &str); 3] = [
    ("quiet()", "5", "2"),
    ("false", "number()", "2"),
    ("false", "5", "number()"),
];

pub fn setup(gate: &str, field: &str, argument: &str) -> String {
    format!(
        "fn quiet() -> bool {{ return false; }}
         fn number() -> int32 {{ return 2; }}
         let gate = {gate};
         class Conditional implements Reader {{
             bias: int32;
             fn sample(offset: int32) -> int32 {{
                 if (gate) {{ return later.Len(); }}
                 return self.bias + offset;
             }}
             fn width() -> int32 {{ return self.bias; }}
         }}
         var current: Reader = ready;
         fn inspect() -> int32 {{
             current = new Conditional {{ bias: {field} }};
             return current.sample({argument});
         }}
         let result = inspect();"
    )
}

pub fn insert(original: &str, setup: &str) -> String {
    let anchor = "let early = ready.sample(2);";
    assert_eq!(original.matches(anchor).count(), 1);
    original.replace(anchor, &format!("{setup}\n{anchor}"))
}
