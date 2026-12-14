# Verification

- Windows x64 NEKO233 only. Before implementation, real `wang check` rejected `let x = Result.Try(Result.Ok(7));` as unknown `Result`.
- `cargo test --locked --offline -j 3 -p wang-core --test f2_result_try --test f2_inline_result --test f2_scalar_sums`: 13 passed, no failures or ignored cases. Verifies one checked IR operand/two successor edges, exact diagnostic spans, namespace shadowing and conservative scoped-task rejection.
- Built the local CLI with `cargo build --locked --offline -j 3 -p wang-cli`. On the final Wang fixture, `wang format --check`, source VM, packaged `.wanglib` VM, and one default `wang build-bin ... --no-plugins` MZ PE agreed on exact stdout and successful exit. These runs execute all three source checks: pure decimal-pair composition, one left-to-right evaluation and skipped later effects, plus nested Arc refcounts preserved on both Err and success.
- The finite cases include present zero, boolean false/true, signed int8 minimum, original uint16 error maximum, and source tag at bit 16 repacked for the enclosing return at bit 32. Neither mixed Ok widths nor same error type performs a new scalar cast.
- `openspec validate propagate-checked-inline-result --strict` and `git diff --check` passed. No C/Channel/host/ABI changes, independent library or platform tests, or full-suite reruns.
