## Why

A frame can already hold a read-only velocity column and an exclusive position column. A nested operation needs to isolate one active sector of the already borrowed position range; taking a second direct owner loan or exposing the backing is not an acceptable workaround.

## What Changes

Permit one direct write-to-write reborrow through the existing `WriteSpan(start, count)` spelling in a strictly nested block. The caller can compute relative operands from the parent, then only the child is active. Restore the parent after the child block; other owners are not changed.

## Capabilities

- Modified: `foundation`, lexical access to bounded local packed binary32 windows.
- No new owner creation, raw address, generic view representation, formal/wire ABI, native runtime object or scheduler contract.
