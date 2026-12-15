## Context

Checked preserving loads stage a detached graph before installation.
Content reads and class labels consult mutable storage, while the holder
of a cloned Rust value can still have an active borrow.

## Decisions

1. In `interp/hot_snapshot.rs`, acquire a short shared read or return the
   existing migration failure type with the current nested path. Conversion
   in `interp.rs` uses it only where content is already required. Do not
   pre-scan, touch dropped storage or reorder migration failures.
2. Keep the normal class name in a mismatch when available and use a
   stable class label otherwise. Keep non-object labels unchanged.
3. Keep candidate source/span, error code, old-project retention and retry
   on the existing preparation path. No borrow survives in the copy cache.
   Shared readers still permit migration; this is not a concurrency feature.

## Boundaries and checks

`interp/hot_snapshot/tests.rs` isolates unavailable reads and naming on
stand-alone cells. Healthy VM loads exercise shared readers only, including
object aliases and a collection view. No end-to-end exclusive-borrow VM
case and no general guarantee for other VM operations, explicit handles,
external effects or host mutation of values. Document the host obligation
in `docs/hot-reload.md`. Revert this scoped change as a unit if needed.
