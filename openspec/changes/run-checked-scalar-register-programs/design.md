## Design

Compile bounded forward-only programs from the existing checked Body, Compute and Call facts. Bytecode has registers, literals, source spans, typed arithmetic/calls and targets, but no Expr or Stmt. Validate target order, arity, operand kinds, definite writes across joins and all return paths before caching. Unproved functions stay on structured execution before entering; no runtime retry of partially executed functions.

Keep main/watcher, publication initialization, annotated and constant-evaluated functions, task/cancellation/fallible/resumable frames, and erased or mutable ownership signatures on the existing path. Eligible direct scalar calls use the existing call/trace/profiler machinery, including known callees that keep structured execution. Ordinary run and archive load share the same private tier; a new checked project owns a new cache. No prepared program is stored in an archive.
