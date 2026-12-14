## Why

A declaration-level result projection cannot turn an ordinary call into a checked, scheduled operation. The compiler must prove which exact calls create a unit parent and its int32 child, and which suspend site can receive that child's terminal outcome. A lost result, a second launch or a blocking Join substitution is not an implementation of that contract.

## What Changes

- Add one compile-time capability for the **isolated integration compiler only**. It applies to the entire checked source graph, including cold archives. No Wang annotation, public alternate launcher, runtime environment switch, or fallback by expected type.
- Bind ordinary calls to checked start records, lower a uniquely owned child wait to a distinct operation, and prove the result is handled by a nominal exhaustive match.
- Fence unsupported programs; preserve existing proved unit continuations until their equivalent migrations.

## Capabilities

### Modified Capabilities

- `async-await`: checked Windows integration slice for direct starts, a single int32 child and terminal match.

## Impact

Breaking semantics are not enabled by default. This change is inseparable from the corresponding VM and native implementations and the source archive compatibility fence. It is **not** a release or general async completion claim. See [migration and rollback](migration.md).
