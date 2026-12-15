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
