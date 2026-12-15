## Why

Cold initialization already follows checked interface dispatch on a local receiver. Passing that same proved local into an ordinary helper could lose its possible implementation classes. A reachable helper could then read a global that has no valid default before initialization completes.

## What Changes

- At an exact checked call site, carry a proved finite set of implementation classes for the sole local interface argument into the resolved ordinary synchronous function.
- **BREAKING**: when one of these proven paths reads a required global too early, the checker reports `E_GLOBAL_INIT_ORDER` at the initiating call. Move the required initializer earlier, or remove the early dependency.
- Keep earlier direct, fresh and global proofs and opaque-call compatibility. No grammar, runtime, archive or ABI change.

## Capabilities

### Modified Capabilities

- `language-core`: cold global reads through one proved local interface argument.
