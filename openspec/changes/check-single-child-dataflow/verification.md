# S1: checked single-child dataflow — private Windows x64 receipt

On Foshan, the tested source was `9e45bffa51be36de97b527218439ad1d39737710`
on top of `ceec7fcb1e8a278e9937db07e0b331980a743910`. Only the build process
set `WANG_P01_TYPED_ASYNC=1`; no hosted override, runtime opt-in or W3
packet experiment was used. This is not a release or a same-source
flag-off comparison.

## Narrow integration gate

- In a new private checkout use exactly the unchanged E3 runtime set below.
  In an exclusive child of `build/s1-pipeline`, set `WANG_S1_NATIVE_DIR` to
  that child for the build process. From the x64 MSVC
  environment compile the test adapter in this directory with
  `cl /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /std:c11 /TC /c <repo>/crates/wang-aot/tests/fixtures/windows_pipeline_cancel.c /Fos1_cancel.obj`
  and `ml64 /nologo /c /Fos1_chkstk.obj <repo>/crates/wang-aot/src/chkstk.asm`.
  The adapter and stack shim are **never** installed as compiler assets.
- Use `cargo test --locked --offline -j 2` with these arguments; 15/15
  passed in the enabled build:
  - `-p wang-core --test checked_async_child -- --test-threads=1` — 9,
    including 5 structural cases, prior rejection and a static Unit control.
  - `-p wang-core --lib p01_pipeline_ -- --ignored --test-threads=1` — 2.
    A single worker and FIFO barrier covered normal, child cancellation
    after registration but before execution, waiter cancellation before
    consumption, prefix failure before child admission and producer failure.
    The probe checked actual task ownership, the unique waiter, zero user
    spills, no replay, terminal aggregation and pool shutdown. It did not
    inject a synthetic delivery or edit scheduler state.
  - `-p wang-aot --lib linker::typed_pipeline::s1_pipeline_ -- --ignored --test-threads=1`
    — 3, including stale/rebound proof controls and fresh self-linked images.
  - `-p wang-aot --lib typed_child::child_plan_rejects_substituted_producer_binding_and_site -- --ignored --exact`
    — 1.
- Build `cargo build --locked --offline -j 2 -p wang-cli --bin wang` once.
  The variable naming the isolated native directory is read only by the
  producing tests. Clear build-only settings before running Wang programs.
  The normal images were emitted by the compiler's default self-linker from
  each generated source, **not** by the separate cancellation adapter.

## Actual execution

For the three uninstrumented cases, use the sources from the native test's
`ordinary` folder with LF normalization. Execute `wang run <case>.wang`,
`wang build-lib <case>.wang -o cold/<case>.wanglib`, and verify the accepted
ABI 3 archive contains exactly that one source. Move the loose file away
and keep the package metadata sidecar outside `cold`; only the archive
remains there. Run it with `wang run`, then execute the corresponding PE.
The first ready preflight caught the ordinary pack sidecar **before** cold
execution; after moving the sidecar, the gate continued without a duplicate
run. Each row passed on all three paths (9/9), exit 0. Cold stderr adds
exactly the normal one-module installation line before any task diagnostic.

| Case | Normalized stdout | Task stderr | Assertions |
| --- | --- | --- | --- |
| ready | `15\n` | empty | argument 6; successful Join, one delivery |
| failed | `-2\n` | `wang: task panic: division by zero\n` once | child failed, one delivery, parent Failed not Cancelled |
| prefix_failed | empty | same once | prefix fault; no child in VM observation, no delivery, parent Failed not Cancelled |

Separately, the forwarded Win64 test thunk verified the real parent and
producer before calling the runtime's cancellation primitive on the
registered child. The active, uncancelled waiter received exactly one
Cancelled outcome. The parent ultimately joined as cancelled after
release and draining. The isolated `cancel.exe` returned 0 with
`s1-child-cancel-ok\n-1\n` and empty stderr. This does **not** expose or
verify a public Wang operation to cancel a nonescaping signed child.

## Compatibility and cleanup

The exact ready archive gave exit 1, empty stdout and no installation
with each historical reader: E3 ABI 3 rejected in semantic source reproof
(`E_ASYNC_UNPROVEN`, ready.wang:5:1); W28 ABI 2 rejected the ABI before
Wang source parsing. W28 source `check` on a separate copy also exited 1
with empty stdout. Contrary to an initial harness expectation, the first
diagnostic is `variable initializer cannot produce void` at 25:5, then a
void Join at 26:12. Unknown TaskOutcome at 11–13:9 and missing match
coverage follow. These positions were verified against the original
captured diagnostic, not a rerun. No incompatible package was installed.

Each of 22 invocations was assigned to its own Windows kill-on-close Job
before resume. Limits: 45 s for the compiler adapter, 155 s per Cargo
invocation, 25 s to package, 15 s per Wang invocation, 5 s for pipe
drain and cleanup. The C build and first checker build exited successfully
but still had compiler descendants after a 1.8 s grace period. The gate
stopped at these checks, closed only the owned Jobs and carried forward
the already verified outputs. The VM test build, native build and CLI
build each also needed cleanup of one auxiliary. All 22 direct roots
exited and their private Jobs were confirmed empty. No Wang execution
left descendants. No same-source disabled build, retained Unit runtime
suite, full gate or other platform was run here.

## SHA-256

| Input or output | SHA-256 |
| --- | --- |
| typed_async_pipeline.wang.txt (LF, 751 bytes) | 26AA5349644E2B0CA9A45358708F9D53EDCF62FF5EA5E8F12A46B62B5C078D12 |
| enabled CLI | 8E2D48622D832CEC8E24CFC68F387441996B169C608043E7290D02CFD27376F9 |
| E3 reader | C712DE1F12B7E1627F728F0CB4CC4AAB4F8C5EBE5025ECBC06CF221E44016E02 |
| W28 reader | 37891B5767C59772F52B40C3C5AB7148EAFE8330DF018CA25843023FFE95455F |
| runtime-fs | 3796256BB24E28FF51D5AA2F17052441CC1B032FE0C6B8D421B4D7A2B38EDB1C |
| runtime-types | 2C6D46AA034ACF337625B9006596E8C292C17743191B5066A74C383C955B38B2 |
| runtime-sync | 8908CF02FD30469ED2CCE4374DF2F60F76F67A7D1CD75E09217017E0A2CA9EA0 |
| runtime-log | 37B878EEBB53CD8FAE01611EEC5AF4290210DB1DF7A4240CCB9C569418AF8E77 |
| s1_cancel.obj | BB043EA15A2AD3EB42D8E1EF8A63A10EEEFD2654B3FDCC97539D06861CC3122F |
| s1_chkstk.obj | 9DEF72ED82F181D85D2F0A63A6ABA292F4A985A9BDD9BF2DA75560DF8C03A34B |
| ready.wanglib | B0C9DA33EEEB0FE092737A56D31D0EBECA4A6BFAB4D8A3786340CC1DABE68492 |
| failed.wanglib | 52D14F4100141EB6E9384AAAE382B9838CEA785EC9F6A06FCFF6A254D2476559 |
| prefix_failed.wanglib | 40A4F97CD20749B1B55A2BF9C8B60E547D8494562977553E6AF6CCEEA7F0B06A |
| ready.exe | 1D743530CAFEDB760E7B94BC32B484670D9EE0D47ED539DCA4285B633291DDE8 |
| failed.exe | 7691A5341BFBE2DD4B5AA1F70EEEA315D5676D2E418D2D80034F0285F63D3DC8 |
| prefix_failed.exe | 7F3C129CA69DF898B003AFC64D7251C78563D40254459D37C738D3D6111DBA8D |
| cancel.exe | FB1814E52138DAEABBBFBF6E0818CB8E582E08129E016F40A5B78A333B2C2E5B |
