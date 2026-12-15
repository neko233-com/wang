## Why

Compacting a live particle column currently requires scalar reads and writes or an independent second column. The active exclusive window already establishes the single owner needed for overlap-safe copying.

## What Changes

- Add `CopyWithin(dstStart, srcStart, count)` only to an active checked `PackedWrite<float32>`.
- Preserve the existing word representation, owner, extent and storage lifetime; keep the independent-window `CopyFrom` path unchanged.
