## Why

The private Wang register tier executes signed counted ranges, but a normal checked scalar while loop keeps the entire helper on structured execution. Add the typed boolean guard as an actual verified cyclic execution edge without changing the source language.

## What Changes

- Add a checked while guard and shared lexical loop latch to the private register VM.
- Verify guard entry, complete fresh condition evaluation, typed joins and valid lexical exits with no arbitrary backward branches.
- Keep existing exclusions for watch, task frames, annotations, unsupported operations, and public or serialized bytecode. Compare source, archive and a real default Win64 PE.

## Capabilities

### Modified Capabilities

- `foundation`: expand private scalar register execution to checked while loops.

## Impact

W1: private register lowering, verification and VM dispatch, scoped docs and tests. No checker, shared Body, Cranelift, C runtime, CLI protocol, or archive format edits.
