## Why

Checked scalar Option can distinguish absence from zero, but its original packed word has no place for a tag beside a full uint64. Reserving a payload value would silently lose a real data word.

## What Changes

Support explicit and inferred `Option<uint64>` in the same ordinary checked local/function/match scope. Keep the payload and presence separate in VM and Windows native; preserve all previous packed shapes and reject wider Results and external escapes.

## Capabilities

### Modified Capabilities
- `language-core`: one full-width optional scalar specialization with the checked inline-sum carrier.

## Impact

Checked shape/constructor, VM value, Win64 internal native call and match/equality lowering, and the existing editor hover projection. No parser, general-container ABI, C runtime, hot/host/plugin ABI or concurrency changes.
