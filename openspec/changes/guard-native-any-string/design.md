## Decisions

The checked cast operand, not its I64 carrier or variable name, determines admission. Only a successfully materialized non-interpolated string literal contributes its Cranelift Value to a fresh per-function set. This is a type-origin fact, not ownership, and survives statement boundaries. Empty literals use the same text constructor. Same-value local forwarding preserves it without evaluating the operand twice. A fresh SSA definition is not proven just because a previous version of the same local was a literal.

In particular, an unsealed loop or nontrivial merge introduces a distinct block argument. Do not follow incoming edges, compare pointer bits, infer a tag from a signature or trust a generic slot. No cast to string may use the old unchecked fallback. The native unsupported-feature path already stops before object publication. The language checker still permits explicit assertions and the interpreter still checks actual values.

## Limits

This deliberately rejects some valid dynamic programs, including a string arriving via a parameter. It does not implement general runtime type information. A future tagged carrier must also cover fields, return values, ownership handles, containers and all aliasing writes; a Map<string, any> is not proof that every value is a JSON slot. Neither JSON paths nor casts to other targets are changed. A rollback must not reinstate unguarded forwarding as supported behavior.
