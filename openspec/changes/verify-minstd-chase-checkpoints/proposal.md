## Why

The existing particle replay checks all cells internally but publishes only two weighted moments. The MINSTD examples separately establish a seed, jump distance and spawn recovery. Neither supplies a cross-backend transcript from which every mutable field of a scene consuming randomness on every tick interval can be reconstructed. An equal last frame alone cannot exclude an earlier divergence.

## What Changes

- Add one pure Wang chase fixture with a fixed injected tick schedule and a single raw MINSTD step per frame.
- Separate in-memory recording from output. Compare each decodable state against independent modular powers and scalar positions, including the final record.
- Require first-difference localization on a private observation copy; do not add a runtime switch.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `stdlib-minstd`: specify the replay workload and its independent checkpoint evidence, not new generator behavior.

## Impact

One standalone fixture, this contract and the MINSTD guide only. Existing examples, public APIs, compiler, runtime objects, standard-library sources and replay scripts are unchanged. No migration or global determinism claim.
