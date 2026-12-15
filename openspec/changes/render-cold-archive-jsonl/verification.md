# Focused Windows plan — not yet run

~~~powershell
cargo test --locked --offline -j 2 -p wang-cli --test cold_run_jsonl -- --nocapture
openspec validate render-cold-archive-jsonl --strict
openspec validate tooling-lsp --type spec --strict
~~~

This integration target can share a Cargo command and actual CLI with
other selected targets. No second CLI build is required. Use a disposable
local temporary root and an outer bounded Job. The single test uses the
existing strict `windows_job::Image` guard with 20 s per child, no nested
Git opt-in and no network or application hooks.

- Generate one archive and one plugin-free native image in the fixture.
  Require the native retention report and a real AMD64 PE. Copy just the
  new archive into an independent directory; remove the disposable source
  copy before the first cold run. No older package is used.
- Run four selectors on the source VM, new archive, and same native image.
  No argument returns 0; `exit` returns 7. Both print the success line.
  Verify `Err(0)` differs from `Ok(0)` and a missing value differs from
  `Some(0)`. Assert the live count rises by two and is restored on both
  ordinary return paths. Require one observed operand step on the error
  path and a second step only on success.
- `load` fails during global initialization before stdout. `panic` stops
  inside the operand of `Result.Try`, after the visible prefix and before
  continuation. Both exit 1. Check the existing native text separately;
  VM JSONL must preserve the exact call range, the available stack notes,
  and for the cold archive the synthetic path `src/main.wang`.
- Check the unchanged text banner, a nonexistent archive with no invented
  location, and a compile diagnostic in a separate source-only control.
  There are 17 bounded invocations in all (2 packaging, 12 program controls,
  3 extra controls). No raw pointer, old failing program, malformed package
  or watcher is needed.
- This does not prove general cleanup on fatal termination, task
  cancellation, C unwinding, all error categories or other platforms.
