# Verification

- Windows x64, MSVC runtime rebuilt with the deterministic COFF normalizer.
- `cargo test -p wang-core --test scoped_task_contract --locked --offline`: 2 passed, including nine rejected launch shapes.
- `wang test tests/task-scoped-tree.test.wang --strict -j 3` and `--native --strict -j 3`: 5 passed each, zero failures/unsupported. Twelve repeated runs per backend passed. All four existing task terminal-state tests passed on both.
- A fresh standalone build with only scoped root launches produced a `bin-aot` manifest and drained all 40 tasks before exit, same as the VM. The baseline non-scoped parent joined while its child was blocked behind a release channel; that behavior remains supported.
- Hosted Windows runtime syntax was checked with MSVC `/Zs`; no hosted runtime or WebAssembly binary was executed. OpenSpec passed strict validation.
