## Exact boundary

Native route candidate: integrated source `3923022732a9568c1d463f03ed3bebcd97727fa8`, which includes the dedicated C startup from `bc854b5cd16d5d2f1b77aa799d233508ddcf4a5c`. This pins the design review, not runnable native evidence; its native driver readiness is still false. W103's verified VM source route is separate.

Only an actual filesystem check can produce the native typed source packet. Only the uncached executable Win64 x64 MSVC freestanding self-link path with implicit host target, console/server mode and plugins off may consume it. The packet is not produced from an archive, a reusable Build/Arc, cache, or source VM grant. Hosted linker override, plugins, target override, GUI, fast/pruned and incremental routes do not qualify. The native entry rebinds the exact root and both sites before emission. It rejects unreachable or invalid owner/site pairs rather than routing them through ordinary production.

The known source subset is one global-free direct main, one immutable explicitly annotated `Task<int32>` launch, one int32 capture, and one later immutable await binding. The sole checked named async worker returns its int32 parameter, optionally after exact checked `Assert(false)`. No ordinary task producer is mixed in. This is not arbitrary typed `Task<T>`, worker-side typed waits, hosted native, a stable plugin/FFI layout, or any new source spelling.

## Dedicated startup and transfer

The self-linker selects `wang_typed_mainCRTStartup` for the qualified typed root only. Ordinary images still select the normal `mainCRTStartup`. The dedicated startup installs its one-shot root owner and requires a retired lease at normal program return. Existing ordinary handles and Boolean Join remain distinct.

The private transfer carries status in the upper 32 bits; the lower 32 bits carry signed int32 bits only for Completed. These compiler-private symbols and tags are not a language, archive, FFI or plugin ABI. Runtime submission creates one worker and retains its original returned OS handle. The owner validates the same lease and terminal, waits for signal on that handle, and closes it successfully before returning a packet to lowering. A terminal flag or a thread ID alone is insufficient. Failure, cancelled, timeout, invalid-owner, admission or state outcomes do not yield payload bits to a Wang result. The two-second observation budget is separate from the two-second bounded drain grace. A committed terminal wins over a later deadline check; an exhausted drain fails without inventing a successful close or value.
