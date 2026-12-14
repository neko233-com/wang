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
