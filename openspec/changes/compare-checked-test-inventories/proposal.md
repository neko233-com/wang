## Why

A stable test count can hide lost tests when a different test becomes runnable. PLAN D02/G01 needs a Wang consumer of checked discovery that can flag these changes before a local run, without scanning annotations or running a suite.

## What Changes

- Add an importable inventory comparison and a command-line Wang project.
- Detect dropped, skipped, platform-limited and excluded identities even when counts are equal. Emit a compact deterministic decision and distinguish invalid input from policy rejection.
- Add focused Wang cases, a pair of explicit before/after inputs and a repeatable user command.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `testing-runner`: an offline Wang consumer of the published discovery document, not a change to the producer.

## Impact

Only `tools/test-plan`, the discovery link in `docs/testing.md` and this change. No parser, checker, Rust, CLI protocol, AOT, ABI, CI, private task or role changes.
