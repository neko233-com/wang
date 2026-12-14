## Checked input and ownership

The only direct input is an int32 literal 0 through 60000. The checker refuses direct async expressions and global initializers. Existing closed-call analysis also rejects any creation in the transitive reachable graph of a checked fallible or resumable worker. An ordinary function can launch a deadline and capture its existing authenticated Task handle for a resumable worker; there is no raw callable, alternate PC, new frame slot or arbitrary asynchronous translation.

Each timer is a no-body scoped Task with one pending node/ticket and eventual ordinary terminal publication. At most 256 active deadlines are admitted; the next Task is immediately failed without acquiring a node in the queue or executing Wang. The service is lazy, singular and joined at idle/drain. Delay zero enters the same monotonic queue with stable equal-time registration order; terminal visibility on immediate IsDone is unspecified. The timer's Join success/failure/cancellation and ancestor behavior use existing Task contracts.

Cancellation and due delivery take one node under the queue gate. An ancestor’s flag can be published before a new child is linked, after the previous wake was consumed. Registration therefore wakes when the new ticket is already cancelled, even when it is behind an unchanged head. The reactor must not wait until that unrelated head before cancelling the child. Timer nodes are never user handlers.

## Supported targets

VM gate: Windows x64 MSVC, normal execution. Native gate: in-tree Windows x64 MSVC executable linker with --no-plugins; explicit hosted WANG_AOT_CC, cross/other targets and plugins are rejected. Wasm and hot/watch are rejected before emission or state change. Usual Time.SleepMs, non-timer Task APIs and ordinary async remain unchanged.
