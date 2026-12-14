## Why

A metadata-only generic class can omit its methods and uncertified fields
from the checked project. As a result, misplaced @Deterministic and other
effect contracts on those members disappeared instead of failing.

## What changes

Validate the source members as effect targets, using the same registry
and diagnostics as executable declarations. Preserve the existing effect
proof and cancellation behavior; pin explicit fixed-seed replay.

## Capabilities

Modified: effect-contracts. This is not a deterministic scheduler.
