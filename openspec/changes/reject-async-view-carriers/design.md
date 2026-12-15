## Context

The checker resolves signatures while some classes are still empty
skeletons. A class can refer to a later class or to itself. A local walk
at the first declaration would give different results by source order.

## Goals / Non-Goals

Refuse statically visible carriers at the same boundaries as a direct
raw view. Do not infer dynamic contents of any, interface dispatch,
erased generics or raw pointers. Do not change synchronous container
semantics, claim general liveness, or introduce resize support.

## Decisions

- Record registered async declaration keys and source spans, not a second
  interpretation of the syntax. Use resolved function signatures only
  after collection. Derive the implicit method owner from the same full
  key used to bind self in the function body.
- Inspect only finite structural storage: arrays, collections, both map
  sides, channels, strong and weak handles, and arena references. A
  function reference describes inputs but does not contain those inputs.
- Index concrete classes by checked module-qualified key. Record reverse
  edges from a field class to each owner. Starting with classes that
  directly contain a raw view, mark each predecessor at most once.
  No recursive walk follows a nominal edge. An unseeded cycle is not
  evidence of a view.
- Use the completed index for both producer and contextual target before
  coercion. No graph or permit is serialized into a checked project.

## Risks / Trade-offs

This declaration-level policy is conservative. It rejects empty typed
containers and unused receivers capable of holding a view. The synchronous
helper boundary remains available for local work before returning a scalar.
