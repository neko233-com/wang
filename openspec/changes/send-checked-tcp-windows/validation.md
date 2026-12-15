# Validation plan (not executed)

When authorized: `cargo test --locked --offline -j2 -p wang-core --lib -- tcp_send_window_ --test-threads=1`. Only a pure range test, fixture proof identity/capability test, and static checker rejection/legacy separation test. Do not execute any rejected program.

Use one already-built Windows CLI. Five bounded BeforeExecution Jobs: source VM, pack, cold ABI 2 with no loose source, isolated Win64 self-link and direct AMD64 PE inside one native Job, and `send-checked-tcp-windows --strict`. Record both EOF and natural Active 0. The fixture only owns 127.0.0.1:0 sockets, uses finite buffers and socket read timeouts, and performs no remote access. Require an ABI 2 archive containing exactly its one fixture module, no links and exact Bytes/Net. Do not rerun the old example or benchmark merely to compare the migrated source.

A successful send copies no payload in the language/runtime adapter. In the independent oracle, copy the payload bytes `00 ff 80 41` into indices 2..6 of eight caller-owned bytes with canaries `11 22` and `33 44`; send only those four bytes. Follow with an exact-end empty send (returns zero) and one normal marker byte `5a`. The trace contains exactly three evaluations with values 11, 12, 13. Verify the on-wire bytes, receive owner and trace, counts, and independent five expected LF-terminated lines (41 bytes,
SHA-256 `550922FCD53FA9F941C5F425741A792AEDCAC2546892DF4E2987DD50E0D24FD1`).
Fixture SHA-256: `E24B4505B45E16054CD3F4F840E58EB6921C0CE7D7B91A66639924A7B15432E2`.

```text
00ff80415a
112200ff80413344
030b0c0d
4
0
```

Do not infer generic view safety, transport atomicity, Linux, macOS, mobile or Wasm compliance from this Windows slice.


## Measured Windows Core group (partial)

On exact source `28e24fa13a7263e35b5a8a6e406c0aa95390d1ff` (tree
`9aedab0c325aa7d0aa15eb0ef45dfc3aca1c3bef`), the single
`cargo test --locked --offline -j2 -p wang-core --lib -- --test-threads=1 tcp_send_window_`
command returned **3 passed**, 197 filtered out. This covers signed range
and result-width math, exact cached checked site and private local owner
identity, mandatory Bytes/Net metadata for the healthy source, and
checker-only rejection of aliases and reuse of the private receive fact
for existing growth or callback windows.

Windows enrolled Cargo before execution (PID 90732, 180 s limit).
The authentic Cargo exit was 0 after 59.117 s. Both captured streams
reached EOF. There were no active processes at root exit or cleanup and
no stop was requested. The receipt bank is `net-send-window-core-28e24fa1`.

| Receipt or artifact | SHA-256 |
| --- | --- |
| `receipts.txt` (11 indexed files) | `632E162EB680825514E08F25C408B201253E03EA0B558AA60D4131F96B10D4FB` |
| Scope and artifacts, `artifacts.json` | `ADE33E1F77AB9A2E81EE4E3D0B3F90BB9B817D3E7776B4DBDD5FFE23B2D0F79F` |
| Authentic Cargo stdout, `test.out` | `FE615B60660299F1096DA8933ED3A941B0DC9DA6CA404B525708D0CCA2E59B15` |
| Authentic Cargo stderr, `test.err` | `F68DF05EE4918D9474B256AA81EE4E985FC49CFBC48E0966215FF7B7F2D2BF12` |
| Job result, `test.result` | `597026CC382E40561E614EBE7301881A48D0D012C1BD45E9F614645ADFFD3CE8` |
| Job exit and cleanup, `test.cleanup` | `767F0F88804787884F69E7A59DB377B55614FFF001C01128E34961FC60885A9C` |
| Actual AMD64 Rust unit, `wang_core-2f0902cb067af24b.exe` | `C54CF83C8241765CEF64E7AC0CAF8D73A16146E14926CAEC97913F0054550E3C` |
| Actual matched Cargo unit dep-info, `wang_core-2f0902cb067af24b.d` | `526AE0E920F1FEE08F4A158034DFCBFDCEFD9E9C5FD424192A77A028D03EC4F6` |

No listener, session, credentials, public traffic, or Wang application was
used. Neither the healthy fixture nor any rejected program ran. The
source VM, source-free ABI 2, Win64 code generation and standalone PE
transport behavior, and strict change validation still await the one
shared CLI. This is not a runtime, AOT, or general view-ownership claim.

## W72 integrated verification

The frozen Windows x64 MSVC CLI from `1d6cef46390477976e74488efe716dc2f54c09f4`
ran only the owned loopback fixture. Each execution bound its own
`127.0.0.1:0` endpoint, connected to the port returned by that listener,
and closed its own sockets. Source VM, a source-free ABI 2 consumer and
an actually self-linked Win64 PE printed identical five LF lines (41 bytes,
SHA-256 `550922FCD53FA9F941C5F425741A792AEDCAC2546892DF4E2987DD50E0D24FD1`).
The archive had exactly one module, no archive links, and required
exactly Bytes and Net. The bounded reads protect the machine; success
comes from the observed counts and bytes, not a timeout. No outside
endpoint, OS setting, or installer was used.

All five scoped checks passed including dedicated strict validation, with
genuine exit 0, both streams closed and no Job members remaining. The
canonical stdlib-network spec was checked separately. Functional receipt
SHA-256 `815EF39C6AD7F108F9BD26AC7D008AF4DFFFD189021C09A89E4A0D98797EAB7D`;
receipt index SHA-256
`23495041A9291ABE56805B3B04B52EF862FCADBD29022DDDDE22F30921C656F5`.
This does not certify general borrows, public endpoint behavior,
bandwidth, or socket failure atomicity.
