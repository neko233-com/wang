## Why

Wang can reinterpret binary64 using checked Math intrinsics and already has full-width raw endian fields. Wire-format users need numeric fields without manually composing both. Existing integer-only imports must not acquire a Math requirement.

## What Changes

Expose pure Wang little- and big-endian binary64 numeric readers and writers through opt-in `binary_float`. Preserve fixed-window validation and explicitly distinguish numeric NaN canonicalization from raw uint64 transport.

## Capabilities

### New Capabilities
- `stdlib-binary-float`: checked buffer-backed endian binary64 numeric fields.

## Impact

One declarative builtin registration/catalog entry, Wang source, docs, example and isolated Windows tests. No new primitive or Rust/C codec; legacy raw `binary` source and capability requirements remain unchanged.
