## Planned Windows proof, source-only

Use the exact `main.wang` and `wang.toml` under [csv-plain-without-bytes](../../../tests/fixtures/csv-plain-without-bytes/), plus the exact embedded `csvstream` package. The manifest explicitly denies Bytes. The fixture itself uses no Bytes or Crypto and prints escaped controls through ordinary strings. Build and run it only on the same approved default Windows CLI. A rejection or any output discrepancy fails the proof rather than weakening the policy.

- Source: `wang run .` in a fresh directory with the fixture source and pinned manifest.
- Archive: `wang build-lib . -o app.wanglib`. Assert ordinary ABI 2, exact source bodies for `main.wang` and `deps/pkg0/csvstream.wang`, one `main.wang` → `csvstream` import link, csvstream required, explicit Bytes deny retained. Run `wang run app.wanglib` in a different empty home/directory holding only the archive.
- Native: `wang build . --no-plugins -o native`; inspect the resulting AMD64 PE32+ and run it directly in its own otherwise empty directory. No alternate backend or runtime fallback is evidence.
- Run `openspec validate split-unquoted-csv-records --strict` only when approved. The unchanged [order report](../../../examples/order_report/README.md) can be a separately approved local source control using only the tracked CSV and private output. The focused proof does not execute illegal Wang programs or rely on process time.

Independent reference: take unquoted records using a host CRLF/CR/LF split, ignore only the true EOF tail, then split literal delimiters; quote, scalar limits and error positions use fixed authored cases. The fixture merely displays the result; the host-generated expected bytes below use LF and strict UTF-8. Expected: 432 bytes across 28 lines, SHA-256 86818E2A95E0189EBDD71371D74369B8AC66F8662AC3A86F46A48D40EF85B26C.

```text
mixed:ok:4
row:USD|0001|茶
row:
row:|é|🍵
row:N\0X||
blank:ok:0
bom:ok:0
double-bom:ok:1
row:\uFEFFx
exact:ok:1
row:🍵|x
short:record_too_long:2:2:0
width-first:record_too_long:1:2:0
columns:too_many_columns:1:3:0
crlf:ok:1
row:a
records:too_many_records:2:1:0
late-quote:unexpected_quote:2:1:0
quoted:ok:1
row:a,b|two\r\nlines|e"x
delimiter:ok:2
row:茶|x
row:|
nul-delimiter:ok:1
row:a|b
stream:2:🍵A
tail:ok:1
row:🍵A
```

## W75 integrated verification

A fixture-only manifest adjustment explicitly added its seven required names while retaining `deny = ["Bytes"]`. The same CLI produced source, truly source-free ABI 2 and a no-plugins standalone Win64 PE; all application streams matched the independent 432-byte/28-line SHA256 `86818E2A95E0189EBDD71371D74369B8AC66F8662AC3A86F46A48D40EF85B26C`. Archive policy retains case-sensitive `Bytes`; native pruning metadata intentionally reports `bytes`. The original link succeeded but the first wrapper stopped before PE execution because it expected the archive casing. The unchanged PE then ran once in a fresh directory with exit 0, both streams closed, Active0. Confirmation `8189734C8722471FC3A42106225835966527CAEDFCB836E9CA8C36650E2F610E`. Dedicated and canonical strict passed. No order-report rerun, allocation benchmark, byte grant, or streaming Reader behavior change.
