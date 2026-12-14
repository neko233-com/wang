## Ownership and scope

The reference is local B1 `f8b10b0cfc3c850dd236b488bb3bb1a69142e357`. The checker owns caller provenance and the graph; VM and Win64 own delivery and cleanup; the archive path must re-run source checks. Neither spelling a helper `drive` nor finding a continuation alone is a license to call it.

The existing plain main owns all queued work. A direct start there keeps its existing binding/discard rule. A private synchronous free function in the entry module may contain exactly **one** such start, as a root immutable inferred let of a three-site captured Unit worker. This driver has one int parameter, void result and no annotation, generics, take or var parameter. It creates no separate scope or implicit blocking wait. Dropping its observer at return cannot detach the queued work.

During lexical checking keep direct, unshadowed synchronous call **expression** IDs from main's statements (including its for-loop body) separately from worker starts. After proving every worker, establish driver ownership from the original binding. Reject a missing call, second or nested start, driver alias, spawn, task callback, indirect call, recursive or deeper caller, including unreachable references. Reject any source call or reference to main when a driver is present. The VM must reject host-by-name driver calls. Native lowering must not turn the private driver into an exported or callable task entry. Keep `is_async_driver(key)` separate from `is_async_driver_call(id,module,name)` and `async_start(id)`.

## Ordered routes, not handle identities

Re-use the same capture-to-PC certificate for plan construction and first-site whole-graph verification. Use `unit_site(pc)` on each delivery. Every site has four independent expression identities: await, operand, nominal match and subject. A Task **value** may occupy multiple slots. Re-observing slot 0 at PC3 requires a fresh registration and different IDs, not a replay of PC1. Rejected state never falls back to synchronous Join.

Both routes are ROOT PC1 → PC2 → PC3 → Stop, edges `0x402`, no loop, alternate, writeback, deadline or child start. The last site imports but adds no mask; all initialized captures and spills remain owned until cleanup. The mask triples below are incoming / new / outgoing, decimal.

| Worker | Four captures in order | Slots; targets | Saved locals in order | PC1, PC2, PC3 |
|---|---|---|---|---|
| chain | Task, Task, Task, Channel<int> | 0→1→2; `0x70024` | a, x, b, y | 0/3/3, 3/12/15, 15/0/15 |
| parked | Task, Task, Task, Channel<int> | 0→1→2; `0x70024` | a, b | 0/1/1, 1/2/3, 3/0/3 |
| spill_failure | Task, Task, Arc<int>, bool | 0→1→0; `0x30004` | a, held1, b, held2, saved | 0/3/3, 3/28/31, 31/0/31 |

Never infer the route from `0x30004` alone: B1 has the same selectors but edges 2 and different PC/argument contracts. In the private Win64 registration require all task handles registered, the channel or Arc non-null, the bool exactly 0/1, and matching width and slot-2 owner evidence. Retain the verified selectors and Unit bit through re-parking. Keep controls 3/4/5 separate from Join 0/1, produced int32 0 and release-only 2. Reserve no spill for an outcome.

## Failure and rollback

A successful transfer publishes the next site's complete prefix and registers its dependency once. On PC2 failure, release the locally cloned held2, previously committed held1 and captured Arc once, without committing a partial prefix or registering PC3. On PC3 failure release both committed clones and the capture. Skip the unevaluated argument and consumer. A stale or duplicate ticket cannot execute a body. A cancelled waiter removes the current edge; cancellation of a target remains an observable terminal. Drain scope and release owned state before publishing completion.

Never transplant a live frame or reinterpret the archive. Stop new launches, drain and restore source, prior compiler, runtime and compatible package together. B3's eight-site source is not admitted here.
