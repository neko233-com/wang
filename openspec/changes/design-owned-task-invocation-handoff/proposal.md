## Why

An ordinary Windows native Task currently keeps its invocation allocation with the Task record after successful work. The accepted generated worker releases typed Arc captures, but neither argument staging nor service rejection gives those captures a complete ownership contract. Simply freeing the invocation from the successful worker would not establish the denied path or safe pre-entry cleanup.

## What Changes

- Define one checked transfer from caller-staged arguments to a runtime-owned invocation with one generated typed capture destructor.
- Define ordinary accepted, denied and no-observation outcomes and preserve existing Task status, parent aggregation and alias behavior.
- Gate production invocation release on exact accepted and denied proofs for the same scalar/Arc handoff. Define a smaller private scalar foundation with the same protocol.
- No production change, registry reclamation, new public Task API or public binary ABI in this design.

## Capabilities

- coroutines: planned ordinary Task invocation ownership for Windows source VM and default self-linked PE.

Baseline: official `f93dbab653fd861be216afbab3cc8e7bf0b93e2c`. Task observer retention and the already verified terminal parent-edge change remain separate.