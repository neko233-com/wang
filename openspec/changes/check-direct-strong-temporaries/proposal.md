## Why

Ordinary synchronous Wang calls bind their native parameters without owning
them. A constructor or local clone used only to feed a scalar observer
therefore needs a caller-side owner. The checked Result.Try path already
supplies such a plan; the ordinary path currently supplies no positions.

## What Changes

Share the underlying non-retention check, not the eligibility policy, with
Result.Try. Prove fresh strong positions on resolved direct calls and
extensions and hand only those positions to the existing native scoped
cleanup. Preserve the VM reference behavior, source compatibility and ABI.

## Impact

C01 / ownership-memory. No new syntax, instruction encoding, runtime op,
object file, public layout or archive field. No effect on take, var, task
handoff, foreign entries or arbitrary return aliases.
