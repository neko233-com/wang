# Checked task root: provisioned local Windows validation

The measured product source was
`1beb9c0d9501c2aed0822c4d50599b74294e3cd7`, tree
`d4669acd0f4debc6bddd70667b5923bea10a09ba`. This complements the
[unprovisioned run](phase-a-verification.md). Only a separate Windows x64
MSVC development checkout held the reviewed pair and ordinary companions.
The stock source and ordinary build remained unprovisioned. This evidence
does not authorize publication of the assets, approval file, or any binary
that embeds them.

The checked ENTRY and separate assembler stack, plus Types, Sync and Log,
matched the exact independently reviewed original objects. The raw checkout
identity, including 18 ENTRY inputs, six Types inputs and the assembler
source, was rechecked against the earlier recipe. The ordinary asset inventory
still contained only its four existing runtime objects. The active compiler
contained the five explicit-pair byte slices separately; it did not fall
back to ordinary FS for either sample. No artifacts were normalized or
regenerated for this pairing.

One offline locked Cargo build supplied the actual tested CLI. Its
compiler-artifact record and dep-info identified the same pinned sources;
the ordinary Cargo hardlink stayed within that build, and the tests used a
new single-link frozen copy with identical bytes. No compiler was rebuilt
between the two checked fixture links, and no earlier executable was used.

| Artifact | SHA-256 |
|---|---|
| Local paired CLI (36,660,736 bytes) | `8DE9C22F886C677351BADBEF93D7BDAE7CB740458B1DFC952E09F30F53E4102C` |
| CLI dep-info | `3028A958FD1704702D2095E0F500E3F34D2C69816668C37EB77C9667D5BAD3D6` |
| AOT dep-info | `400F36DF22ABC90F27CAF0E919A4FB8D4DF48A74993279283794B2BE3BC3F77C` |
| Compiler evidence | `EBAF97832CB88B3926C99763CE7B10180358C498A1564488985918A7217C7C28` |
| Final scoped receipt | `EDB23D2A2223EB6E59126A2587158FA02BA8EF82F181AA979F59BCC6FD90514C` |

Each source project was a two-file, dependency-free, hook-free fixture.
The invocation was
`wang build-bin <source-project> --no-plugins --checked-task-root -o <fresh-output>`.
The generated code for each linked AMD64 Console PE had the 80-byte read-only
role image and the expected two pointer relocations. Both images had seven
sections and 23 imports. The root diagnostic had its own checked hook in
the abort image; no ordinary scheduling, unexpected worker diagnostic or
instrumentation entry supplied that route.

| Actual Job | Initial PID | Exit | Root time | Observed result |
|---|---:|---:|---:|---|
| Cargo CLI build | 65460 | 0 | 106,025 ms | Fresh bound CLI |
| Ready link | 89288 | 0 | 1,124 ms | Fresh checked Ready PE |
| Ready PE | 121956 | 0 | 1,575 ms | Exactly `42` + LF, empty stderr |
| Abort link | 1588 | 0 | 205 ms | Fresh checked Abort PE |
| Abort PE | 22596 | 1 | 103 ms | Exactly `43` + LF and original `wang: root interrupted` + LF |

All five Jobs had their single initial process enrolled before execution,
reached both stream EOFs and naturally reached zero active processes.
None was forcibly cleared, and all five original PIDs were absent on
recheck. Both PEs ran only once, with no arguments, in empty private working
directories beneath independent 15-second bounds. The sole abort diagnostic
was 23 bytes with SHA-256
`1905BADE9876BF50B635B68026104D8E8F5DB1541B5DF2C0252B62B936173810`.

| Case | Fresh PE SHA-256 | Generated COFF SHA-256 | Pack SHA-256 |
|---|---|---|---|
| Ready | `958075C309F4382AD2A41B45395EE2E43E7C7D449278A54D563B8F3FA1A627C1` | `E746F52C8EB974E3F8AC6C5B46B41C530641154C14AED9D71D031D147115EFEA` | `60BA858EB9D4833B3F14BBD20FC0E6709A06D75EE3F723A6DF1A71D9E20FF385` |
| Abort | `8ADEDED5A03410BA1969E2A14338016DA717963A075C5D928E6C53A1553862E4` | `0C9F3931A3BD57986BFFE99A4645F786626786CF114A3E814F35248E7CA9BE45` | `AA154E8C21FA7F00777B8DC911E40DF6DA49BE052501E45A25346A126778F5CA` |

The two generated COFF and PE byte identities agree with the earlier
source donor's local measurements; their new pack identities do not. A
pack's input identity is not a runtime result. No optional pack or checkout
path is included here.

This measured the opt-in's visible behavior for the exact Ready and Abort
graphs. The abort observer returned false; neither this alone nor process
exit proves a parked frame, applied cancellation, terminal kind, worker or
service Wait/Close, or internal owner balance. No default mode, Hosted,
other graphs or portable distribution was validated.
