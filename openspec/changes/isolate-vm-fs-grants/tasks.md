## 1. Isolate grants
- [x] 1.1 Move permissions out of shared I/O state and propagate them to workers.
- [x] 1.2 Test new and reloaded VMs, workers, and repeat parallel logging.
- [x] 1.3 Document limitations and run gates.

## Evidence (2026-12-12)

See docs/fs.md and crates/wang-core/tests/fs_grants.rs. MSVC cargo check --workspace and cargo test passed. Both logging and filesystem regression suites passed 30 concurrent repetitions each. Serial and parallel interpreter runs: 161 passed, one skipped. This change isolates grants, not the filesystem root, handles, advisory locks or process environment. Full native and external library coverage remains incomplete; see reduce-call-allocations/tasks.md.
