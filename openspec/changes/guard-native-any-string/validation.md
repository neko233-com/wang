# Native string assertion gate (pending)

Use the exact candidate with the guard compiled in; never launch a rejected example. On Windows x64, run the focused unit filter in an authorized local batch with locked offline dependencies and debug level zero:

```text
cargo test --locked --offline -j 2 -p wang-aot --lib tests::native_any_string_requires_literal_value_provenance -- --exact --test-threads=1
```

The in-memory matrix checks valid Wang source and lowering only. Every negative case must report `E_NATIVE_ANY_STRING: cannot cast` rather than silently emitting an object, failing the frontend or throwing an unrelated linker error. Do not link or run any such case. For one CLI control, stage `fn main() { let boxed: any = 42; let text = boxed as string; }` in a fresh private main.wang. Require successful `wang check main.wang --json`, then a nonzero `wang build main.wang --no-plugins -o rejected` with that diagnostic and no PE or VM fallback. Do not use a prebuilt object cache.

Use the same pinned candidate CLI for the [healthy program](../../../tests/fixtures/native-any-string.wang), copied verbatim to a different fresh main.wang. No new Types object is required.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified native image>
wang format tests/fixtures/native-any-string.wang --check
openspec validate guard-native-any-string --strict
openspec validate type-system-generics --type spec --strict
```

The ABI 2 archive must contain only the original entry. Move the scratch source away and run the archive from a new directory containing only that package. Verify bin-aot metadata and the actual AMD64 PE32+ header before launching the positive image. All three must emit these bytes, including final LF:

```text
e78cab0041
0
next
static
ok
```

Use a pre-enrolled Windows Job per invocation, a fresh package home, no inherited Wang overrides or plugins, no network. Cap Cargo at 420 seconds, native compilation at 30 seconds and each other action at 20 seconds. Preserve exit status, both byte streams, source and artifact hashes and final Job occupancy; stop on the first mismatch and clean only owned processes. This group does not validate unchecked JSON slot aliases or complete runtime downcast parity.
