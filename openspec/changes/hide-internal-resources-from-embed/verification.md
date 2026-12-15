# Windows x64: resource boundaries in wang-embed

Measured on Foshan, revision `e5cff8da261f0782c28ab84284a44fd5fa6df17c`, tree `a18a29377d8d80987b38db36b2e44ca015d4878b`.
The following checks ran once, in order, using a fresh private Cargo target
and no Wang environment overrides. The Rust integration test exercised
the embedding API in-process; it was not a separately linked C host.

```text
cargo test --locked --offline -j2 -p wang-embed --test runtime_resources -- embed_resource_guard_ --test-threads=1
openspec validate hide-internal-resources-from-embed --strict
cargo build --locked --offline -j2 -p wang-embed --message-format=json-render-diagnostics
```

## Observed results

Three tests passed on the first run, none ignored or filtered out.

- **2.1** `embed_resource_guard_typed_entries_precede_user_code_and_replacement`:
  functions returning Channel, Task or CancellationToken reported
  `UnsupportedValue` without printing or replacing the output. A new
  entry taking Channel was rejected before replacement. The previous
  `health` function still returned 47; no handle was issued.
- **2.2** `embed_resource_guard_opaque_class_and_list_keep_other_items_accessible`:
  the Mail instance, list and JSON value acquired three independent handles.
  A newly created, closed Channel erased to `any` was refused as a result,
  a child by key or index, a retained child and a list iteration item.
  Output, cursor, destination token, last result and handle count stayed
  unchanged. Siblings returned 13 and 29. Releasing all three handles
  returned the live registry count to zero.
- **2.3** `embed_resource_guard_checks_callback_inputs_and_return_before_dispatch`:
  a real cancellation token through `any` and a declared cancellation-token
  result both caused a host error. The callback counter stayed zero, the
  output kept its sentinel and no handle was registered.
- **2.4** The single scoped OpenSpec check returned
  `Change 'hide-internal-resources-from-embed' is valid`.

## Collection

The test command compiled the crate. The one subsequent build reported
`fresh: true` for `wang_embed`, reusing that target rather than compiling
a second DLL. The dependency file identified the same checked-out source,
including the host and record modules. Both Cargo logs reported the three
existing unused-code warnings for `fixed`, `merge_into` and `export` in
`crates/wang-core/src/reflection.rs`.

| Job | PID | Deadline | Active at root exit | Active before cleanup |
| --- | ---: | ---: | ---: | ---: |
| Resource tests | 104360 | 300 s | 0 | 0 |
| Scoped strict check | 76736 | 20 s | 0 | 0 |
| DLL build | 125324 | 300 s | 1 | 0 |

All three entered private Jobs before execution. Each exited 0, was reaped
and reached EOF on both streams. All Jobs drained without forced cleanup.

| Artifact | SHA-256 |
| --- | --- |
| runtime_resources.rs | `B5A8BBB02734C815460F1983DB07123CE501FC1310CE26E4BC1CC425542CB6F4` |
| wang_embed.dll | `99806A305119700578884C5799802BEE97C20196DFED7BBFA4D8E574E160D514` |
| wang_embed.dll.lib | `136B8F2C5A667BA5A49CEBEE586BFF891CC8BD404EBF196A5E01E99BB9774CBD` |
| wang_embed.d | `030ACD99787ED94718F701B961882BACD34B11B40DCB62862037FE5967E0E84D` |
| build.jsonl | `B53D14F25DB4A258FC298097C7BBB823D87D339E5627472E345C65DA693F81C9` |
| runtime_resources-7c325310243c5f2c.exe | `CCCB4F8976EEE57618F08C6CEF4E8A0A8ABE0AA5DCDE0A9EF63ED0101E524E61` |
| runtime_resources-7c325310243c5f2c.d | `257C1EB4AB453523FBC17413D7A53866B04F86ED464AC79E41F28BEE1BDD11FA` |
| Gate | `AA875511BAD34A5E606BA50FE074F8DD3B55A8E969DA4DD91705703C141735A6` |
| Input manifest | `36733D840F1A946251982BE936D45332F107956C73EC523939862A917AF43879` |
| Test stdout | `DBEB8D499792CEEFEA25C605E1628EB96B35438771B89154ABA12F89A5267672` |
| Test stderr | `E2AAF9DFA4A3C4B6EAC2303E53E6AD09BEA36DD97AB56979CEA9CF88E9BA4E81` |
| Scoped strict stdout | `28648CC33586936D19C50DBF7F2C8C455381B75175514E59FA15B5D3887FDA0B` |
| Build stderr | `3CB538C1E353E643EE11AADF483F4B9208BF68D75AFB969F38EC3ED3988B0404` |
| Combined receipt | `C9D996CF5916B7FB88D9193F9A9F355A13F32501B0E1ABDD8B8EBCED48EB56F4` |

This evidence concerns the tested embedding boundary only. It does not
verify C persistence, general ABI completeness, resource lifetime outside
that boundary or another platform.
