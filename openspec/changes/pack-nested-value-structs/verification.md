# Windows x64 verification

Baseline commit `cb265ea876f8991ae8e83d3ca896b9a5d8d9c176` rejects `struct Point { xy: Pair; z: float32; }` at `Pair`. `wang layout <source> --type Point --json` exits 1 with `wang-layout/1`, `ok:false` and the prior scalar-only diagnostic. On that same base, flat `Sample` emitted `sha256:22cec7e5d790179f9055bd2516a22867a96f530063cc801343518fd5dae8fb08`; the new test locks that baseline.

On the checked replacement:

- `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force` regenerated the detached worktree's ignored Windows runtime objects. The clean checkout initially lacked an up-to-date runtime's `wang_list_get` symbol; no runtime sources or staged binaries changed.
- `cargo test --locked --offline -j 3 -p wang-core --test nested_value_layout --test vector_layout -p wang-cli --test nested_value_layout`: 8 passed. The focused Win64 CLI fixture read `wang-layout/1` with logical Point size 12, alignment 4 and direct field ranges `xy: offset 0, size 8` and `z: offset 8, size 4`; `xy.nested_layout_hash` matched Pair's query. The same Wang source executes in the VM and a fresh default `bin-aot` Windows x64 PE (native PE runtime receipt present): both returned zero, stdout was exactly `nested value layout checks passed\n` and stderr was empty. The source also checks an embedded pair at a nonzero lane, four-word packing, re-copying/reassigning without aliasing, side-effect order/once-only, signed int32 and float32 rounding.
- Three core tests cover preserved flat hashes, nested shape hash changes with unchanged size and byte offsets, stability when dependency order genuinely changes the transient nominal type key, cycles, reference-bearing/oversize shapes, depth cap, async, erased, collection, readonly field and foreign signature rejection. Four pre-existing vector-layout regressions remained green.
- `wang format tests/nested-value-struct.test.wang --check`, `git diff --check`, and strict OpenSpec validations for `pack-nested-value-structs`, `type-system-generics`, `language-core`, `foundation`, and `gc-free-mode`: passed.

This is a checked VM/native register subset, not a mixed-width layout, general references/destructors, fixed arrays, task storage, public FFI, stable serialized identity, cross-platform result or editor plugin release. No syntax or token changes.
