## Shared input and outcome

The source form is Channel.Select([left, right]). The checker independently resolves the two element operands and requires equal concrete signed or unsigned integer Channel payloads, avoiding aggregate type coercion. VM and AOT consume the same checked operand pair, left-to-right exactly once without creating an array. A consistent snapshot locks both Channel states in stable identity order, only once for an alias. It returns the first source index when a channel has a queued value or is closed, and removes nothing from either queue. Close readiness does not promise a value.

A live checked fallible Task and the root thread may wait. Other running workers return explicit -1 without entering the wait, because their callers have no verified cooperative cleanup path. Accepted cancellation of a waiting checked task is not -1 or a ready index: the VM unwinds cooperatively and the PE takes its existing generated exit before assignment, later argument evaluation, or ready effects. Existing detached/resumable and async I/O contracts are not expanded.

## No lost wake or additional worker

One runtime-wide condition generation is sampled, then both channels are observed without holding the generation gate. Send, Close and accepted task/token cancellation publish their state first and advance the generation under the wait gate. If the stamp differs before sleep, rescan; otherwise the condition atomically releases its lock during waiting. There is no channel/heap lock held when sleeping or reacquired under the generation gate during a snapshot. The selector occupies its existing calling thread but starts no additional thread, allocates no waiter array, and does not busy-poll.

Windows VM and self-linked Windows x64 --no-plugins only. The reference selfhost backend is not widened. No work-stealing or producer admission changes are implied; an ordinary synchronous blocking call is not proof of generalized resumable waits.
