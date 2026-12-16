## Implementation

- [x] Put checked console output behind the preserving VM transaction and reject provisional input before host dispatch.
- [x] Add focused Rust witnesses for rejection, commit order/retirement, and bounded staging.

## Validation

- [ ] Run `cargo test --locked --offline -j2 -p wang-core --test hot_console_publication` on the isolated Windows stage.
- [ ] Validate this change with `openspec validate stage-hot-console-publication --strict` and record actual evidence before acceptance.
