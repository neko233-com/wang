# Focused validation: pattern fractions

This is a plan, not a test report. Use a Windows compiler with the exact
[datetime](../../../crates/wang-core/stdlib/datetime.wang) source embedded.
The healthy [consumer](../../../tests/fixtures/datetime-tenths.wang) does
not consult the clock or load external data.

## Independent integer reference

1. For the first ten rows, print 0 through 9 multiplied by 100.
2. For each input below print three rows, using widths 100, 10 and 1 ms.
   In signed integer arithmetic compute `t - ((t % w + w) % w)`, where
   `t` is the original epoch millisecond and `w` is the width. The fixed
   minute offset cancels because the same value is used for both operations.
   This oracle needs neither a calendar parser nor Wang date helpers.
3. Append 900 for the 05:30 clock with explicit +05:30 offset and a literal
   7 after the tenth. Append 100 for a quoted letter S followed by digit 1.

| Epoch milliseconds | Offset (minutes) |
| ---: | ---: |
| -1001 | 330 |
| -101 | -210 |
| -1 | 0 |
| 0 | 0 |
| 99 | 330 |
| 100 | -210 |
| 901 | 0 |
| 999 | 330 |
| 1001 | -210 |
| 86399999 | 345 |
| 1709210096789 | 480 |

The complete reference is 45 ASCII integer rows in UTF-8, no BOM, LF after
each, 225 bytes. SHA-256:
`2626CCC0DB075C69F9FB643DC5E2DCA1240B443B779287CAA612D39C0818F4C0`.

Static refusal checks only: the one-digit guard must precede the empty-slice
fallback, and the existing end-of-input check still rejects an unmatched tail.
Do not execute any panic examples or a previous binary as part of this group.

## Windows group

Run once under bounded, pre-enrolled process-tree supervision. Preserve
stdout and stderr through EOF and confirm exit 0 and zero remaining members.
Record the actual executable and dependency hashes. Use the following
arguments for the file-specific tests and specification checks:

```powershell
wang test crates/wang-core/stdlib/tests/datetime.test.wang --strict -j 1
wang test crates/wang-core/stdlib/tests/datetime.test.wang --strict --native -j 1
openspec validate parse-datetime-tenths --strict
openspec validate stdlib-datetime --type spec --strict
```

Require all 18 tests in each mode with no skips. Run `wang format . --check`
on exact copies of the module, test and consumer alone. In an empty
directory copy the consumer to `main.wang` and use `wang run main.wang`,
`wang build-lib main.wang -o app.wanglib` and
`wang build main.wang --no-plugins -o out`. Inspect the ABI2 entry and
datetime module bytes and the AMD64 native executable. Move the staged
source aside and run `wang run app.wanglib` in another directory containing
only the archive, with a fresh home. Execute `out/main.exe` directly in
its own directory. Require the independent transcript on all three routes
and no unrelated diagnostics; allow the normal cold installation notice.
Keep the original inputs and output receipts. No cross-platform or broad run.
