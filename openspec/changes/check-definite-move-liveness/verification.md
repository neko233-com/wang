# Verification

Windows x64 on NEKO233, local offline MSVC toolchain and regenerated Windows native runtime:

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_move_liveness --test match_patterns --test value_struct` | 11 passed: 5 move-liveness, 3 match-pattern and 3 value-struct tests |
| `cargo test --locked --offline -j 3 -p wang-cli --test cli_tools ownership_check_flags_use_after_move` | 1 passed |
| `cargo build --locked --offline -j 3 -p wang-cli` | Passed |
| `wang format tests/f2-ownership-move-liveness.test.wang --check` | 1 file, no changes |
| `wang check tests/f2-ownership-move-liveness.test.wang --ownership` | Accepted |
| `wang test tests/f2-ownership-move-liveness.test.wang --strict` | 3 passed, 0 skipped, 0 failed |
| `wang test tests/f2-ownership-move-liveness.test.wang --native --strict` | 3 passed, 0 failed, 0 unsupported |
| `openspec validate check-definite-move-liveness --strict --no-interactive` | Passed |

Rejection cases first pass ordinary Wang checking, then assert the exact `E_MOVE_USE` identifier span and count. This is targeted Windows evidence, not workspace-wide, cross-platform, or F2 signoff.
