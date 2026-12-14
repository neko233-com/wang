# Verification

- In both prior Windows PE fixtures (take and scalar-only), stdout began `BAD-later`, `BAD-consumer` and `BAD-continuation` after the helper's blocked receive was cancelled. The VM stopped the worker instead. The staged transfer class is shallow; the root scoped Arc baseline checks registered cleanup rather than asserting class reclamation.
- Both permanent fixtures now have exact VM/default self-linked Cranelift stdout `true/false/false/true/true/main-survived` on six lines, exit 0 and empty stderr. A live waiter using a nested Join still prints `37` when its target was cancelled.
- `cargo test -p wang-cli --test fallible_task_parity --locked --offline` passed all four cases in this isolated composition. Scoped tree, terminal state and failure fixtures passed VM and native separately. Explicit hosted Win64 ran the combined take fixture with the same ordered stdout and exit code; strict OpenSpec passed 160/160.
- No C runtime, generated runtime asset, or unchecked callback edge changes.
