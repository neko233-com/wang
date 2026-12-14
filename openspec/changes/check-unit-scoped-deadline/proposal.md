## Why

The direct deadline owner has a post-Join receipt. A scoped owner must instead publish a live child handle before the child completes. Its own cancellation must reach the child-local timer, not an independent timer created by main with the same delay.

## What Changes

- Authorize one checked callback entry, one bound child start and one ordered, private observer handoff.
- Reuse the typed local producer and terminal Unit plan. Require the retained payload and effect queue in the declared order and permit a signal only on Ready.
- Identify the independent main timer separately from the worker's producer and all scoped permission sites.
- Keep the original worker control and prove the new source is its exact typed projection.

## Capabilities

### Modified Capabilities

- `async-await`: one scoped local timer owner and a distinct main timer.

## Impact

An isolated typed experiment only. No general callback or channel behavior, new launcher, default switch, wire format, external timer ownership or production rollout.
