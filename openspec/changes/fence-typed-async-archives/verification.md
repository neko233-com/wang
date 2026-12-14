# Foshan: pre-existing reader, not the new compiler

Windows x64, existing default CLI SHA-256
`18D92CF70A2DDCBF92940DC32CC018C888821906C3DD458AEF23F35E40886836`,
verified before and after. Two isolated invocations of `wang run <file>.wanglib`
used private Windows Jobs with a 15-second per-process deadline. Both direct
processes exited; each Job was checked empty during cleanup.

Each image was the bytes `WANGLIB\x01` followed by UTF-8 JSON. The baseline was:

```json
{"format":"wanglib/1","abi":2,"name":"probe","version":"1","entry":"main.wang","files":[{"name":"main.wang","source":"fn main() { Io.Println(\"abi2\"); }"}]}
```

1. ABI 2 without any additional fields: exit 0, stdout `abi2\n`, stderr
   `[wanglib] installed probe v1 (1 module(s), entry main.wang)`.
2. Set `abi` to 3 and replace the Wang source with the deliberately malformed
   `fn main(`. Exit 1, empty stdout. Apart from the file path the **only**
   diagnostic was:
   ```text
   .wanglib ABI 3 is not supported by this runtime (expected ABI 2); rebuild it with `wang build-lib`
   ```
   There was no source parser diagnostic or installation banner.

These are hand-constructed compatibility probes, not evidence of a typed
producer. The integration group is `cargo test --locked --offline -j 2 -p wang-core --test typed_async_archive`
on each candidate. For the separate Windows execution comparison, use
`crates/wang-core/tests/support/typed_async_archive.wang` (expected stdout
`7\n`), with the original loose source absent for the cold load. No full
suite, other platform or production sign-off is claimed.

## Foshan Windows x64 integrated receipts — private activation only

- Combined source `295dcde3beca7a8524e68ce137c5bc109f97f21c`. The reviewed runtime COFF built with MSVC SHA-256 `666df4c32d607498c63ed7aaab6dc9f905494fa5dca30a5658713b9edaa466f6`.
- With the compile-time guard enabled, targeted checker (4), archive (3) and VM/scheduler (4) tests passed. The same fixture ran as source VM, cold ABI 3 after moving the source away, and actual default self-linked Windows PE: raw normalized stdout `7\n` in all three. A known flag-off CLI rejected the emitted ABI 3 before parsing or installation.
- The same source rebuilt without the guard: scheduler 3 passed and 1 expected guard-only test ignored, archive 3 passed, real generated ABI 2 produced `7\n`, and emitted experimental ABI 3 was rejected. Legacy join/workers still passed on source VM and default Win64 PE; 128 parked frames left actual thread identities unchanged in each mode.
- Additional tests-only SHA `1f1f77d3c6bfe0ce5750865bccbb5d9eb52b79a1` adds and passes three guarded CLI regressions (signed extremes/order, child failure delivery and parent error, explicit hosted refusal) and one AOT proof (reject substituted producer/binding/site). Each owned process was reaped; no new Wang process remained.
- No whole-repository or cross-platform test, public activation, or broad typed-task compatibility is proven. Re-run the retained continuation fixtures against the eventual cutover, and still cover full cross-path cancellation and migration before a default enable decision.
