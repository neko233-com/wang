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

## Actual Windows consumers and change validation

The first Windows consumer gate used the frozen default W67 CLI from
`7d9e833dc2f8ee740e81ae1a702f07e6f08c98b8` (tree
`3a6f665b5cdac9916ca4472a3360381e8a0db8a8`). The Range planner, checked
register graph sources, interpreter register code, fixture and change
specification matched the measured Range source. The shared producer
bank `shared-inline-pod-range-7d9e833dc2` retained these pins:

| Producer evidence | SHA-256 |
| --- | --- |
| `wang.exe` | `8829E47324614D7ABA727C57D44429FEA19F79E82FD40A13A3B85B2E83BDC041` |
| Fresh aggregate `wang.d` | `46B888B70517A51660BB8B6F6CE6618E138720C06825C5B479CD3B685649E261` |
| `receipt.json` | `78B8F7DC222C6ED9693BB7EFD3C1CC3EB41058472DEB08A87EA66B7999C330D0` |
| `artifacts.json` | `E39BD2234D8C2D89D99CC3AB73F70E962BE9BDB0413A0528AB51D00B2E721586` |

The exact 773-byte fixture `tests/fixtures/shared-native-scalar-range-returns.wang`
(SHA-256 `EAEFEC3C818DAEA7C6717AB26A2C1FC411870755E5B644E4FA7E32FBC0A5E74F`)
printed the same 19 bytes, `114\n-75\n8\n15\n7\n111\n`, on source execution,
source-absent ABI 2 execution and direct Win64 PE execution (SHA-256
`FBDB357D8E7F9433695CAA477D0D8725BBE5EA85104EC6CBDCF3ED5C3EAF25FB`).
The archive contained one `src/main.wang` matching the fixture byte for
byte. The loose source and manifest were removed from their original
names before running the archive from a separate directory with an
isolated home and cache. Its only stderr was the standard 97-byte
installation banner (SHA-256
`8DC4FC96F2185D20C0C4C88C100A4906669D9FBD5084C0D7DF72483950CFBE6B`).
An independent source copy linked with `--no-plugins` into a real AMD64
PE32+ self-linked executable with no appended archive. The executable
was run directly from a directory containing only that image.

| Job | PID | At root exit / after drain |
| --- | ---: | --- |
| Source run | 6040 | 0 / 0 |
| Build ABI 2 archive | 17560 | 1 / 0 |
| Cold archive run | 70224 | 1 / 0 |
| Link Win64 image | 82348 | 0 / 0 |
| Run Win64 image | 48212 | 1 / 0 |
| `openspec validate return-from-native-scalar-range --strict` | 25924 | 0 / 0 |

Five healthy jobs and the change-specific strict check passed once on
physical Foshan. All six were enrolled before execution, returned 0
within their 15-second budgets, reached EOF on both streams, and
naturally reached Active=0 without forced cleanup. The consumer gate
did not build the CLI, execute any rejected programs, run the canonical
foundation strict check, or verify runtime cancellation or full P0 IR.

| Evidence in `native-range-return-consumer-7d9e833dc2` | SHA-256 |
| --- | --- |
| `gate.ps1` | `ECD97CC6486384DBF44C0BF51B832BFA4576524CB6147FF8036EF0DFE9BBB37E` |
| `inputs.json` | `D30DF5ADE6DBB8A7F4F736456D99DFCE5C90A32A59036F641DB48DB537B07329` |
| `receipt.json` | `26F375C2F869673779A8771F6C6DDEA93E7AEB264BB791BFBA3D4DBDEC0F9300` |
| `artifacts.json` | `316224FC2E2DD7EE3ADFDE671AE2E2FA2A3B77F0540A9F0F7AA459CF535A5601` |
| `range-return-strict.job.json` | `699223D432B46A29F86BC634AF238E2CAD394E4A7815196FE3C9B6B62022D582` |
| `isolated.json` | `D2BBE1292C6BF8DD94684C0A8DB476374F039F4A29CCCC5C866CCFB2E021E5DE` |
| `app.wanglib` | `B6A05E3AA61DCAAF4ACB9ED7175A375466F44F0AE15BBF974C15BB11CB68BD37` |
| `shared-native-scalar-range-returns.exe` | `912D87969052626D1AD9AB61C3F7B4EC7331C350C7930A36860B1A08E13F9A1A` |
| `wang.pack.json` | `21BE65DC0E2C34FE818B661FD3977142FA3BD87F96590685212507350D7C764D` |
