## Why

The previous typed IR executed expressions, but each backend interpreted statement syntax on its own. Native ranges used signed comparison even for uint64, and the loop variable could overwrite an outer binding.

## What Changes

- Lower checked function bodies to one executable structured statement IR for the VM and Cranelift.
- Carry loop identities, typed range comparison, lexical scopes, and ordered operands in that IR. Read-only CFG inspection projects from the same statement model without changing JSON format.
- Preserve successful/error control flow; reject invalid source in the checker. No syntax, public ABI, runtime ABI, backend, or dependency addition.

## Capabilities

### Modified Capabilities

- foundation: executable typed statement control flow and native range parity.

## Impact

W2: checked function definitions, shared IR/CFG, VM and native code generation. No editors or tooling schemas change. General call expressions and backend-specific unwind remain outside this slice.