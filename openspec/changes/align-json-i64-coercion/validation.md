# Focused Windows x64 gate (pending)

This is a plan, not evidence of execution. Use only the candidate. Enroll every command in its own bounded Windows Job before it runs. Keep argv, exit, raw stdout/stderr, cleanup and active-count evidence. Abort on fallback, skipped tests, a timeout, a crash, unexpected diagnostics or output, or missing receipts. No previous executable, external service, global installation or broad suite.

## Source and artifact identity

1. In an isolated checkout run `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly` once. Check the six-file raw-byte source marker, new Types object and checked symbol, and unchanged matching FS, Sync and Log objects. Keep line endings intact. Use one default, locked offline CLI build (`cargo build --locked --offline -j 2 -p wang-cli`), isolated target and Wang home, no opt-ins. Pin both the executable and dependency record.
2. Use that pinned CLI for `wang format --check` on the [scalar suite](../../../tests/json_scalar_kinds.test.wang) and [fixture](../../../tests/fixtures/json-as-i64.wang). Stage the files separately, byte for byte, without project hooks. Run `wang test json_scalar_kinds.test.wang --strict -j 1` and `wang test json_scalar_kinds.test.wang --native --strict -j 1`. Require four tests in each, including the existing scalar tags and signed boundary tests; no skips or unsupported cases.
3. Use only the fixture as `main.wang`. Run `wang run main.wang`, `wang build-lib main.wang -o app.wanglib` and `wang build main.wang --no-plugins -o native`. Check ordinary ABI 2, entry/imports, the pack's `bin-aot` and PE retention metadata, and an actual AMD64 PE. Record input, pack, archive, PE and output hashes. Do not use a dev cache or rebuild per selector.
4. Run the PE directly. For cold VM, remove the private staging copy of the source after source runs, then place just the archive in a new directory with a fresh Wang home. Run `wang run app.wanglib`. Verify successful outputs and rejections against independent expectations in each mode. Keep any archive installation notice separate from the application diagnostic.
5. Check only `openspec validate align-json-i64-coercion --strict` and `openspec validate stdlib-serialization --strict` using the installed offline tools.

## Independent expected output

No arguments: require exit 0 and the following twelve ASCII rows, LF after every row. The columns are the free function and method, checked independently; no input is converted through the host's floating parser. The large ID exceeds 2^53. The two ordinary fractional controls are not a floating-point parser or extreme-value test. After the rows, require the final assertion on an unchanged numeric Json.Order lookup (31) and normal exit.

```text
42:42
-7:-7
42:42
0:0
-9223372036854775808:-9223372036854775808
9223372036854775807:9223372036854775807
9007199254740993:9007199254740993
9007199254740993:9007199254740993
-9223372036854775808:-9223372036854775808
9223372036854775807:9223372036854775807
12:12
-12:-12
```

## Ordinary diagnostic controls

Use the same artifacts. Pass one ASCII selector per process (after `--` to `wang run`, directly to the PE). Require exit 1, empty stdout and the exact language message within stderr, not a parse, compilation or transport error. For strings the expected message is "cannot parse " followed by a backtick, the complete bytes below, a closing backtick and " as i64". For other kinds it is `json value is not a number`. Never pass a NUL through argv. Record actual selectors and modes, not just totals.

Run `abc`, `nul`, `overflow`, `bool` and `object` on all three routes. Run `suffix`, `sign`, `missing` and `array` on the source VM only. This is 19 negative processes; the additional four cases do not establish native or archive coverage.

| Selector | Kind and expected bytes |
|---|---|
| `abc` | Parsed string `abc` |
| `suffix` | String ` 12px `, including both spaces |
| `nul` | Parsed string bytes `31 00 32` in hexadecimal |
| `overflow` | String `9223372036854775808` |
| `sign` | String `+` |
| `bool` | Boolean true |
| `missing` | Missing field (JSON null) |
| `object` | Empty object |
| `array` | Empty array |

The gate does not sign off other scalar getters, ordered JSON, new floating syntax, out-of-range or nonfinite float handling, all diagnostic lengths, or other platforms.
