## Why

A preserving VM replacement cannot roll back operating-system library initialization or side effects from a foreign function. Checked DLL-bound declarations currently dispatch before the hot initializer host-effect gate.

## What Changes

Reject a checked DLL import reached during provisional preserving initialization before export binding or dispatch. Keep cold and committed calls, declaration checking, sandbox policy, and native lowering unchanged.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: keep checked DLL imports outside a provisional VM generation.

## Impact

The VM returns `E_HOT_RELOAD_UNCOMMITTED_FOREIGN_CALL` for this checked call path. Rust callers using the FFI API directly, raw pointer interfaces, and arbitrary foreign-side-effect rollback are outside this guarantee.
