## Why

Hot schema migration is in-process only, and ABI value handles / field names are not portable across process and class versions.

## What Changes

Add explicit shallow scalar record schemas and bounded deterministic bytes through two additive Wang embedding calls. Validate the entire record before exposing a detached object. Do not change hot defaults or implicitly restore state.

## Capabilities

### New Capabilities

- `portable-records`: stable numeric data records and strict compatibility at the embedding boundary.

## Impact

No grammar, old ABI layout, archive, or native instruction change. No schema signing, automatic historical registry, persistence store or device support claim.
