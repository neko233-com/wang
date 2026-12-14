## Why

Scalar payload width is already separate from the variant bit, but the checker permits one directional full-width Result pair. Signed 64-bit payloads and full-width errors need the same checked internal carrier, not new pair-specific representations.

## What Changes

- Permit bool and signed/unsigned fixed 8-, 16-, 32-, and 64-bit payloads for Option and independently for either Result arm.
- Keep existing checked constructors, direct typed calls, equality, match and Result.Try boundaries; keep existing packed layouts byte-for-byte.

## Capabilities

### Modified Capabilities

- `language-core`: complete the fixed integer scalar sum codec family across both variants.

## Impact

Core type and value codecs, checker and shared editor selection, and targeted CLI parity. No native calling convention change, C, public SIMD, syntax, host/FFI, reflection or aggregate layout change.
