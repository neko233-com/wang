# Validation: paired packed float32 owners

This is a plan, not a verification receipt. Use one focused Core filter group for the three `packed_pair_` tests plus existing binding and rejection controls: `cargo test --locked --offline -j2 -p wang-core --lib -- packed_pair_ packed_float32_only_admits_the_exact_owner_and_local_aliases packed_float32_owner_is_not_a_general_list_or_erasable_value --test-threads=1`. Check both backing identities and release with VM-private weak references; compiler refusals only use checked source and do not execute it. No intentional low-memory run.

Use one shared measured Windows CLI and `tests/fixtures/packed-float32-paired-frame.wang`: format, actual source VM, create an ABI 2 executable archive, consume it without loose Wang source and with a fresh home, self-link a real Win64 PE and execute the PE without CLI or a plugin. Confirm original archive source, both `Bytes` and `List` required, no links, and exact empty diagnostic streams except the known cold installation message. Verify the same 120 ASCII bytes, 15 LF-terminated decimal rows, in all three outcomes. Independent expected SHA-256: `1975A90D39274FEB58A439C385E9E9C6BFEB81170BD39AB848189518AE89AC4D`. Independent reference: update [10,20] twice by [1,-2], keeping 100 and 200 as sentinels; add the scratch scalar 1 to the second coordinate; grow [1,-2] to [1,-2,-4] while the position range is still live, then set velocity ordinal 1 to 12−17. Convert scalar values to IEEE binary32 unsigned bytes, not via Wang.

```text
2
1094713344
1098907648
1099431936
4
4
3
4
1120403456
1094713344
1099431936
1128792064
1065353216
3231711232
3229614080
```

For `tests/fixtures/packed-float32-paired-allocation.wang` only: format, self-link and run its quiet Win64 PE with the existing process-local `WANG_MEMSTATS` measurement. The two capacity-8 owners each allocate a 24-byte descriptor and a 37-byte request (36 payload bytes including length + one trailer). Under the existing small-bucket rounded allocation and 24-byte allocator block header these are counted as 56 + 88 bytes each. Grow one to capacity 16 under the other's read loan: one 69-byte request counted as 152 bytes before releasing the old backing. Expected in this fresh empty process: 5 allocs, 440 allocated bytes, peak 440, 5 frees/440 freed bytes, 0 current, no stdout. The measured boundary is existing instrumented small blocks, not OS RSS, broad heap/GC behavior, failure injection or a zero-allocation contract.

Validate `admit-paired-packed-float32-owners` and canonical `foundation` individually with OpenSpec strict. If the combined milestone also changes foundation, run that canonical strict just once on the assembled exact source. No full, non-Windows, native optimizer performance, generic List, async, ABI, or invalid-runtime validation.
