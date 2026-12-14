## Why

The existing checked Join is a Boolean consumer. A direct Unit await needs three distinct nominal outcomes and must not mistake a dependency cycle for target failure.

## What Changes

- Admit a checked single-site Unit observer through the existing Win64 continuation entry and bind its exact await operand.
- Preserve the normal capture and cleanup path, reject an invalid layout or cycle, and keep the old Join projection unchanged.
- Verify the private scheduler separately from end-to-end compiler tests.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `async-await`: nominal Unit outcome delivery on the checked, default Win64 backend.

## Impact

Compiler variant only; no public launcher, default switch, new queue, extra waiting thread, or hosted implementation.
