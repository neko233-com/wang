## Context

A checked handle method obtains its static payload from its receiver type. The old value's runtime tag cannot establish that its checked payload still matches, and a weak handle need not even have a live owner. Explicit versioned field schemas do not cover ordinary globals and unmarked class fields.

## Goals / Non-Goals

Check previously eligible Rc/Arc/Weak copies in the existing migration pass, before candidate initialization or project replacement. No new public type, user hook, conversion, deep copying or thread synchronization. This change neither expands nor removes support for arenas, erased state or other handle representations.

## Decisions

Keep the runtime-tag match and additionally compare the two checked types before cloning. This inspects nested type arguments too. A source alias for the same checked type remains eligible. Numeric widening or an in-range narrowing is not a valid reason to reinterpret an allocation that other owners may still observe. Never dereference or promote weak handles for this check. Pass the existing slot path and both types through the existing incompatibility diagnostic.

## Risks / Trade-offs

This equality guard does not provide a stable cross-generation identity for nominal types. Reordered project-local keys can conservatively reject a nominal payload; reused keys do not prove a class layout or its module origin stayed the same. Full nominal reproof, isolation of mutable same-typed referents, arena lifetimes and migration hooks are separate work. No source parser, scheduler, engine, archive or native plugin change is implied.
