## Why

The particle example already verifies 10,000 integer checkpoints, but the native parity gate reports only whole-stream mismatches. Put the first differing recorded frame next to the observed values and prove the runner passes the same explicit tick input to both engines.

## What Changes

- Retain the exact no-argument seed, tick order, checkpoints and parity gate count.
- Add an example-only phase argument that selects where to start in the fixed three-tick cycle.
- Use one internal checkpoint comparator in the existing sample gate and a focused Windows verification script.
- Diagnose a first missing, extra, malformed or unequal observed frame without treating weighted moments as complete state.

## Capabilities

### Modified Capabilities

- `soa`: deterministic particle example inputs and diagnostics, without broadening the language contract.

## Impact

One Wang example, private developer verification scripts, docs and OpenSpec. No checker, backend, runtime mode, general replay system, CLI protocol, external dependencies or consumer projects.
