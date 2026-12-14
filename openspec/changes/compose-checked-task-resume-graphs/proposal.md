## Why

One checked suspending diamond was executable, but the proof encoded a singleton source form and inferred successors from numeric adjacency. A second independent branch was rejected even when it obeyed the same lexical and ownership rules.

## What Changes

- Build a single bounded acyclic continuation graph with explicit checked edges from each branch arm to its convergence.
- Compose multiple supported top-level conditionals within the existing eight-PC, four-capture and twelve-spill budgets.
- Preserve the existing scope ticket, cancellation, private frame and runtimes. Nested or looping suspension and unproven ownership remain rejected.

## Capabilities

### Modified Capabilities

- async-await: multiple checked conditionals in the bounded continuation machine.

## Impact

Checked continuation planning, Windows-focused parity and OS thread evidence, and explicit negative cases. No scheduler, runtime ABI, object, or supported-target change.
