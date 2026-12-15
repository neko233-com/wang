## 1. Implementation

- [x] Preserve declared element keys and reject unproved ownership, recursion, invalid lengths and invalid indices.
- [x] Compute one aligned element interval and use the same checked initializer and projection plans in the VM and Win64 lowering.
- [x] Add direct layout, IR identity, positive and refusal sources and align the normative scope.

## 2. Focused Windows verification ([measured results](verification.md))

- [x] Verify the four layout targets (`fixed_pod_stride`, `fixed_array_fields`, `unsigned_value_layout`, `nested_value_layout`) alongside `scoped_write_window` in the shared locked/offline core run; record the initial test-locator failure and only its exact retry.
- [x] Check `tests/fixed-pod-stride.test.wang` with strict VM and format; inspect `wang layout main.wang --json` on an isolated copy. Verify alignment and offsets of Tagged, Aligned, Edge, Grid, Wide, and stable child fingerprints.
- [x] Use the same positive input via source VM, cold ABI2 archive without its source, and a real self-linked Win64 PE. Expect six LF lines: 123456, -6, 4294967295, 9223372039021348199, 18446744073709551615, 9223372039021348199.
- [x] Check only the mismatched declaration fixture `tests/fixtures/fixed-pod/wrong-name.wang.txt` as main.wang; expect E_FIXED_ARRAY_INIT on the second element. Never execute refused source.
- [x] Strictly validate this change and the foundation, language-core and type-system-generics capabilities; record actual scoped outcomes and unresolved gates.
