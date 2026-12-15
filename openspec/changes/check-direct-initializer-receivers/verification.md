# Windows checker verification

Source `618aefcb92b0b5bf3910b88926ab14bffa182fb0` (tree
`2ec97101a47a505ab154092b49e359b3b7fcd76c`), Windows x64 MSVC,
2026-12-15. One clean private target, default settings, no WANG overrides,
dev and test debug information disabled. No other Cargo root at launch.

## Result

`cargo test --locked --offline -j 2 -p wang-core --test global_interface_parameters --message-format=json-render-diagnostics -- --test-threads=1`
passed **5/5**, with no ignored or filtered tests. These tests call
`build_sources` on 12 in-memory projects: three accepted controls and nine
diagnostic cases. No Wang initializer, rejected program or native Wang
application was run.

- `both_visited_and_memoized_facts_distinguish_the_actual_class`
- `imported_lookalikes_do_not_supply_the_local_implementation`
- `rebound_arguments_skipped_calls_and_operand_precedence_are_preserved`
- `shadowing_ends_at_scope_exit_and_starts_after_the_initializer`
- `the_parameter_index_and_checked_selector_both_matter`

The observations cover a direct helper with an immutable global argument:
the selected implementation, parameter position, same-named imported
definitions, root diagnostic span and reader notes. Passing after a mutable
receiver is reset to `new Eager` is a control against inferring the old class;
it does **not** prove general tracking of mutable values. Unknown dynamic
receivers, forwarded parameters and multi-hop inference remain outside this
proof. It does not cover VM/native dispatch or all of nullability.

Both scoped strict checks passed (**2/2**):

- `openspec validate check-direct-initializer-receivers --strict`
- `openspec validate language-core --type spec --strict`

## Process and artifact receipt

All roots entered their own Windows Job before resume, returned code 0, were
waited on and reached EOF on both streams. Cargo (PID 109768, 300 s limit)
reported Active=0 at root exit. Both strict checks (PIDs 8508 and 66936,
20 s limits) briefly reported Active=1 after root exit. The remaining
members were not identified; all three Jobs drained naturally to Active=0
within their deadlines, without forced cleanup.

Cargo reported a fresh AMD64 Rust test harness and its dependency sidecar
under the isolated target's `debug/build/wang-core/9be43abff8f96904/out/`.
The sidecar includes the focused Rust test and the existing
`f2-global-interface-read.test.wang` fixture. These hashes identify local
artifacts and the retained raw evidence, not a portable build guarantee.

```text
24ED9DEF5789F50FD78245780B8247AD0B56AD9ED725A1D3673B4FF3DCEF6656  global_interface_parameters-9be43abff8f96904.exe
006624EE79EE19DBEAF24716C0EFA7E0CA219598209B9ABE147BAD489D76FCD8  global_interface_parameters-9be43abff8f96904.d
DB4D998588BE621251A21A596890C7049639443168E513CFBC1B94C57EF42B12  artifact.json
6A08B90CB470C8E24EC6604C5F6C70B1184B8A154943578CD901668063AD9728  compiler-artifact.json
5E8215501FEDF61E9882E5094CB8A7BAA327FE8A8D031B1D16E7E6CFFA0521C3  candidate.json
A62A0F45B771DE7C6D69C7D2DC9AEA77AB41881C4309B647F85A55716F0077C9  inputs.json
DBE48E0CFAD303901BED8CFF77CF518CA209DEEE5770074F6B0ACD8C95D02411  occupancy.json
0901DAD9E5121A3D6478DE00B18C4CDA3F6468A31924BC4FA9BD0090563B8398  bounded.ps1
51E24A289A8431D0AC3DFC650D44E1EEFAD4C78EE73EE7A7A07D968D91A98433  focused.job.json
0282205E365B90F9EC86FB3E572D6479B75ABFCB5EF8DE0307B18BED633F3459  focused.out
1013B8F7EA1216F8CCAAB990FBD7B11172BD9E3DE59CB85E562A74147C77E534  focused.err
70475625A208EDB63D6435BB589C97C3ECD84C5DAD3C4CC7B3DD8B2544341EE5  change.job.json
A3E246A2EF11545F3024613E4966A3BC8F07201942BCC7974CC37EAA903CEEE1  change.out
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  change.err
1249F52CB62222413657179FCD68E1C9D8F1F9F75B0FC2CA76047AA87DC846D3  spec.job.json
C466F6E4107F2C250BC78619C88F105C2388FCF03CC4777C44A822912F97316F  spec.out
E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855  spec.err
```
