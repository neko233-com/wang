## Measured Windows scope

Candidate code a76f1c988e32df9f7ee57ad2712290662477b62b (tree e2ea4f8f7906ce738299c4e018760958e7f658a1), using a naturally completed, measured stock CLI SHA256 A633EEDAB62235D7131945A7EC62D562764B026E0274BFAA5CB6ED1B207C566F.

On Foshan / Windows x64, each isolated route started from the same independently known 44-byte V1 source and a distinct six-byte current asset. All six real app invocations first returned `LimitExceeded` at budget 43 without replacement and checked that read remains denied after revoking traverse; budget 44 then published the same 56-byte V2 in all three routes. The original source remained identical, the companion lock was closed but retained, and the output roots contained no staging residue. This is a physical exact-limit test at 44 bytes, not an observed physical 1 MiB boundary. Pack and self-link were two additional producer invocations, not application runs. All eight processes enrolled before execution and reached exit 0, both pipe EOFs, no forced cleanup and zero active processes.

| Artifact | SHA256 |
|---|---|
| Raw gate receipt index | 1EA6A300172019E50DFD315C338AB71D39F12F9A3809937696511858AD2CCE60 |
| Final app receipt | 7B219E7D7675C23C407F6AC672AF179F9AB4DEEB5E7F29FDCB301DECA52BC2DE |
| ABI 2 archive (six embedded modules, no loose sources in consumer) | 46A3B72ED630B0A65A8EF31E6160A9102EB5A286B977BB7A64A0BF0FE6ED2D03 |
| No-plugin AMD64 PE (actual kernel32-only imports) | 416AC757E3E624AC538B24696715BE03E416D9DC784BB6F88789F12BC0953632 |
| Published 56-byte V2 | F16E425A8D36483AA2081DC9B589ED1E5DD48280DC85680A35323F0C18892C8B |

## Reproduce the checked behavior

Follow the [level fixture and seeded bytes](../../../examples/level_table_migrate/README.md), using distinct private source, archive and PE working directories with the 44-byte source and a current asset different from the expected V2. Invoke the explicit `src/publish.wang` entry, not the manifest's default in-memory example. Use the same working directory for refusal then success within each route.

- Source: `wang run <fixture>/src/publish.wang -- --probe-budget`, then `wang run <fixture>/src/publish.wang`.
- Cold: `wang build-lib <fixture>/src/publish.wang -o app.wanglib`; copy only the archive to the cold root. Run `wang run app.wanglib -- --probe-budget`, then `wang run app.wanglib`. Do not copy the valid producer-only app.pack.json or any loose source.
- Native: `wang build <fixture>/src/publish.wang --no-plugins -o <output>`; copy only the AMD64 PE to the PE root. Invoke with the actual single argument `--probe-budget` (no intervening double dash), then with no arguments.

Targeted Rust checker/reader execution and strict OpenSpec validation are tracked separately. No new platform or release approval is asserted.
