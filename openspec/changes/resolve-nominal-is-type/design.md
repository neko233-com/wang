## Resolution

Use the current check's declaration maps. Each candidate is one checked class or interface key. Value records and generated class instances are not candidates. A template participates in name ambiguity but does not authorize a concrete-instance match. A class and an interface with the same short name in different modules are ambiguous even with different members. Graph order and incoming runtime value do not break ties.

## Intrinsic selectors

The case-sensitive wildcard `Any` and existing VM labels take precedence over declarations. The identifier-shaped labels are `void`, `bool`, `int`, `uint`, `int32x4`, `float32x4`, `float64`, `string`, `json`, `array`, `list`, `map`, `set`, `queue`, `fn`, `memview`, `ptr`, `rc`, `weak`, `arc`, `arena`, `arenaref`, `Task`, `Channel`, and `CancellationToken`. This is not an alias table: `String` and `int32` are not intrinsic selectors. Composite labels such as `byte[]` cannot be declaration names.

Inferred class instances have distinct keys. The current constructor catalog excludes templates with interfaces, and builtins cannot accept inferred handles. Matching a concrete class against an interface uses only its checked implements keys, not a blanket exception or a search by display name. No new generic operation is admitted.

## VM

Evaluate the two arguments as before. Preserve the existing wildcard. Validate the name before matching. An ordinary object must identify a checked concrete class in this project; compare its key or the exact keys in its implements list. Missing, unkeyed or unknown ordinary objects cannot prove a match. Other values use existing tags. Task, Channel and CancellationToken use their existing runtime keys, without examining fields or restoring payload types.

## Scope

`Reflect.TypeOf` remains a display operation. An ambiguous class probe must be replaced with a unique declared role, or the caller should retain static types instead of erasing them. No internal key becomes public selector syntax. This does not supply persistent owner provenance, generic reification, arbitrary downcasts or an AOT implementation.
