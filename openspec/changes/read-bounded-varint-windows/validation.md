# Windows validation plan (not executed)

Use one future frozen Windows CLI with the exact changed `binary.wang` and `framing.wang` embedded bytes. Same bounded BeforeExecution supervision, raw stdout/stderr EOF and natural Active 0 as existing focused consumers. Scope: source VM, ABI 2 build/install and source-absent archive, real Win64 self-link and direct PE, and the dedicated `read-bounded-varint-windows --strict`. Verify the exact archive module closure and compare the three streams to the same independent oracle; no platform extrapolation. A short source VM control using the untouched `examples/stock_delta.wang` verifies its existing 2 LF / 39 B output (`FAE5ACC35885F5D843109916DA04F0F8BC58F3AB20C77795649F93ED8CD2FC95`). Do not run an invalid app, a former CLI or unrelated regressions.

Fixture `tests/fixtures/varint-read-windows.wang`, SHA-256 `460D8EF56A77E50031DD0BB98F4924A2B73221A280B5FA641734ADE6D5DF7058`. The independent oracle accumulates the seven-bit payload groups into a host arbitrary-width integer, applies signed ZigZag there, and displays the existing unsigned raw bit word as signed only for stdout. Separate fixture assertion observes the full unsigned maximum. Frame reference obtains 130 from the two prefix bytes then slices an independent byte array. Same-physical-backing 1-vs-2 and 9-vs-10 windows, empty and invalid ranges, signs and canonicality, unchanged four inputs, and independently owned split frame are observed with 24 LF / 473 ASCII bytes, SHA-256 `0E889F7D71D892D10A71B1E5707CB18D0DF7756E921778D57D771A235F8CA172`:

```text
u:truncated:0:0
u::2:300
s:truncated:0:0
s::2:-150
u:truncated:0:0
u:non_canonical:0:0
u:truncated:0:0
s:invalid_window:0:0
u:invalid_window:0:0
s:invalid_window:0:0
u:invalid_window:0:0
u:invalid_offset:0:0
u:truncated:0:0
u:truncated:0:0
u::10:-1
s::10:-9223372036854775808
s::10:9223372036854775807
u:truncated:0:0
u:overflow:0:0
bytes:deac02ab028000ee
bytes:7affffffffffffffffff015b
bytes:6bfeffffffffffffffff015c
bytes:a5808080808080808080025a
frame:2:133:130:255:128
```

These are normal result branches on caller-owned inert memory only. This does not change or certify general MemView borrow rules, network, OS file behavior, large-buffer allocation accounting, or other targets.

## W73 integrated verification

One frozen Windows x64 CLI from `73302f07f9cad83373cb2992393fb5e0e5166cae`
ran the source fixture, made a real ABI 2, ran that same no-source
archive and built and ran a real plugin-free Win64 PE. All three
stdout streams are exactly 24 LF lines/473 bytes with independent
SHA-256 `0E889F7D71D892D10A71B1E5707CB18D0DF7756E921778D57D771A235F8CA172`.
The original stock_delta source control still prints its established
two lines/39 bytes. The healthy fixture checks that data beyond the
logical header cannot finish a field, existing terminal-byte errors
are still distinguished, and an independently owned frame survives
reuse of source buffers.

Source/pack initially ran once and passed. The verification stopped
because the ABI 2 oracle omitted Simd from the expected required list.
The exact embedded binary library already defines copy paths with
Simd.Load and Simd.Store; the checker collects capabilities from the
whole checked package rather than only code reached by this fixture.
The original ABI 2 archive SHA-256
`3999DB912F29DA2A46F3EDFA42CA6A104EA14EA9C8434A005E3266C222F9AE76`
has exactly three original modules, three checked package edges,
required `binary, framing, Simd`, and the default empty policy.
Independent byte and edge checks verified that exact archive. The
four previously unstarted verifications then used the same frozen
CLI and unchanged archive, with no re-pack or source rerun; no claim
that the healthy input executed a SIMD copy.

Actual AMD64 PE SHA-256
`99621F65B2D8B1F79C34F0EF1273828D7BB7E3F8161181E4C680083C6532A41A`;
continuation functional receipt
`87CC6B8AFCCF698CF9ED779C69611CC1C0C5D63D7899264E31684FB0953C0954`
and sealed receipt listing
`CF89ACF06843EAF05F646588973B47F78973AD3E066353328D8E079D24079ABE`.
The dedicated strict check passed in that continuation and canonical
stdlib-bytes passed independently on the docs tree.

All underlying jobs reached both EOFs and zero owned processes
naturally. This does not certify external files or networking,
general borrowing, or other platforms.
