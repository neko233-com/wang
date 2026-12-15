# Windows verification: checked embedded replies

Tested source `14a6d4aee0cb55afcb587b5619cacbb5d4131bc7` (tree
`f72e1b9cc16f30095c2e22a2b119ef630755c32f`), Windows x64 MSVC, 2026-12-15.
A fresh isolated target used default features, no `WANG_*` overrides, and
test/dev debuginfo 0. The linked Rust host exercised the public C exports and
synchronous callbacks in process. No separate DLL, managed runtime or AOT
application was needed or tested.

```text
cargo test --locked --offline -j 2 -p wang-embed --test callback_returns --message-format=json-render-diagnostics -- --test-threads=1
openspec validate check-embed-callback-results --strict
openspec validate embed-value-handles --type spec --strict
```

One run: **4 passed, 0 failed, 0 ignored, 0 filtered out**. Both offline
OpenSpec checks passed.

- The consumer entered four times but never passed the rejected call. A
  nonzero callback status took precedence over the wrong result kind.
  All four failures left the caller's sentinel and previous result token
  intact. Returning `-128` on visit five completed the consumer once, and
  the original token still yielded `73` before release.
- Two modules shared one registered name but expected different results
  (`uint8` vs `int16`). The declarations swapped on hot reload of an
  in-memory package. Across seven callbacks each call used its selected
  declaration, including refusal of unsigned `256` for `uint8`.
- Direct `float32` replies refused finite overflow, rounded `16_777_217` to
  single precision and preserved signed zeros, signed infinities and NaN.
- Boolean, void and string declarations rejected integer replies. Matching
  replies normalized nonzero to true, returned void and echoed all seven
  UTF-8 bytes of `甲\0乙` with the embedded zero intact.

These checks do not establish arbitrary pointer validity, container result
typing, rollback of earlier effects, re-entry or concurrent engine use.

## Local receipt

Group `w57-callbacks-14a6d4aee0`. Each root entered its own Windows Job
before execution. Cargo PID 91852 exited 0 within 300 s. After the grace
period one unidentified Job member remained; only that Job was stopped.
Both strict checks (PIDs 20944 and 121696) exited 0 within 20 s each without
cleanup. All three roots were waited, both output streams reached EOF, and
each Job ended with zero active processes. Cargo stderr includes three
wang-core warnings; neither strict check wrote stderr.

| Evidence | SHA-256 |
| --- | --- |
| `callback_returns.rs` | `05922D5071071137AE557B2114DDF67CF20C3D04D9CDA90DCF393F829D1670F9` |
| Cargo test executable (AMD64) | `57F2E63875A27C3E49B5C6A4784EBC3EDDC3EC50F305F126CAE5A18EE74DB166` |
| Test dependency file | `9253FE411CFD123944A5E571536541578AC6D15162BB4C046783F1BFD65C1D2D` |
| `compiler-artifact.json` | `8B0BC6B6E004749E96823CC689B8090B11A7BE45F5EE7BEE4453FAAE8C18F329` |
| `focused.out` | `DB677A34CA7717B95396A0E98B1EC063C3A31B381D1A7394332A6628F09F4DF5` |
| `focused.err` | `EB660702D380C5E82059E9B89E0BBF117F0E4D07D8F12D219403724C7AA24ED7` |
| `focused.job.json` | `ED3FE9D83D9F2655EA11CD85CF1D6B96594A455531B87D04C302F79317B2F1AA` |
| `change.job.json` | `BFEAC05875A3270178468285022B264BFA5241AE22A70D3A1ED7002867336DB7` |
| `spec.job.json` | `6EE30245CE576C6B0BD62E447C611A370B0BC62F3C172A6CD41772F80ADE9841` |
