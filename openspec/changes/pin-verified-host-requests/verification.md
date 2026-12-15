# Verified Rust requests: focused Windows x64 receipt

Measured detached source `1f028c6de61f7ba08a28ddd8b8585339f8c7a6b1`
(tree `aea3b797495eb650c0f16f763aac74622e19f39b`), based on
`e868c787fc81b31f9e87fa7dc8a612b286029405`.

```pwsh
cargo test --locked --offline -j2 -p wang-host --lib verified_requests::tests:: --message-format=json-render-diagnostics -- --test-threads=1
openspec validate pin-verified-host-requests --strict
openspec validate hot-reload-modules --type spec --strict
```

One private Windows MSVC Rust-host run passed all three selected tests:
4 filtered out, 0 ignored, and 0.01 s reported by the test harness.
The target was independent, the previous host evidence and binaries
were unchanged, and there was no competing Cargo root at either launch
check. Both targeted strict validations passed with empty stderr.

## What actually ran

- `verified_requests::tests::old_in_wang_call_survives_publication_and_retires_after_return`:
  the first request had already entered a checked Wang function and its
  nested `Time.NowMs` operation, on its own Rust thread and VM. Its
  explicit local virtual-clock implementation acknowledged that point
  and waited for one release. The harness checked that A had not ended,
  published the freshly verified graph with reordered imports and a renamed
  declaration, and completed request B at the same stable symbol with
  `227` before releasing A. The old graph was not yet retired. A then
  returned `117` from the original generation and its owner joined.
  Only then did the observed old-graph retirement become true. Each
  handshake receive had an eight-second bound and each send was nonblocking.
- `verified_requests::tests::only_current_owner_can_publish_and_abandoning_a_lease_retires_it`:
  identical bytes did not authorize a foreign or stale offer. A prepared
  reduction of clock authority did not reopen when later offered a wider
  candidate. Dropping the last unused old lease released its graph.
  The new pure request returned 1 without calling the provided clock.
- `verified_requests::tests::rejects_state_signature_and_unapproved_clock_before_publication`:
  refused a hot global, OS time or sleep in an unused helper, console,
  task admission, an external declaration, a denied clock, a changed
  service signature, and a wrong scalar width before execution. The
  unchanged valid caller subsequently returned 17. Rejected programs
  did not run.

These are stateless, bounded test cases using the actual opt-in Rust
entry and a linked Win64 test image. They do not prove that arbitrary
caller code or Wang recursion is preemptible, general persistent or
cross-request state, ABI2/native/DLL/C compatibility or unloading,
foreign resources, TCP, external callbacks, or caller TLS. Nothing in
the default interpreter, stdio worker or archive/C modes was executed
in this gate. No full release gate was run.

## Process evidence

All three exact Jobs entered BeforeExecution and reached exit 0, both
EOFs and zero active members naturally. No process stop was needed.
The original roots were gone and the focused scratch was empty.

| Gate | PID | Exit | Active at root → final | Measured / limit ms |
| --- | ---: | ---: | ---: | ---: |
| Focused Cargo | 94348 | 0 | 0 → 0 | 59916 / 300000 |
| OpenSpec change strict | 88096 | 0 | 0 → 0 | 532 / 20000 |
| OpenSpec canonical strict | 89488 | 0 | 0 → 0 | 466 / 20000 |

SHA-256 of retained evidence:

```text
B85672929452BE75278E9ECA25ACDB40EF557978048905110D4811019ED15025  inputs.json
0BF18F01ADDEB64AE00EFAC54EDAB69406879434707E06D8801CE56A10EF86C7  compiler-artifact.json
A4D419AEDDAE68C6780E13B8933DFCA58F9A68D2AF8D58F9169757D6A25416A0  artifact.json
337F2E95422F51ED288CFC5174A21006DEFE3F23E4A5AB582A42003D5AE5566B  actual wang_host Win64 test image
8C790739E74D5158E7988D2CE9077633AC71942800323152D177EEC0A370D1FE  wang_host test depfile
1B104AA4823A6048A0D71533790B57862DF4BB45B41F91EEA755DE1EB5A9DE27  wang_core dependency depfile
5B6663BC09002E9CA84951F97BB68E37542B49A9B916FC97A8470DC862CEC6E9  focused.out
0A3339DD7E479F0FB17D3A1458FC78C289E1B34DA90466290011E2FCE23B0114  focused.err
9753C4C802A8CB9FB0335644468F86B1C103B47DAF8F200CD0BBBD2C6A147E68  focused.job.json
84462DC3D2885BAD7A185292A7B394014F8F3C8EB5AB57FB0DB57CBDB660556C  change.out
E60E1E65302670955A16109601600E07D182B3984CCD41BDEA2756CDE104BF68  change.job.json
F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB  spec.out
94FDE84D0F03C00EB8200EBED7016AD1D2D3F29F675FD3388E923AEA952DAD9F  spec.job.json
```
