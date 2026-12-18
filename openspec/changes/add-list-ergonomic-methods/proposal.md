## Why

Every game and tool that touches Wang ends up writing the same helper loops: append a whole list, tell whether a list is empty, take the last element, find the first equal element, count duplicates, drop by value, swap two slots, reverse, reset every slot, or cut the tail. Each of those is a five-line `while` today, and each copy is a place to get the bounds wrong.

`List` already owns `Push`/`Pop`/`Get`/`Set`/`Insert`/`Remove`/`Clear`/`Contains`/`Join`. The gap is the surrounding surface, not the storage model.

## What Changes

- Add `Add` (alias of `Push`), `AddRange`, `IsEmpty`, `Last`, `IndexOf`, `CountOf`, `RemoveAt` (alias of `Remove`), `RemoveValue`, `Swap`, `Reverse`, `Fill`, `Truncate` to `Type::Array` / `Type::List`.
- Keep the existing query surface untouched: `Count(pred)` and `First()` / `First(pred)` stay LINQ, so by-value counting is spelled `CountOf` and there is no overload ambiguity.
- New mutators join the existing `ReadOnlyList` rejection set and the argument-retention set, so a read-only view still refuses them at compile time.
- Native win64 gets `wang_list_*` runtime entry points instead of codegen loops; `IndexOf` / `CountOf` / `RemoveValue` refuse `class` elements there rather than answering with identity comparison that would disagree with the VM.

## Capabilities

### Modified Capabilities
- `foundation`: ordinary `List` value-search and structure-mutation contract, including the VM/AOT agreement rule.

## Impact

`crates/wang-core/src/checker.rs`, `builtins.rs`, `ownership/read_only.rs`, `ownership/borrowed.rs`, `crates/wang-aot/src/lib.rs`, `crates/wang-aot/src/runtime_types.c`, one new test file, `docs/language-reference.md`. No storage layout, no new type, no change to `ReadOnlyList` / `Map` / `Set` / `Queue`, no aliasing rules changed.