## Graph proof

The builder appends a checked outer stage for each top-level join and records its instruction range. A suspending if/else closes the current outer stage, adds both lexical arm stages, and adds the immediately following checked join as their common successor. That convergence becomes the outer cursor for the next graph segment. The same select and jump metadata represents one branch, two branches, and ordinary linear stages; no PC increments or sibling offsets infer an edge.

A forward pass verifies each edge remains acyclic and propagates the exact initialized-spill mask. All predecessors of every convergence must agree. Arm locals are lexical only, never merged or transferred. Previously committed outer slots remain owned by the single frame; newly created outer locals survive only when the edge commits, and the same abrupt release path applies if a later condition fails.

Existing VM and Cranelift consumers, adjacency guard, parent scope and pending ticket are unchanged. Each condition is evaluated once; only the selected target waits. Width remains eight static sites including untaken sites. Nested/loop/dynamic suspension, missing immediate convergence, arm-local escape and unproven ownership fail closed.
