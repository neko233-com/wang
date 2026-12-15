## 1. Implementation

- [x] Bind both owner positions to checked declaration, source IDs and local transfer proof. Preserve existing tagged values and non-POD exclusions.
- [x] Hold a real pending strong during the second operand in the VM and in Win64 lowering. Commit complete copies or replacements, then release the outgoing members in reverse order.

## 2. Windows acceptance

- [x] Run the focused owner-record core group. Check the two layouts, duplicate retains, early exits, invalid placements, and a recoverable VM failure during the second acquisition.
- [x] Inspect the generated native test control flow at both allocation sites and at replacement. Prove the prefix and the original destination are cleaned once without counting placeholder owners.
- [x] Verify the healthy fixture with strict VM, layout and format queries, then compare source VM, source-absent ABI2 and self-linked Windows PE outputs. Check the rejected fixture without running it.
- [x] Validate this change plus foundation and ownership-memory with offline strict checks. Record measured results and unresolved boundaries.

## 3. Reproduction

See [the measured Windows x64 results and scope](verification.md). Reproduce on one compiler revision with its matching runtime assets:

```text
cargo test --locked --offline -j2 -p wang-core --test owned_arc_pairs --test owned_local_records -- --test-threads=1
cargo test --locked --offline -j2 -p wang-aot --lib -- native_case_tests::paired_owners_roll_back_only_acquired_members_before_the_old_destination --exact --test-threads=1
wang test tests/owned-arc-pair.test.wang --strict -j 1
wang format tests/owned-arc-pair.test.wang --check
```

Use the same fixture bytes as `main.wang` in an isolated directory. `wang layout main.wang --json` should report a private pair, size 16, alignment 8, offsets 0/8, both `arc<int64>`. Run the source with `wang run main.wang`; create `wang build-lib main.wang -o program.wanglib` and `wang build main.wang --no-plugins -o native`. Move the loose source away. With a new home run `wang run program.wanglib` in an archive-only directory; run the generated x64 PE in a separate image-only directory. Expect `1234` then `paired owners passed`, each with one LF.

Separately use the LF copy of `tests/fixtures/owned-arc-pair/extract.wang.txt` as `main.wang` with `wang check main.wang --json` only. Expect `E_OWNED_RECORD` on `value.left` at bytes 176..186 (8:19–29). Run offline `openspec validate own-two-arc-fields --strict` and `openspec validate <capability> --type spec --strict` for each affected capability.
