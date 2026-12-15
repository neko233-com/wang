## Context

The existing checked-source classifier protects the ordinary native cache and cannot mint runtime permission. This change starts from `2286c3e5b99d23729cef6bbae24350b591fbca24`. The exclusive lifecycle was projected from the measured code at `662a4464a2de06fa0ea385eacdf44022ae6dfafd`, not its test-only object selector, ledger, telemetry or tooling. Those runs did **not** compile the production variant.

## Goals / Non-Goals

- One usable production selector: native `build-bin`, Windows x64 MSVC host, Console server, no plugins. Require the driver-owned `CheckedNativeSource`; no public role- or object-injection API.
- Preserve normal build, loader and scheduling semantics for every unselected image. Do not treat a compatibility cache hit as an owner.
- Not a general user coroutine ABI, default switch, Hosted policy, archive path, test-case owner, detached graph, framework for arbitrary entry errors, timing guarantee or proof of platform readiness.

## Decisions

### Source before any cache

`cmd_build_bin` rejects conflicting choices before opening any incremental store. Immediately after manifest discovery, explicit selection rejects any declared `[build]` `before`, `after`, or `on_fail` hook; the selected branch bypasses lifecycle dispatch entirely. The ordinary branch still dispatches the same hooks. Discovery reads manifest data and does not evaluate hooks. Source loading still uses normal dependency resolution, so this is not a policy against filesystem or dependency-tool activity. The sole selected path uses `build_native_source` then `build_checked_task_root`; there is no native object cache lookup or write, old native retry, or VM bundle fallback. Requesting a nondefault target, module policy, profile, app, custom CC/relocation mode or fast compile is not a compatibility request. Other valid images continue to work when unselected. The changed compiler image can invalidate an existing cache; the ordinary key format and the ordinary execution policy do not change.

`RootPlan::checked` remains the ordinary proof. An explicit candidate rechecks exactly one unannotated ordinary zero-argument void main and one reachable same-module resumable function with a single Task capture. No globals, alternate slots, joins, writebacks, loops or spills. ENTRY_V1 further requires a literal int32 delay (optionally a single immutable int32 binding), an immutable target, a discarded start, and no operation after it except an optional final target Cancel or an explicit final root Panic. For the latter, require direct positive in-range delay, exactly three statements and a nonempty printable ASCII literal of at most 96 bytes. Panic operands bind to the AST and checked call; they do not occupy Cancel fields.

The worker's first binding receives the real captured Join result at PC1. Both arms of the immediately following branch on that same local are checked. Each has exactly one integer-literal Println or bounded literal Panic. With a root Panic both must print; no worker diagnostic is authorized on that graph. Neither readiness nor cancellation follows from the delay. Rejection precedes package use. The emitter rechecks roles and shares the single resume thunk implementation. No user source receives an authority pointer.

### Process ABI and lifetime

Only a separately built `WANG_FS_ROOT_ENTRY_V1=1` translation unit substitutes the kernel for the ordinary scheduler. A read-only 80-byte image (8-byte alignment) holds two ADDR64 relocations at 0/8, site metadata at 16, up to ten u32 IDs after its five-word header, and four trailing zero bytes. The first eight IDs are deadline, delay, launch, FnRef, capture, await, Join, receiver; presence, not ID zero, authorizes the optional Cancel call and receiver. `mainCRTStartup` anchors the image before calling the ordinary main ABI with the existing placeholders; command line recovery still uses GetCommandLineW. Only the designated process thread on the current epoch may issue, revoke and settle its grant.

| Path | Required evidence in this kernel |
|---|---|
| Registration | Distinguish never taken, taken with genuine Failed task and admitted timer/frame. Issuing a handle is not proof of a service thread. |
| Execution | The worker must own its matching grant, frame, physical turn and TLS binding. Receipt of terminal notice does not itself retire the timer (T), waiter (F), physical receiver (R) or notification batch (N). |
| Explicit Cancel | The actual request distinguishes applied from unchanged/late; unknown does not become true. No retry or unrelated cancellation. |
| Root diagnostic | Preserve the first diagnostic and nonzero body return. Revoke the actual prefix only, cancel the owned timer if still pending, and permit the observer to see the terminal result. The waiter is not synthetically failed. |
| Return | For every actually created worker and service, the root requires a successful wait on its own handle outside the graph lock, rechecks identity, and closes that same handle once. FR_SETTLED and FR_ABORT_DRAINED remain distinct. FR_WAIT is not terminal. FR_HOLD is unresolved and does not certify reclamation, even if the process exits. |

No test endpoints, ledger records or extra writes. This is single-owner, process-lifetime code, not a claim that uncertain OS failures can be recovered for another invocation.

### Local pairing and output

See [local pairing and validation protocol](release-inputs.md). The linker authenticates objects, inspects the generated roles and both relocations, and preflights the real GC result on the same immutable bytes. No old task, blocking Join, worker fatal bridge, second startup, or arbitrary runtime import can supply an edge. A source marker is identity, not a root grant. Only final kept entries matching the verified provider set are accepted. The compiler stages the object and executable under the chosen destination and renames each only after link success. This is **not** an atomic directory transaction: a failed publish can leave prior files. Consume a fresh output directory only after a successful CLI status and matching `wang.pack.json`.

`retention.checked_task_root` carries `abi=win64-fs-entry-v1`, `incremental=false` and a framed SHA-256 of source/roles, checked inputs and freshly generated code. It is neither an executable stamp nor a process outcome. Only the two reachable user functions are mapped to the checked body and PC1 in the detailed report.

## Risks / Trade-offs

- A root error can allow diagnostic-independent observer output that ordinary fatal exit did not wait for. This is why selection is explicit. Failure and early cancellation race with normal completion. No event is inferred from elapsed time.
- Support code is intentionally narrow and MSVC-layout sensitive. An unexpected live contribution blocks the link until investigated. The two validators and MSVC toolchain must be evaluated together.
- This change provides a source contract for a local opt-in, not an approved object set or a distribution channel. Without a locally reviewed pair, the explicit request fails and ordinary commands retain their existing behavior. Historical private validation and instrumented kernel counters do not authorize this tree's CLI or its deployment.

## Migration Plan

Keep the ordinary release checkout unprovisioned. Use a separate local checkout for independently reviewed pairing, ready and root-error validation, and do not distribute the resulting objects, receipt or compiler. Omit the local selector to request ordinary behavior; a failed selected request is never retried as ordinary. A future portable package, default switch or capability outside this graph requires separate review.
