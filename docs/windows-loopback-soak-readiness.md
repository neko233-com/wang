# Windows loopback soak preparation

This is a proposed single-process workload for the service-soak row in [PLAN.md](../PLAN.md), not a driver or a 72-hour result. No retained report or executable is included. Start no service from the offline oracle.

## Protocol

The service [fixture](../tests/fixtures/soak-loopback-service.wang) binds only `127.0.0.1:0`, then prints `READY 127.0.0.1:<assigned-port>`. It accepts serial loopback connections. Each is used for exactly one request frame of eight bytes and at most one eight-byte response, then closed. Extra pipelined bytes are not consumed as another frame. Clients must not use pipelining. A short EOF, wrong marker, unknown opcode, wrong sequence or nonzero STOP payload closes that connection without response or state advancement.

Byte offsets are zero-based. All fields are binary, not text:

| Offsets | Request | Response |
| --- | --- | --- |
| 0 | `01` STEP, `02` STOP | `81` STEP, `82` STOP |
| 1–4 | Unsigned little-endian sequence | Same sequence |
| 5 | STEP payload 0–255; STOP must be zero | Digest low byte |
| 6 | `57` | Digest high byte |
| 7 | `31` | `31` |

The next sequence begins at 0 and the digest begins at 1. On each STEP, update `(digest * 257 + sequence % 65521 + payload) % 65521`; reply with that digest, then advance the sequence. This is an arithmetic check value, not authentication. A correctly sequenced STOP returns the unchanged digest, closes the connection and listener, writes `STOP <steps> <digest>`, and exits 0. On a nonthrowing incomplete send it closes both and exits 2. The finite backstop of 1,000,000,000 accepted connections closes the listener and exits 3.

Each receive requests only the remaining bytes, guarantees progress or stops, and cannot successfully read more than eight times. The TCP helper sends at most eight bytes via the existing checked byte window. The stream has a 1,000 ms **receive** timeout, not an accept/write deadline or an overall connection deadline. A socket operation may fail the process instead of reaching the normal explicit-close path. There is no program timeout on idle accept; the independent process owner must enforce wall-clock deadlines and account for teardown on abnormal exit. One direct integer Arena frame is opened, used, and ended per STEP. The fixture does not assert zero allocations, steady RSS, or retained handle counts.

Example offline transcript (hex, excluding TCP framing):

| Request | Response |
| --- | --- |
| `0100000000ff5731` | `8100000000000231` |
| `0101000000805731` | `81010000009f0231` |
| `0202000000005731` | `82020000009f0231` |

After those STEP/STOP frames, the expected last line is `STOP 2 671`. [The offline Wang test](../tests/soak-loopback-protocol.test.wang) exercises helper functions, exact wire goldens, and malformed input without opening a socket. Prior production evidence covers the [checked TCP send window](../openspec/changes/send-checked-tcp-windows/validation.md) and [direct local Arena frame](../openspec/changes/check-ended-direct-arena-frames/verification.md), not their combination in this fixture.

## Planned proof, not performed

Use the same checked source for the Windows source VM and the native lane. For a future native build only, set `WANG_RETENTION_DETAILS=1` only for that build and restore it afterwards. Build explicitly as native with plugins off to a clean scratch directory. Inspect the actual AMD64 PE32+ header, imports and output bytes independently, and bind the executable and the matching fresh `wang.pack.json` to the measured source. The pack must identify `wang-pack/1`, `bin-aot`, native x64 Windows target, plugin support off and no appended bytes. The retention report can show the net runtime and rooted function decisions, but by itself cannot establish that the inspected PE is the measured executable or substitute for running it. A future independent no-source/no-archive PE run is different from a VM result or a hosted executable.

Do not treat offline vectors, build/retention inspection, or a short loopback smoke as the required service soak. Formal evidence still requires bounded process ownership and deadlines, separate actual source VM and independent native runs, line/exit and protocol checks, one-hour warm-up, minute RSS samples, and settled thread/handle checks at shutdown. No non-loopback target, client discovery, user input, or autonomous launcher is part of this fixture.
