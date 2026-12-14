## Why

Two valid workspace members named `sample` report success twice with `build --all --mode lib` yet publish to the same caller-relative library and sidecar. The last member silently replaces the first.

## What Changes

Only implicit multi-member library builds select canonical member-local `build/` directories. This is a path change for consumers collecting workspace libraries: use the printed paths or request `-o out` for grouped outputs.

## Capabilities

### Modified Capabilities
- `task-runner`: refine R7's implicit output exception for library builds.

## Impact

CLI workspace routing, focused command tests and project guide only. No change to archive bytes, ABI, dependency resolution or the standalone writer.
