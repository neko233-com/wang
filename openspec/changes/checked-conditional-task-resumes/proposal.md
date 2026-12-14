## Why

A resumable Task previously assumed the next source await had the next numeric PC. That cannot express a checked conditional: running both arms, reevaluating the condition, synchronously joining, or resuming the wrong lexical region would change semantics.

## What Changes

- Permit one top-level suspending if/else in a Wang Task.LaunchResumable worker. Each lexical arm starts at its own checked captured-Task await and converges at the immediately following top-level checked await.
- Share explicit continuation edges, per-step lexical regions, and initialized spill masks between the Wang VM and Cranelift. Use the existing structured scheduler, ticket, and cancellation rules.
- Fail closed for other suspending control flow; ordinary async calls, existing launches, and the existing target exclusions are unchanged.

## Capabilities

### Modified Capabilities

- `async-await`: bounded checked branching and convergence, not a general async frontend.

## Impact

Checked IR, VM frame execution, Win64 self-linked and hosted scheduler admission, gates and docs. The private generated Win64 spawn ABI and normalized runtime object advance together. There is no archive or public frame ABI change.
