# Verification

Windows x64 on NEKO233, offline MSVC toolchain, same locally generated runtime as the return check.

| Command | Result |
| --- | --- |
| `cargo test --locked --offline -j 3 -p wang-core --test f2_borrow_retention --test f2_borrowed_returns --test f2_move_liveness --test match_patterns --test value_struct` | 19 passed (3 + 5 + 5 + 3 + 3) |
| `cargo test --locked --offline -j 3 -p wang-cli --test f2_borrowed_returns` | 2 passed: explicit store and return accepted by ordinary check, rejected by opt-in |
| `cargo build --locked --offline -j 3 -p wang-cli` | Passed |
| `wang format tests/f2-borrow-retention.test.wang --check` | 1 file, no changes |
| `wang check tests/f2-borrow-retention.test.wang --ownership` | Accepted |
| `wang test tests/f2-borrow-retention.test.wang --strict` | 2 passed, 0 skipped, 0 failed |
| `wang test tests/f2-borrow-retention.test.wang --native --strict` | 2 passed, 0 failed, 0 unsupported |
| `openspec validate check-borrow-retention-writes --strict --no-interactive` | Passed |

Exact rejected expression spans cover global/field/index assignment and typed List.Insert, Map.Set and Queue.Enqueue payloads. Positive outcomes cover independent object storage, reading scalars from inputs, and names shared by unrelated user methods. No default-policy, general escape, or F2 signoff.
