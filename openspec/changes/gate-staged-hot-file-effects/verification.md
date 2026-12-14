# Windows focused verification

Only run the candidate under review, with the normal VM defaults. Use a private writable temporary directory for the job. Do not start a watcher, use a third-party archive, or run an earlier candidate.

```powershell
cargo test --locked --offline -j 2 -p wang-core --test f4_hot_host_effects -p wang-embed --test hot_publication_io -- --test-threads=1
cargo test --locked --offline -j 2 -p wang-core --lib -- --exact interp::hot_io_gate_classifies_operations_without_invoking_them
openspec validate gate-staged-hot-file-effects --strict
openspec validate hot-reload-modules --type spec --strict
```

- The static classifier tests names only. No process launch, termination, permission mutation, stream, lock, delete or working-directory operation is submitted to the VM.
- The source test offers a restricted checked candidate to the same `publish_source_reload` and restartable main loop as the CLI. It must retain the existing bytes, hot global, project, module policy and generation. The next candidate restores the original policy, skips its preserved initializer and untaken branch, reads the same file and writes only after commit. First preserving installation and explicit cold installation can still write.
- An aliased official package must fail at the actual `Sys.FsWriteText` operation with its checked location. An earlier failed operand must win; an ordinary user function with similar source spelling is not a builtin.
- The embedding test uses standard archives generated in memory by the checked toolchain, invoking the actual ABI functions linked from Rust. Even observation of `Sys.FsCaps` in a candidate must fail before and after committed access; existing handles, permissions and calls still work. The replacement then commits successfully. This is not a dynamic-library loading, native hot-swap, raw OS rollback or end-to-end watcher test.

## Foshan Windows x64 receipt

Source `fcf66e9926e0920d33e4325ed3335ddd3ee33af2` on `65d7770`. No experimental runtime flags, no network, two build jobs, dev/test debug information disabled. The earlier `96c40d1` has the same code; only the current candidate was built.

The first combined Cargo run (PID 51888) completed its root command, but the private job still had a member after the two-second grace period. The wrapper drained only that job, waited for the root and closed the job before returning the harness error. It had **not** persisted test output, so this run is not counted as a test receipt. The following exact artifacts were copied with their dependency files and run directly once in a private working directory, without rebuilding. Each had a dedicated before-execution job, a 15-second deadline, exit 0, empty stderr and no active descendants at close.

| Test executable | SHA-256 | Observed |
|---|---|---|
| `f4_hot_host_effects` | `F4530DE69A44302E9F256F811651AFB14724626FF08C9630D667708225FD69E7` | PID 41772, 5 passed (including two existing host controls) |
| `hot_publication_io` | `621A5DCA5AD0C1A4FAE847900FB4EAD82463BC85C595C15A9373A6B4630766E5` | PID 40612, 1 passed |

The exact classifier above passed independently (PID 21468, 1 passed, 110 filtered). Root exit 0 and both streams were saved before cleanup. One unidentified job member remained after eight seconds; the harness stopped only that job and verified zero active members and root exit. No process was targeted by executable name. Both private scratch directories were empty after the tests. These process cleanup observations are not evidence of natural shutdown of every compiler helper.

OpenSpec strict validation initially flagged an overlong requirement. After shortening that paragraph in the delta and canonical specification without changing code, both strict checks above passed.
