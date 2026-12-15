# Windows verification: typed returns from a native scalar range

Measured source `cfe27abc9427bf787df270d7965097508dd187fe` (tree
`f3dad812424d5d2a0c1d41b4bbe24aa1326a60c8`), on public
`cd99414795b7d242f458fdf7f32df2d31dfaecfa`. The sole product change
admits already checked scalar return edges in the existing native range
planner; it does not change the checked graph, runtime, cancellation check,
calling convention, or structured path.

## Actual targeted Rust gate

On physical Foshan, one offline locked `cargo test -j2 -p wang-aot --lib`
with the `register_cfg::tests::native_scalar_i64_range_` filter,
`--test-threads=1`, and these two prior green cases explicitly skipped:

- `native_scalar_i64_range_emits_exact_checkpoint_and_checked_transfers`
- `native_scalar_i64_range_healthy_fixture_enters_the_vm_graph`

The first real run passed **3 of 3**, with 112 filtered out:

- `native_scalar_i64_range_keeps_other_loop_and_case_modes_structured`
- `native_scalar_i64_range_return_emits_two_distinct_typed_terminal_edges`
- `native_scalar_i64_range_return_keeps_case_separate_and_vm_results_exact`

The native compiler test observes the actual Win64 function-body lowering.
Two distinct success blocks return the selected branch's own arithmetic
result (separate parameter origins, same checked induction value). Both
returns are successor-free. The post-range result and the existing typed
cancel exit are separate, and the actual poll import is on the true range
edge. The fallback controls are compile/preflight only. The healthy VM
test records six real register executions and the six result lines below.
This is CLIF evidence for cancellation placement, not a real cancelled
program execution.

Job PID 31156 was enrolled before execution, returned 0 in 29.618 seconds,
drained both streams, and naturally reached Active=0 without forced
cleanup. One other heavy process tree on a separate cache was present
at each precheck. No separate CLI, Wang PE or strict validation ran here.

| Evidence in `native-range-return-cfe27abc` | SHA-256 |
| --- | --- |
| `receipt.json` | `0F3DB3AF539D2DAD859A64DE44BB9959F51ECCCA2FB368F2089FE8B4B3A261E0` |
| `artifacts.json` | `48455BCFEF5B92E2D0A3FC703A60FD708DA72F37CDF5714C1C297AD1A5AFF3D0` |
| `range-return.job.json` | `9D050F280568C564BD680B92DF85122DE2BB03CA1C24A692394A4BB4816D79B3` |
| Actual Cargo JSON unit `wang_aot.exe` | `95E225B5C2CC7A100F99AB9B23007E0E03134F9D1A6F142E11DA9FC2354CA9A4` |
| Actual matching test unit `wang_aot.d` | `C81CB00CCA7E6D65BFBFF8B4F8BD5CF8E6219BCD53A247E22E87BB033120DE8A` |
| `range-return.out` | `0660814E46C0F35A6FE645806CDB0C139CAD19394BBB9BB45B50351522CC958C` |
| `range-return.err` | `38A95460B090912D3D31C8884EAF860D02C1DA34CA2DEEC0780804B78C363B2A` |

## Pending real Windows consumers

Use `tests/fixtures/shared-native-scalar-range-returns.wang` (773 bytes,
SHA-256 `EAEFEC3C818DAEA7C6717AB26A2C1FC411870755E5B644E4FA7E32FBC0A5E74F`).
The expected stdout is the 19 bytes `114\n-75\n8\n15\n7\n111\n`
(SHA-256 `FBDB357D8E7F9433695CAA477D0D8725BBE5EA85104EC6CBDCF3ED5C3EAF25FB`).
Run the fixture with the one future combined frozen CLI through source,
source-absent ABI 2 cold archive, and a fresh plugin-free self-linked
Win64 PE. These external outputs and the scoped strict checks remain
pending; the unit proof alone does not claim them or close the full IR
contract.
