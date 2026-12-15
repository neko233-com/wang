## Context

Normal local bindings already require a value. For globals, declaration
checking and the cold read graph already share a type predicate. It omitted
`any`, even though the VM uses an internal `Void` while constructing the
global table and native initialization starts from a zero word.

## Decision

Classify only the outer `Type::Any` in
`checker/initialization.rs::requires_initializer`. This reaches
`defaultable`, the scan's early-out condition and resolved reads in
`Scan::expr` together. Checking only the declaration would still allow a
self-read; checking only reads would miss a program with no previously
required globals. Keep the existing spans, reader and declaration notes.

Do not descend into element types. Empty arrays and collections are values;
JSON null, pointer sentinels and dynamic query policies remain separate.
A hot slot needs a cold initializer, not a new migration rule. No new
dispatch or host effect is inferred. The source fixture forwards dynamic
integers and exposes an independently typed initialization trace; the VM
test inspects the actual values. Neither requires a native dynamic downcast.

## Compatibility and rollback

Replace delayed assignment with a meaningful value at the declaration or
move consumption to a later phase. Zero is appropriate only when zero is a
valid initial state. Move dependencies before readers. Rolling back the
checker change restores earlier acceptance, not a portable default value.
