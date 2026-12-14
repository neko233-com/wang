## Decisions

- Execute receiver and index exactly once, in source order. Read the extent of the actual checked storage after evaluating both operands. In the VM, produce a typed bounds error and convert to a machine-sized offset only after validation. In native, unsigned comparison against the concrete nonnegative extent covers negative indices before handing them to the original getter.
- The VM only recovers a genuine bounds failure after matching the runtime value to the plan. Cranelift probes only a non-null receiver in a checked frame and keeps the usual C getter, including for nil or unrecorded failures. The length call uses the existing list, bytes and memview operations; a view uses its own extent, never its parent's absolute length.
- Reuse the dynamic opt-in failure record and cleanup edge. Detailed ordinary VM messages and backend C error text stay unchanged. No expansion of writes, caller cancellation, invalid/opaque representations, or alias behavior when a list is concurrently mutated.

## Verification

Use negative, exact-length, empty and largest signed indices; match failed-join/one diagnostic and operand effects. For bytes and a nonzero-offset memview compare valid last indices to exact numeric bytes with a separate view-length rejection.
