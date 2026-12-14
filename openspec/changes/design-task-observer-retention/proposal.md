## Why

The Windows VM and default self-linked PE preserve terminal Task results, but the historical registries retain those records even after their last observer is gone. Retaining a result for an actual alias is useful; retaining all previous tasks is not. Reclamation must not make observable aliases stale, lose accepted work, implicitly cancel a task, or reclaim active continuation and completion state.

## What Changes

- Specify a single Task lifecycle with separate typed observer ownership, active execution/producer ownership and transient access pins.
- Map safe ordinary carriers, unproven escape boundaries and a staged transition off permanent registry ownership.
- Define a deliberately small private reuse proof and Windows VM/default PE evidence gates before any runtime activation.
- This change is a design and milestone specification only. No language or ABI activation, new Task lookup, quotas, public local endpoint or production code.

## Capabilities

### Modified Capabilities

- coroutines: planned Task result retention and reclamation compatible with stable Task terminal, structured scope and root drain.

## Baseline

Official Windows commit `2e85dc0d165d1f91dc65a73cdc94c183b2e76c5d`. The separately verified timer-only root fix `b488b3a` is a dependency on the planned stage 19 integration, not part of this design.