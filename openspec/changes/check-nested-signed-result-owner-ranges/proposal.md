## Why

A synchronous scan can hold a replaceable local strong owner across rows, a row owner while visiting its items, and one item owner per visit. The existing native owner-replacement proof recognizes only one range around its checked Result site. The two-level shape should not need a different runtime or a manually flattened loop.

## What Changes

- Recognize one exclusive `int64` range directly in a private synchronous function and one exclusive `int64` range directly in that body, with one direct inner `Result.Try` binding.
- Keep the existing private leaf, checked Result carrier, strong-local replacement, lexical cleanup, and body-entry cancellation checks.
- Leave arbitrary nesting, `while`, mixed or unsigned nested bounds, ownership escape, worker reachability, plugins and cross-platform claims outside this change.

## Capabilities

### Modified Capabilities
- `ownership-memory`: Accept one proved two-level signed range under the existing local strong Result proof.

## Impact

The change affects the Win64 self-link proof gate in `wang-aot`. It changes neither syntax nor checked IR, ABI, scheduler, runtime, or emitter. Compiler and application verification are pending.
