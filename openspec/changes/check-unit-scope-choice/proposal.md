## Why

A child observer passed through an immutable local must not detach the child. With two possible parent launch sites, the checker must also prove which callback, cancellation source and captures are live when Receive runs.

## What Changes

- Reuse the checked callback and private single-use admission permission. Prove two exclusive sites and one immediately paired receiver.
- Preserve linked versus token-controlled unlinked parent semantics. Either parent still owns its child and keeps the real Arc capture until cleanup.
- Extract the three original modes without migrating any other subsection of the scope control.

## Capabilities

### Modified Capabilities

- `async-await`: isolated typed Unit bound observer and exclusive launch choice.

## Impact

Windows candidate only. No second language launcher, public ABI, persistent certificate, default switch, nested starter, ancestor conversion or root-failure recovery.
