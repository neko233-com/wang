# W86 Windows x64 local verification

Frozen candidate: `f84cde01e29ca29ec99fda3df9f2ccf3a7d1e749` (tree `7365e1f605b453f9e83eb86cc1646cbdefc0c734`) on Foshan. Six parallel changes share the same Windows product build. These targeted checks do not certify Windows production readiness, a real installer, other platforms, or a full regression. No GitHub Actions were used.

## Frozen Windows stock

One locked, offline CLI/Host/Embed build used two Cargo jobs. Cargo returned 0 and both raw streams closed. The single positively identified auxiliary inside its Job was reaped separately, so that first job is not labeled natural. The independent cache confirmation exited naturally, recorded five genuine fresh artifacts, and matched the frozen artifact bytes. Original SHA-256 `C85CCCF8304038E9E8F3327E6986142B73A6F6599203D40C947877ACF64D8F11`; confirmation receipt `1545723EB621E3B9892956BCD0576CCFF2A2CFD7F4D3752346CFA0387B2F07A5`.

## Selected scoped Rust and installed archive verification

One locked, offline Cargo no-run built the five named test harnesses and the genuine plain CLI support binary. Its actual process PID 84028 returned 0 with both streams closed. The single known owned auxiliary tail was reaped separately and the Job reached Active0. The plain support binary used by the CLI integration test matched the verified stock bytes and its compile-time input was checked. Exactly 10 new tests passed across Core 2, AOT 4, host 1, the dedicated constructor integration 2, and the dedicated installed-lock CLI integration 1. Every selected test process exited 0 naturally with both raw streams closed and no final Job members. Scoped receipt SHA-256 `D721776E04F8BC3041768E00F38078733CFD2D20328D9D007D1611E42A2E2F69`.

The host test watched its own two ordinary ABI 2 archives through the real owning Rust path. The exact initial checked graph was still owned when v2 had entered and v1's admitted worker remained parked. After that worker returned, the initial graph's weak reference reached zero strong owners before the still-running v2 was allowed to exit. The watcher and workers then completed normally. This observes actual graph retirement separately from the public W85 worker joins.

The installed-lock test used only a private, ordinary local Git fixture and actual matching CLI/Git processes. It verified the installed transitive graph, distinguished an ordinary alternate source difference from unavailable verification, preserved the old default refusal and confirmed its private source/cache/archive paths did not change. Neither candidate archive was executed by verification.

## Ordinary applications

The Channel, explicit-constructor and Result programs matched the same independent raw stdout in source VM, a physically isolated ABI 2 archive with no loose source, and a new default Win64 PE. Their archive build and native link were measured separately. The Paired Arc program is deliberately VM-only, so it ran from source and isolated ABI 2, without a native image. Every actual application process exited 0 naturally with both raw streams closed and zero final Job members.

| Program | Exact stdout bytes per tested route | Receipt SHA-256 |
|---|---:|---|
| Buffered Channel: same-queue closure, FIFO values 0 and 37, then eager fallback before Join | 45 | `B00284E16EC651E43802FFB547FF3E27B0AF8B8AEFD35F34A4ACE33A9E67309C` |
| Explicit scalar constructor assertion and shared inferred nominal instance | 31 | `F7A77DB51888E638BA370F272546C1D4121A2A9D74BC5D2F0255364EEB385E03` |
| Two checked Result stages and their precise owner cleanup on both error exits and success | 20 | `E4DB0E672F0AA27798AADB86F5F50726C4C87992038DAF96861E1B9B803343AE` |
| Paired owned Arc arguments, both caller owners still usable after Join (VM and isolated ABI 2 only) | 30 | `3DAE1F345B4217184793C19A8DD7A034DAF6EC85A1CCC6FEE28C539BB42C5A6A` |

The generic executable's real AMD64 COFF contained exactly six measured private getter definitions; explicit and inferred calls reused the same instance without collapsing the reversed argument tuple or another module's same-short-name type. Result cleanup was separately checked in real CLIF on the exact typed paths. Arc application output is not a reference count: the selected Core test measured one caller and one offered owner for each distinct allocation immediately before enqueue, and zero strong owners after both legitimate continuations finished. The same test separately verified that valid same-allocation aliases still use the existing transport.

## OpenSpec and limits

Only the new explicit typed constructor arguments, two local Result cleanup stages, and installed-lock archive verification changes passed targeted local strict validation. The canonical ownership-memory file was pinned as an exact same-scope project input, not run through canonical or whole-repository validation. The three actual changes passed with actual rc0, dual EOF and natural final Active0. Result SHA-256 `D3620D9B55ED835F9E26AC02082EDE083EA74423181F5015F138C0D16A5CC0FF`.

The Channel proof is only for the checked ordinary bounded transfer, selected close queries and FIFO drain; it is not a tagged TryReceive, blocking close, arbitrary carrier, or lock-free readiness claim. The paired Arc path does not reclaim exposed Task records or extend a native ABI. The explicit constructor assertion does not open generic class annotations or contextual literal conversion. Result cleanup covers the two checked straight-line sites, not general branches/loops/cancellation. The watched old graph observation is not native DLL or foreign TLS unload. Installed-lock verifies an already materialized trusted local fixture with no mutation or network; it does not fetch, authenticate a third-party cache or change the default verifier.
