## 1. Checked scalar inference

- [x] Limit deferral to the inert wide integer leaf and use its own slot's concrete uint64 context.
- [x] Add the two-module, opposite-tuple and exact diagnostic controls.

## 2. Focused verification

- [x] `cargo test --locked --offline -j2 -p wang-core --test specialized_wide_literals --test specialized_generics --test checked_wide_integer_literals -- --test-threads=1`. Inspect both instance reuse and exact refusal spans.
- [x] Run `wang test tests/b04-specialized-wide-literals.test.wang --strict -j 1` and the read-only formatter check on that source.
- [x] In fresh scratch copy the fixture as `main.wang` plus the original `fixtures/b04-generics/{left,right}.wang` relative to it. Run `wang run main.wang`, `wang build-lib main.wang` and `wang build main.wang --no-plugins -o native`. Run the archive in isolation without sources, and the self-linked image named by the native manifest. All three outputs must equal `1234\n0\n9223372036854775809\n` byte for byte.
- [x] Validate this change with `openspec validate infer-wide-integer-slots --strict`. No broader generics sign-off.
