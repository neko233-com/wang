## Why

A local workspace tool cannot ask W81's ordinary build for its member output routing and checked profiles without subsequently entering lifecycle and compilation. The dependency graph and test catalog answer different questions.

## What Changes

- Opt in to a local-only workspace build plan. Reuse production output routing and the local checked frontend; do not run the build or hooks.
- Emit one compact versioned document with relative routes, checked module policy, and configured hook phases.
- Limit the first plan to a trusted explicit workspace root with an ordinary relative output leaf and the native build target.

## Impact

- Specs: tooling-lsp.
- CLI: `build --all --plan`; build behavior without `--plan` is unchanged.
- A plan is not an artifact, a native build prediction, an atomic tree snapshot, or a filesystem sandbox.
