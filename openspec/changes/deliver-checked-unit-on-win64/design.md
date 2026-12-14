## Context

The shared checker proves a direct consumer capturing Task, channel and optionally one retained Arc. Its only wait is PC 1 at instruction zero, with no prologue or spills. Both current application workers and the in-tree PE linker already use this registration facility.

## Goals / Non-Goals

Keep the existing scheduling, cancellation, descendant drain and generated release paths. No signed-child replay, blocking fallback, synthetic failure on a cycle, additional worker lease or public ABI.

## Decisions

- Require the shared UnitAwait identity proof plus zero mask, single-site layout and a captured Task in slot zero. Direct-start metadata must match the resolved function. Only the native descriptor adds bit 40; the IR and normal mask remain unchanged.
- Runtime admission accepts exactly bit 40 plus the existing slot-zero task mask, checks a single terminal PC, removes only the private bit for normal plan validation, and retains ordinary registry authentication.
- Only the owning worker may consume a frozen Ready, Cancelled or Failed cause. Use the certified-empty final spill lane for the private kind. The compiler obtains the nominal unit tags from checked descriptors. Reject cycle, duplicate, missing, invalid or mismatched deliveries without a Join fallback. The separate release-only callback continues to own retained captures.
- The native lane owns `crates/wang-aot/src/{lib.rs,typed_unit.rs,runtime.c}`, `crates/wang-aot/tests/fixtures/windows_resume_outcome.c` and this change. Runtime object rebuild and typed Wang parity belong to coordinated integration.

## Risks / Trade-offs

The marker requires an updated embedded Win64 runtime and is invalid on unsupported routes. Private C tests cannot prove the frontend, Arc code generation, source archive or final self-linked image. Those gates stay separate from the C probe.
