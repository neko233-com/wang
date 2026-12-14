# Windows x64 MSVC verification

Both offline builds use the actual `build-bin . --backend native --no-plugins --incremental --profile dev` entry, DPAPI, receipt checks and in-tree PE linkage. The detached proof source had one test-only hard-coded cache basename change to a fresh random private namespace. The default user cache was not accessed by either proof CLI; the proof-owned receipt and empty directory were individually verified and removed. No override is shipped.

| Sequential invocation | Before | With canonical policy |
|---|---|---|
| First build | codegen | codegen |
| Unchanged repeat | hit | hit |
| Only reordered and duplicated base/profile names | codegen | hit |
| Repeat of reordered policy | hit | hit |
| Added real grant (unused name) | not run | codegen |
| Denied referenced module | not run | rejected before lookup |

Each successful CLI invocation used a fresh output directory. All generated COFF objects had SHA-256 `63E39C5A6886E33386C0DF2807B2F75D337335DD2A7A7B7071FFECE8FE5A9769`; all relinked PEs had SHA-256 `2CA6437673EA161E1B7FAED0A58A7615A1D7F08622283A2BAF16A18DD00AFD4F` and ran `cache-value=42`. Log messages confirmed codegen skips on hits. Changing the effective deny set to exclude referenced `Io` failed `E_MODULE_DENIED` before code generation, created no output, and did not change the receipt. This small fixture does not establish an end-to-end latency threshold.

The test-only baseline image SHA-256 was `725AA6EC827B2F3A67A1EB172C65A91BBDBCD8CCF668ED800228FF2FF657A9E9`; the test-only fixed image was `F42ADD3DF461EC66CE06BD71CD7DA52AD5C475D719C8E4015451E3616E669054`. `cargo test --locked --offline -p wang-aot --lib native_cache::tests -- --nocapture` passed all four targeted tests: root/dependency policy equality, actual dependency membership change, exact warmed COFF and relinking, and existing source/interface/profile/lock/pruning/toolchain invalidation. Both strict scoped OpenSpec checks and staged diff checks passed.
