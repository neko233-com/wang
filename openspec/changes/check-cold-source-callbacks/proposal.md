## Why

Cold initialization already checks that a function global contains a value before it is read. A nonempty sequence query may then invoke the stored function through the VM, while the checker only follows a direct function name or a local alias of one.

## What Changes

- Classify the shared checked call as a proved invocation, no invocation, or unproven. Keep current interface, direct and local callback edges.
- Follow an initialized immutable non-hot function global only if its definition establishes a synchronous source function or copies an earlier proved slot of the same checked function type.
- **BREAKING**: a confirmed callback body read of an unready global reports the existing order diagnostic. Initialize the dependency first or move the query after initialization.
- Leave unproven-call policy, runtime dispatch, and native callback admission unchanged.

## Capabilities

### Modified Capabilities
- `language-core`: cold readiness for source-owned sequence callbacks.

## Impact

Shared checker, focused core fixtures and accompanying specs. No runtime, syntax, package format or host changes.
