## 1. Implementation and regression coverage

- [x] 1.1 Share discovery, entry choice, TOML parsing and profile checks, retaining setup/checked diagnostic distinctions.
- [x] 1.2 Capture only actual root bytes or observed absence; retain them on checked hits and on rejected attempts against the already tracked root.
- [x] 1.3 Add deterministic first-save, equal-size restoration, explicit-file, malformed-input, permission rejection, prior-build and no-graph-expansion controls.

## 2. Local acceptance

- [ ] 2.1 Run the bounded Windows `source_watch_root_` group in the `wang-core` integration test `parse_cache`, and verify the CLI compiles with the shared discovery path. Record exact process outcomes. No watcher or archive execution is required.
