## Why

The read-only logical layout query knew only the integer vector despite a checked binary32 payload with the same width and alignment.

## What Changes

- Report both vector types with their actual payload size, alignment and offsets; keep separate type IDs.

## Capabilities

### Modified Capabilities

- `foundation`: Explain vector shape without exposing the external calling convention.

## Impact

CLI inspection and its documentation; no code generation change.
