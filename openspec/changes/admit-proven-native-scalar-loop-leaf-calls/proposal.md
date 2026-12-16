## Why

A checked scalar loop can already call a scalar leaf in the VM, but its exact Win64 lowering rejects all calls before checking whether the target is pure and nontrapping.

## What Changes

- Admit a matching same-module direct scalar call only in a verified loop body and only when its checked leaf graph proves no calls, loops, storage effects or numeric traps.
- Keep the existing cancellation poll, test and executor boundaries, and normal structured fallback.

## Impact

- Affected specs: language-core.
- Affected code: standalone Win64 checked register admission only.
