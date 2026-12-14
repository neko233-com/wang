## Why

Both registration paths previously discarded the target's terminal state before
the VM ever resumed. A failed target, a cancelled target and a refused ancestor
join were all represented by the same boolean. A typed await cannot reconstruct
these cases from Join's result without a second, racy status query.

## What Changes

- Preserve the existing terminal outcome from publication or ready registration
  through the scheduler queue and the interpreter's checked await slot.
- Keep cycle refusal separate from a target completion and waiter cancellation
  separate from both. Project to a boolean only at the existing Join consumer.

## Capabilities

### Modified Capabilities

- `async-await`: narrow VM-internal delivery contract, not a new syntax or API.

## Impact

Touches only the non-Wasm VM path in wang-core. No native ABI or language
behavior changes; ordinary async calls and typed payloads remain out of scope.
