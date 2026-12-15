## Why

Patching part of a local byte buffer currently requires a copy or a raw view
that can escape. A read-only window already supplies a checked half-open
range and lexical call boundary, but cannot express a store.

## What Changes

- Add `Bytes.WithWriteWindow` with a fresh-owner check and a verified writer.
- Lower the resolved call to the existing descriptor in the VM and Win64.
- Keep ordinary raw views, copied slices, read windows and the ABI distinct.

## Capabilities

### Modified Capabilities

- `language-core`: synchronous exclusive byte-window calls.

## Impact

Checker, mandatory ownership, checked calls, VM and native lowering.
No new runtime entry, public handle, archive field or compiler option.
