# Windows x64: replace checked packed POD rows

NEKO233, detached base `9ee9ecfd530c82302fce048b0572f068ced4c45a`. Existing immutable packed arrays and ordinary Wang plain assignment semantics are retained. The historical `execute-checked-store-plans` Windows VM/Cranelift evidence seals RHS-before-locator for plain assignments and distinguishes compound assignment's old read and conditional re-location. This change does not add compound row writes.

| Check | Result |
|---|---|
| `cargo check --locked --offline -j 2 -p wang-cli -p wang-embed` | Passed with existing warnings |
| `cargo test --locked --offline -j 2 -p wang-core --test packed_local_writes --test packed_local_records -p wang-cli --test packed_local_records` | 10 passed (4 CLI, 6 core). Source VM, freshly built/rechecked Wang archive, and a new default `bin-aot` PE each output exactly `1212\n`. Tests pin two nested/reentrant operands, read-to-write copy, old copies, untouched neighboring rows, exact checked nominal/target diagnostics, and an int8 signed dynamic store index. `wang layout` reports Point size 12, align 4, offsets 0/8; its 2-row slot is 24 bytes. |
| Actual failure processes | VM and PE success print `rhs\nindex\n7\nafter\n`. Negative -1 and endpoint 2 print only `rhs\nindex\n` and fail bounds; RHS trap prints only `rhs\n`, and index trap prints only `rhs\nindex\n`. VM also tests exact whole target span at signed extremes and runs another valid call afterward. A direct VM raw-area test verifies invalid ranges leave every word unchanged. |
| `cargo test --locked --offline -j 2 -p wang-core --lib real_replacements_reuse_raw_words -- --nocapture` | Actual nested calls peak at 30 u32 words and retain capacity of 30 (120 raw bytes for 2+8 concurrent rows). Two cold growths, zero growths across 32 warmed replacements, no live words left after return. This does not measure total VM memory or allocations. |
| Native row allocation counterpart | Fresh PE executes the full construction, mutation, nested reads and asserts with only stdout removed. `WANG_AOT_MEMSTATS=1` reports `alloc_n=0 alloc_bytes=0`, measuring Wang-runtime allocation only. |
| MSVC `dumpbin /DISASM` and `/RELOCATIONS` on the freshly emitted COFF | In `replace`, native calls `replacement` then `index_once`; `cmp rax,2; jae` precedes stack base `[rsp+20h]` and `imul rax,rax,0Ch`. Three `vpextrd` stores target dword offsets 0, 4, 8; no fourth word or `wang_obj_*`/`wang_list_*` relocations. The two-row payload occupies `[rsp+20h,rsp+38h)`, not the entire Win64 call frame. |
| `wang format tests/checked-mutable-packed-local-records.test.wang --check`, capability/doc consistency, strict change and both active specs, staged diff whitespace | Passed |

No general array or row borrowing, field/compound writes, var by-reference ABI, larger capacity, optimized/annotated/async or opt-in task execution claims. No cross-platform or full stable gate here.
