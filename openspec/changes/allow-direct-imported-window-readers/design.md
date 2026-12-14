## Decision

Read only a bare function name or one qualified field expression. A qualifier must be an existing resolved import alias, not a shadowing local or another runtime operand. An import loads a checked module, including declared package linkage, and the reader's identity is that module's checked function key. Imported targets must be public and satisfy the same plain signature and checked Reader proof as local targets.

The proof visits the selected executable body, including checked assignment places, not the syntax of the alias. It continues to forbid globals, aliases, passing or writing the view, and async/detached/foreign reads. Body diagnostics refer to the target module. Same owner freshness and ordered bounds, VM backing reference and native caller-stack descriptor apply. Public linkage does not cause a window value to be returned, retained or passed to another function.
