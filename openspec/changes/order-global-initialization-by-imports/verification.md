## Windows x86-64 (NEKO233)

- Previous VM and compiled native executables reproduced a scalar diamond whose right initializer observed 0 (instead of 7) when the entry imported left first; reversing entry imports observed 7. A required view in the same position failed at runtime before the guard, then was correctly rejected under the old reverse-discovery schedule. Unconstrained sibling traces, alias renaming, and the old cyclic scalar output were also measured.
- From commit `4470b91` plus this change, direct offline MSVC Rust, two new CLI regressions and the nearby tests passed: 193 passed, 0 failed, 0 ignored. Commands:
  - `pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -Force`
  - `cargo test --locked --offline -j 3 -p wang-core --lib --test f2_global_init_order --test f2_definite_initialization --test hot_transactions --test stdlib_policy --test language -p wang-cli --test f2_import_initialization --test cli_tools`
  - `openspec validate order-global-initialization-by-imports --strict`
  - `git diff --check`
- In a live mixed file/package diamond, both source orders and alias renames ran the shared module first in the source VM, loaded `.wanglib` and independently compiled Cranelift executables. The shared scalar/view reads were exactly 7/4 in every variant; side effects show reverse traversal of unconstrained siblings.
- In a two-module cycle, all three artifacts printed 3 then 5, including intentional same-module and cycle scalar defaults. A required cyclic view read still failed ordinary checking, native compilation and archive publication with `E_GLOBAL_INIT_ORDER`. Existing hot reload transaction tests remained green.
- The pruned native executable omitted the left initializer and kept the remaining order. Requesting the shared source file stem with a surviving dependency is refused. The first test run used the package name instead of the file stem to select that module and did not prune it; fixed the fixture and reran all 193 tests.
- A synthetic 50,000-module chain and a cycle both complete via the explicit graph worklists. This does not change filesystem or archive loader limits. Native Linux/macOS were not exercised by this local Windows verification. No editor grammar or diagnostic protocol changes.
