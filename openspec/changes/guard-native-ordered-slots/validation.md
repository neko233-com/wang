# Native ordered-slot gate (pending)

Use only a pinned fresh Windows candidate. The negative matrix is checked and preflighted in memory, never executed. The missing-ticket test removes only the compiler's certificates for a healthy checked program and requires failure before output. No rejected executable may be launched. One shared locked offline default compiler build is sufficient; no new C objects are required for this change.

```text
cargo test --locked --offline -j 2 -p wang-aot --lib -- ordered::tests:: tests::native_any_string_requires_literal_value_provenance --test-threads=1
wang test crates/wang-core/stdlib/tests/json_order.test.wang --strict
wang test crates/wang-core/stdlib/tests/json_order.test.wang --native --strict
wang format tests/fixtures/native-ordered-slots.wang --check
openspec validate guard-native-ordered-slots --strict
openspec validate json-order --type spec --strict
```

Require one shared AOT unit binary and exactly four passing tests from the two selectors. The origin control requires class-only var signatures (six non-class signatures rejected) and checks a real global resolution against four conflicting lexical origins. The preflight matrix also rejects use of a global after local shadowing, a same-named receiver field and a field after a real class var call. No such value is executed. Only the four existing tests belong in each stdlib run. Their expected proof routes are:

1. A literal parse yields a slot. Keys returns a normal array; Has, Get and AsI64 consume the proved object or its children.
2. New yields a slot, literal key/value inputs are encoded, and replacement/removal preserve order. No generic map operations on it.
3. A literal source is stable. Stringify is proved text, so Parse may consume it. Nested Get aliases remain opaque; Keys, Stringify, AsF64 and AsBool have their own checked inputs.
4. The duplicate key, escaped Unicode and integer local use the same proofs. The only write to the literal-initialized string is a checked self-append. The other loop variable is not a trusted input. A reparse uses Stringify directly.

Copy [the consumer](../../../tests/fixtures/native-ordered-slots.wang) unchanged to a private main.wang; use a fresh package home for each invocation. Capture both output streams and process exits with pre-enrolled bounded Jobs. No network, plugins, inherited override or prebuilt developer cache.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified native image>
```

Require one byte-identical entry in ABI 2. Move the private source copy aside, run the package from a new directory containing only the archive, inspect bin-aot metadata and AMD64 PE32+ headers before launching the positive image. All three must match this fixed UTF-8 oracle, final LF included:

```text
{"b":31,"a":true}
31
9
null
null
e78cab00f09f9982
{"x.y":3,"child":{"n":null,"k":"猫\u0000🙂"}}
32
[true,null,2]
"ok"
-7
false
null
```

The fixture also asserts presence vs absence. Do not infer malformed-input diagnostic parity, float formatting parity, safe transmission of arbitrary dynamic values or cross-platform closure from this check. Ordinary parser syntax and non-object errors remain the existing implementations and are not runtime refusal tests in this batch.
