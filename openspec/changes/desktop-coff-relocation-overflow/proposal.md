## Why
BlackEngine Editor emits a .text overflow marker that the self-linker resolves as symbol 0 (.file).
## What Changes
Decode the extended table count per section; validate the complete range before allocation.
## Capabilities
### Modified Capabilities
- `aot-wang2cpp`: x64 COFF self-linking.
## Impact
No change to Wang APIs, PE base, runtime or non-Windows targets.
