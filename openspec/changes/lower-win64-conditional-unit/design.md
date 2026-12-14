## Context

Both graphs select PC2 or PC3 after PC1, converge at PC4 and stop. The low selector word 0x70024 also appears in a three-step chain. The adjacency bitmap alone cannot detect an inversion of the predicate's true and false edges.

## Decisions

- The shared Unit proof authenticates the worker, condition, lexical arms, resolved deliveries and their source identities. Native lowering independently checks the oriented Select, branch ordinal, depths, ordered slots, immutable spill epochs and exact selectors before evaluating captures or reusing a cached thunk.
- Use existing width four, Unit flag, task masks and 0x80806 adjacency. The owning variant [Task,Task,Task,Arc<int>] revisits slot zero and spills Bool, retained Arc and int (mask 7). The other [Task,Task,Task,Task] uses 0xf00e4 and spills just Bool (mask 1). No bit indicates an Arc at slot two. All four captures must exist.
- Reuse the original Select lowering, publish initialized slots after the condition succeeds and release retained slots once. An arm-local clone never crosses the convergence edge. The scheduler follows one allowed edge at a time and never dispatches or cancels an unselected target.
- The generated thunk owns the mask and Arc operations, while the scheduler authenticates route width and registered tasks. No language call can supply a raw callback address. Revert the compiler and native object together.

## Non-goals

No widening to arbitrary graphs, new public scheduler, hosted fallback, conditional scoped race, default feature switch or archive format change.
