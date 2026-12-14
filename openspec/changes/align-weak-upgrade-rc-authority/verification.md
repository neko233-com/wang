## NEKO233, Windows x64

- Unchanged baseline: `5a2741b53575e2c5b664a88b0cb4db535770570d`. A checked integer Arc, its weak handle, and a live upgrade report `arc, arc, 42, 2` in source VM versus `rc, rc, 42, 2` in a real 8,704-byte default Win64 PE (direct TypeOf, bound TypeOf, typed Rc reader and weak strong count respectively; exit 0 on both).
- `cargo test --locked --offline -j 3 -p wang-core --test f2_weak_local_upgrade`: 3 passed, including ordinary static Rc→Arc rejection and the existing VM checked Rc cast.
- `cargo test --locked --offline -j 3 -p wang-core --lib value::ownership_tests`: 6 passed. The new test verifies actual Arc pointer identity, unchanged one-cell strong counts, same-cell downgrade, release after the original Arc is gone, and non-transportability via VM SendValue.
- `cargo check --locked --offline -j 3 -p wang-embed` and `cargo build --locked --offline -j 3 -p wang-cli`: passed.
- `wang format tests/f2-weak-local-upgrade.test.wang --check`: passed. `wang run` on source and on a fresh `wang build-lib` archive (`WANGLIB\x01`), and direct execution of the default `wang build-bin --no-plugins` 10,752-byte Windows x64 executable (`MZ`, `PE\0\0`, machine `0x8664`), all printed `checked local Weak upgrade passed` with exit 0. Tests assert live/expired Rc- and Arc-origin behavior, normal synchronous typed calls and exact weak-observed count changes.
- `openspec validate align-weak-upgrade-rc-authority --strict` and `git diff --check`: passed. Repository-wide gates and other platforms were not run for this isolated change.
