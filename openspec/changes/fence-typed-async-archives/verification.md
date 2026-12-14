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
