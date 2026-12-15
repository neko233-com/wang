# Scoped Windows verification

Passed on the combined W84 Windows x64 candidate. The two selected Rust cases, all five application stages and the dedicated strict check are recorded in [W84 verification](../../../docs/windows-w84-validation.md).

1. Core `ir::packed_list::tests::packed_integer_owners_keep_exact_birth_types_and_the_shared_slot_limit`: positive checked owner identity across mixed and same-type frames and checker-only refusals for wrong element, third owner, and growth through an actively borrowed alias.
2. AOT `packed_list::integer_lane_tests::packed_integer_scalar_carriers_use_the_shared_word_and_extend_by_type`: the live lowering emits one I32 word, sign-/zero-extends by checked element and compiles to real AMD64, with the same checked positive program emitted to COFF. No old structural test or program replay.
3. Exact healthy `tests/fixtures/packed-int32-uint32-owner-views.wang` consumes the same frozen executable through source, creation and execution of isolated source-free ABI2, default Win64 self-link and direct PE execution. Exact independent expected decimal stdout with LF after each row:

```text
-2147483648
2147483647
-2147483648
-5
5
8
2
2147483648
2147483648
4294967295
4294967295
3
4
3
4
2147483648
```

This spot check exercises same-type transfer, a non-overlap word copy, growth of an unrelated owner while a loan is still live, alias growth following the same owner, typed value reads and the F32 negative-zero control. It does not replay the W83 overlap proof or the million-element allocation benchmark, and does not measure throughput, general allocations or cross-platform support.
