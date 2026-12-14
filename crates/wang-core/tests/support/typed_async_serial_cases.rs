// Source variants shared by the checker and the bounded scheduler probes.
// Use only during testing; none of these names or values are compiler inputs.
const SERIAL: &str = include_str!("typed_async_serial.wang.txt");

pub fn full() -> String {
    // Seven additional definitions only used in PC2. They must remain in
    // slots 3..=9 through BOTH waits, while old and delta are replaced.
    let extra = "
    let positive: int32 = seed;
    let negative: int32 = 0 - seed;
    let higher: int32 = seed + 1;
    let lower: int32 = 0 - higher;
    let double: int32 = seed * 2;
    let inverse: int32 = 0 - double;
    let balance: int32 = positive + negative;";
    SERIAL.replace("let first =", &format!("{extra}\n    let first ="))
        .replace("if good {", "let offset: int32 = positive + negative + higher + lower + double + inverse + balance; if good {")
        .replace("y + keep", "y + keep + offset")
}

pub fn sparse() -> String {
    // All three original definitions expire after PC1. Keep a single
    // high slot, not a dense one-value prefix. Seed 4 emits [28, 23].
    let source = SERIAL
        .replace("let first =", "let anchor: int32 = seed + 7; let first =")
        .replace("x > delta", "x > delta + keep - keep");
    let (head, rest) = source.split_once("if good {").unwrap();
    let (_, main) = rest.split_once("fn main()").unwrap();
    format!("{head}out.TrySend(y + anchor);\n}}\n\nfn main(){main}")
}
