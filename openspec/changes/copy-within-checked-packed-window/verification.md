# Scoped Windows verification

Passed on the combined W83 Windows x64 candidate. The two selected Rust cases, all five application stages and the dedicated strict check are recorded in [W83 verification](../../../docs/windows-w83-validation.md).

- Core exact `ir::packed_read::tests::packed_within_binds_one_exact_write_birth_and_three_ordered_int32_operands`: real checked borrow/operand metadata, mismatched metadata refused, and the same healthy application accepted by the checker. No invalid program is executed.
- AOT exact `packed_list::copy_within_tests::checked_within_copy_guards_one_directional_word_pair`: actual internal CLIF dispatch, complete bounds branches ahead of the single 32-bit load/store, actual right-overlap and direction value, no call or FP conversion in the copy body, and checked fixture COFF from the ordinary compiler path.
- One bounded healthy application across source, isolated source-free ABI2 and actually linked default Win64 PE. Padded backing and nested loan; overlapping right and left copies, disjoint copy, range misses, valid end-empty and equal starts, no erased storage, immutable copied-out scalar, no length/capacity changes, ordered operands. The pure word oracle below is decimal with LF after each element, independent of the program and compiler.

```text
1065353216
1065353216
2147483648
1
2143289344
1065353216
2147483648
1
2143289344
2143289344
2147483648
1112014848
1114636288
1147207680
1112014848
1065353216
2147483648
1
2143289344
1065353216
1114636288
1147224064
9
10
11
12
13
```

No prior million-row, old-window or platform-wide replay is required. This plan does not claim generalized borrowing, physics throughput, arbitrary raw NaN ingestion or full containers/views acceptance.
