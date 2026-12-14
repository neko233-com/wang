## Why

An enum definition can be shared through ordinary source imports, but related gameplay modules must still unpack that state into integers at a function boundary. Permit an exact source call without creating a public machine or host contract.

## Scope

Permit a directly imported source-visible synchronous top-level function with one exact named unit/int32 enum in its parameter or return slots and ordinary scalar slots otherwise. Both files see the public enum declaration directly. No package re-export, indirect invocation, tasks, generic or annotated contracts, or ABI and archive format changes.
