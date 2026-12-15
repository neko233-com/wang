## Context

The resumable task owns its logical frame, state and continuation delivery; an accepted Windows worker owns a physical lease for its own stage. Existing Join, cancellation and child drain still decide the task outcome. A worker that publishes a terminal result or leaves the frame parked can still owe a physical return. The same frame may be reclaimed by another generation without erasing that debt.

## Decisions

- A successful worker start is charged exactly once. The graph/heap lock protects lease identity, frame handoff, tail-queue membership and debt. Match the original handle, nonzero generation and thread ID; never reacquire authority by opening a numeric thread ID. A declined or failed start that did not create a worker does not create a lease.
- Release frame ownership before publishing the retiring tail. Publish under the graph lock, then do not touch the former frame or the published lease from the production worker. Logical completion and repark are not retirement.
- Claim one exact tail under the graph lock. Drop the lock before verifying the handle's thread ID, waiting, and closing. Dispatch polls within a bounded budget; a worker does not block on itself. A timeout rotates the original tail without closing or discharging it.
- The wait must prove that the original thread signaled; close must succeed; and reacquiring the graph lock must confirm the same claim/generation/handle/thread ID. Only then unload one unit of debt and free the lease. On unproved identity, wait, close, or handoff, retain debt and refuse a clean drain instead of repeating a close or pretending success.
- Root drain checks logical pending work and physical debts independently, including resumable tails after repark. It retains the existing ordinary and deadline worker checks; a final stalled or ambiguous resumable tail is an integrity failure, not a successful drain.

## Scope and Evidence

The stock Windows boundary is the exact bounded fixture with stock no-plugin self-link, followed by the standalone default-Win64 PE in an independent empty working directory. It covers the two successive continuations, cancellation while the next dependency is pending, and owned-value cleanup; the pending dependency is not cancelled by the observer. That evidence does not distinguish real thread signal from logical completion. The separate private native PE fixture observed original-handle cardinality, same-frame repark debt, and hold/release with the physical tail still live. This does not establish Windows failure-path behavior. No full regression or cross-platform sign-off is implied.

Historical stock evidence (W99): the standalone default-Win64 PE produced the expected exact 41-byte stdout with empty stderr. Its import inspection counted 27 kernel32 imports, including the four relevant thread-handle APIs. PE SHA-256 `3416267C33DFF85C44DA653BB5216D063D7175738D3F5720922846F80FB520C3`; evidence index SHA-256 `D2A2CBF680C34BA930C45A00C41044D5FE6C5BF0882633AFDD6214A5F3E59517`.

Private native proof receipt SHA-256: link F41FED1CFDCB8DB435B0123479F1C9F00316662372D69AD629A91FACCD905131, standalone run 01A8A97CB4071A2C105169254C77E241E04E22998D2A6BF3EAAD6D9087F0EDC1.
