# Win64 scoped deadline integration gate

This is an isolated source change, not an enabled feature or a PE result. Checker and canonical source are parallel changes; the worker source is `crates/wang-core/tests/support/typed_unit_local_deadline_workers.wang.txt`. No tracked runtime object is regenerated in this lane.

In the combined, compiler-gated checkout, after regenerating the private runtime object via the owning integration lane, run this filter under its Windows process-tree deadline (pwsh 7):

```powershell
$env:WANG_P01_TYPED_ASYNC = '1'
$env:WANG_AOT_CC = $null
cargo test -j 2 -p wang-aot --lib typed_local_deadline:: -- --ignored --test-threads=1
```

The filter covers E2 as the direct control and E3 as the scoped path. The compiler test is not evidence of OS thread retirement.

For the actual Win64 gate, copy the canonical source without edits to an isolated .wang file and build with no plugins; require bin-aot and in-tree PE runtime evidence. Run the PE in a fresh working directory with a private process job. On "timer baseline", record at least two physical threads. Create start-produced-deadline. Expect "deadline prologue" and "scope waiting" exactly once each in either order. Wait up to 10 seconds for the original thread IDs to return with no additions, then create cancel-produced-deadline. Require "scope cancelled and drained", exit 0, no extra output or diagnostic, and no retained process. The source checks both cancellations, no effect, the restored Arc baseline and an independent successful service cancellation. The older standalone verification script targets a different, legacy fixture.

Only source checks (rustfmt for touched modules, parse of lib.rs, diff whitespace, strict OpenSpec validation) are in scope for this lane. TLS/OS allocation fault injection, all-platform validation and production activation are not claimed.

Combined E3 integration: see [the shared Windows evidence](../check-unit-scoped-deadline/verification.md#combined-windows-evidence-e3-only) for the exact tested tree, freestanding COFF, focused lowering check and VM, cold-package and self-linked image controls.
