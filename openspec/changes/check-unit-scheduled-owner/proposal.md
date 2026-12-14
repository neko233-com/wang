## Why

One direct caller is not sufficient for the scheduled worker. Its second call discards the handle inside an ordinary job, yet that job must still drain its own child. The gate task being observed belongs to the root. Confusing capture with ownership either strands the parent or cancels an unrelated task.

## What Changes

- Extend the bounded selector with a separately checked short-circuit decision, not an arbitrary mask.
- Authenticate two distinct direct start expressions, one callback reference, all ordered captures and the independent gate lifetime.
- Reconstruct the ownership certificate on each checked build. Execution still requires an actual current job and a one-use parent authority.

## Capabilities

### Modified Capabilities

- `async-await`: a scheduled Unit worker can be observed once by its direct caller and subsequently launched by one checked ordinary parent.

## Impact

Private Windows experiment only. No generic callback entry, token propagation change, new launcher, archive layout, default activation or public ABI. The original scheduled control and the direct parity worker remain separate controls.
