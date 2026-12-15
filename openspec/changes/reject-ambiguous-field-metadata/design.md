## Context

The `types` contract forbids choosing identity from a display label. In the existing three-module example `reflect-distinct-classes`, one `Cell` declares `a`, the other `b`. A request for one of those fields must not decide which class owns the query. This is a scoped Windows candidate, not completion of generic reflection.

## Decisions

1. Select over the same object declarations as `Checker::finish`. A value layout and a generic specialization are not another declaration; the existing template metadata remains visible. One optional `type:` prefix restricts the namespace, not the module. Identifier spellings and qualified keys are disjoint. The checked key is exact only within this graph.
2. Resolve literals at the argument span. Resolve VM strings over the current project's metadata after argument evaluation. The existing infallible Rust field readers cannot expose diagnostics and return empty on non-unique targets; the Wang builtins use the fallible route directly. Unrelated target lookups retain their precedence.
3. Group class names before native row filtering. Suppress ambiguous answer aliases and retain each conflicting source, even if there is no matching field or annotation. Guard dynamic selectors with a deduplicated one-column table of conflicting aliases using the existing metadata encoding. Evaluate all dynamic inputs once, then check the first selector alone, without numeric normalization. A hit uses the established failure path. A miss continues to the normal result or empty fallback. The native projection checks builtins and module trimming before emission.

## Costs and limits

Literal and VM selection scan declarations without allocating a lookup table. A field projection groups declarations in O(n log n) time and O(n) temporary storage. Only projected conflicts require an additional native name scan. `FieldType` returns display text, not a key. No generated key is introduced as a user spelling or portable identity. Old archives are checked again. Affected callers should rename the reflected declaration or expose a uniquely named schema; rolling back the source change restores the previous ambiguous lookup.
