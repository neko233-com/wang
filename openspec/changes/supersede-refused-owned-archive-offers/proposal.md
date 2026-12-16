## Why

The explicit Rust native archive watcher drops the proof that a rejected image was complete. It can report a newer image refused, yet later install the older image left in the VM's pending mailbox.

## What Changes

Use the existing complete archive classification to withdraw a different pending offer in the explicit Rust owner's mailbox before returning the refusal. Preserve the current installed program, retained state, and any offer already taken by the VM.

## Capabilities

### Modified Capabilities

- `hot-reload-modules`: supersede stale, unconsumed offers in the supported owned archive watcher.

## Impact

The CLI interpreter watcher, legacy C native-plugin entry points, source watcher, archive checks, ABI, and policy-less raw checked-project publishers remain unchanged.
