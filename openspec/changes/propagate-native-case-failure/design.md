## Context

A checked failure returns from the C runtime to generated code while a case is active. A flag alone lets generated code consume placeholder values, perform more effects or hit a fallback trap.

## Goals / Non-Goals

- Stop synchronous case evaluation before any subsequent argument, store or statement and preserve the first cause.
- Reuse the current file runner and existing typed return and cleanup blocks.
- Do not catch OS faults, unwind through native frames or reinterpret worker-local failure as a synchronous case exit. No cross-platform validation in this phase.

## Decisions

1. Open a fresh failure scope before global initialization. A failed setup jumps directly to reporting without entering the test body. Only the first failure writes the diagnostic.
2. Emit checks only in test images, after fallible operations and before consuming fallback values. Unwind through ordinary generated returns and release initialized owners. Query callbacks must end iteration and release their snapshot before returning to the caller.
3. Keep normal program and worker termination semantics. No longjmp, unsafe frame unwinding or separate child per case. The focused Windows integration harness assigns its own CLI process to a private Job Object, applies a 45-second deadline and terminates the owned job on drop.
4. Rebuild only the tracked freestanding Windows object from the runtime source. Older cached native test images need recompilation.

## File ownership

This change owns the native case paths in `crates/wang-aot/src/{lib.rs,linq.rs,packed_local.rs,runtime.c}`, the freestanding Win64 object, `native_case_tests.rs`, the two affected CLI fixtures and their private process helper, and the native semantics note in `docs/testing.md`. CLI discovery, scheduling, public host ABI and the project-wide plan stay outside this lane.

## Risks / Trade-offs

- Test-only checks add branches; a CLIF regression checks that normal images do not import the new test helpers.
- Checked failure propagation is not isolation from a hung test or platform crash. A CLI fixture deadline is not a user-facing per-test timeout.
- Returning placeholder values could still cause writes if a check were moved. CLIF reachability and VM/native effect markers cover both storage and observable control flow.
