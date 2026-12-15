## Resolution

Use the current check's declaration maps. Each candidate is one checked class or interface key. Value records and generated class instances are not candidates. A template participates in name ambiguity but does not authorize a concrete-instance match. A class and an interface with the same short name in different modules are ambiguous even with different members. Graph order and incoming runtime value do not break ties.

## VM

Evaluate the two arguments as before. Preserve the existing wildcard. Validate the name before matching. An ordinary object must identify a checked concrete class in this project; compare its key or the exact keys in its implements list. Missing, unkeyed or unknown ordinary objects cannot prove a match. Other values use existing tags. Task, Channel and CancellationToken use their existing runtime keys, without examining fields or restoring payload types.

## Scope

`Reflect.TypeOf` remains a display operation. An ambiguous class probe must be replaced with a unique declared role, or the caller should retain static types instead of erasing them. No internal key becomes public selector syntax. This does not supply persistent owner provenance, generic reification, arbitrary downcasts or an AOT implementation.
