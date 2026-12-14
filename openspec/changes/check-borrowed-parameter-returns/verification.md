# Verification

Windows x64 on NEKO233 with the local MSVC Rust toolchain in offline mode.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_borrowed_returns --test f2_move_liveness --test match_patterns --test value_struct` | 16 passed (5 + 5 + 3 + 3) |
| `cargo test --locked --offline -j 3 -p wang-cli --test f2_borrowed_returns` | 1 passed: same return accepted by plain check, rejected by opt-in |
| `cargo test --locked --offline -j 3 -p wang-cli --test cli_tools ownership_check_flags_use_after_move` | 1 existing opt-in regression passed |
| `cargo build --locked --offline -j 3 -p wang-cli` | Passed |
| `wang format tests/f2-borrowed-returns.test.wang --check` | 1 file, no changes |
| `wang check tests/f2-borrowed-returns.test.wang --ownership` | Accepted |
| `wang test tests/f2-borrowed-returns.test.wang --strict` | 2 passed, 0 skipped, 0 failed |
| `wang test tests/f2-borrowed-returns.test.wang --native --strict` | 2 passed, 0 failed, 0 unsupported |
| `openspec validate check-borrowed-parameter-returns --strict --no-interactive` | Passed |

Core negative sources all pass ordinary type checking first, then assert the exact escape diagnostic and return expression span. No cross-platform, default borrow checking or general escape/lifetime signoff.
