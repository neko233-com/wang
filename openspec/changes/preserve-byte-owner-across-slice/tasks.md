## 1. Source and contract

- [x] Distinguish the resolved local copying Slice from an ordinary escape. Preserve all operand checks and existing origins.
- [x] Document the boundary and add a healthy independent snapshot plus exact check-only refusals.

## 2. Scoped Windows verification

- [x] Run `cargo test --locked --offline -j2 -p wang-core --test byte_slice_owner --test byte_growth --test f2_scoped_window --test scoped_write_window -- --test-threads=1` (4 + 5 + 4 + 6). Never execute refused sources.
- [x] Run `wang test tests/byte-slice-owner.test.wang --strict -j 1` and `wang format tests/byte-slice-owner.test.wang --check`.
- [x] Copy only the healthy fixture to a clean directory as `main.wang`. Compare `wang run main.wang`, `wang build-lib main.wang -o program.wanglib` then `wang run program.wanglib` without source, and `wang build main.wang --no-plugins -o native` then its standalone PE. Expect exactly `4188\n12\n`.
- [x] Validate `openspec validate preserve-byte-owner-across-slice --strict`. Keep broader lifetime and generic-view gates separate.
