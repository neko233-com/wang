# Datetime pattern input: Windows x64 gate (pending)

Use a single pinned default CLI containing the exact candidate datetime source. Copy the test and each entry into separate fresh directories with their normal imports. Do not use a previous executable or a source alias to stand in for the built-in package. Before each launch enroll the process in a bounded private Windows Job, keep raw stdout, stderr and exit code, and verify zero active children. Stop on a timeout, crash, fallback, unsupported case, missing receipt or unexpected result.

1. Check formatting on the three changed Wang files. Run `wang test datetime.test.wang --strict -j 1` and `wang test datetime.test.wang --native --strict -j 1` on the [handwritten suite](../../../crates/wang-core/stdlib/tests/datetime.test.wang). Require all 15 cases in each, zero skips and zero unsupported.
2. Use the [pattern fixture](../../../tests/fixtures/datetime-pattern.wang) and the unchanged [example](../../../examples/stdlib_datetime_cron.wang) as separate `main.wang` inputs. For each, run `wang run main.wang`, `wang build-lib main.wang -o app.wanglib` and `wang build main.wang --no-plugins -o native` once. Verify each archive's ABI 2 and exact entry and imports, the pack's `bin-aot` and self-link metadata, and the actual AMD64 PE header. Keep the precise artifact digests.
3. Run the resulting PE directly. For cold VM, place just the archive in a new directory with a fresh Wang home after removing the temporary source copy. Run `wang run app.wanglib`. Compare each successful mode independently with the required bytes, exit 0, no application errors. The cold archive can have its own installation notice. Do not normalize output or silently replace native with VM.
4. The fixture in normal mode asserts exact input → date → text round trips before reporting each row. The example must retain its [five-line baseline](../validate-iso-calendar-fields/verification.md): 86 bytes with LF, SHA-256 `7E322F4B8ED6E4E4689C613605D5B3A6F7C626B6501D4F84046FF1DA3D011A62`. The example protects other consumers; it uses the ISO parser, not the pattern parser.
5. Run strict OpenSpec validation only for `match-datetime-pattern-tokens` and `stdlib-datetime`.

## Independent positive reference

Use .NET's Gregorian dates and explicit offset arithmetic, not Wang's parser or local computer time. The first 24 rows use each first of the month twice, then January 1–7 (Monday to Sunday) three times per day. The first offset is the default supplied by the caller; the second comes from the text. Compare each mode to the same 45-row byte sequence.

```pwsh
$rows = [Collections.Generic.List[string]]::new()
foreach ($month in 1..12) {
    $base = [DateTimeOffset]::new(2024,$month,1,0,0,0,[TimeSpan]::Zero)
    foreach ($offset in 330,-240) {
        $epoch = $base.AddMinutes(-$offset).ToUnixTimeMilliseconds()
        $rows.Add("$($epoch):$offset")
    }
}
foreach ($day in 1..7) {
    $base = [DateTimeOffset]::new(2024,1,$day,0,0,0,[TimeSpan]::Zero)
    foreach ($token in 'EEEE','EEE','E') {
        $rows.Add("$($base.ToUnixTimeMilliseconds()):0")
    }
}
$expected = [Text.Encoding]::ASCII.GetBytes(($rows -join [char]10) + [char]10)
```

## Ordinary parse refusals

Each ASCII selector is one independent process. The fixture constructs the actual text internally so NUL never has to pass through argv. Pass `-- <selector>` to `wang run` or just `<selector>` to the same fixture PE. Reuse the original artifacts and keep source-absent archive runs separate from source runs. Require exit 1, empty stdout and the indicated language diagnostic on stderr. Record exactly which selectors ran in which modes.

| Diagnostic | Representative across all three modes | Additional source VM | Other available controls |
|---|---|---|---|
| `invalid datetime name` | `month` | `day` | `month-case`, `day-short` |
| `invalid datetime weekday` | `eight` | | `zero`, `wide` |
| `invalid datetime literal` | `wrong`, `separator` | `short`, `unclosed`, `space` | `accent` |
| `invalid datetime input length` | `nul` | | `two`, `suffix` |

This is a plan, not evidence of execution. Unrun selectors, unsupported targets and whole-package sweeps are not covered.
