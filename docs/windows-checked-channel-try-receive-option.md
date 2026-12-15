# Checked nonblocking Channel receive

`Channel<int64>.TryReceiveOption()` takes no arguments. It returns
`Option.Some(value)` when it removes a queued element, including zero
or either limit of `int64`, and `Option.None()` when no element is
available. Closing a queue does not discard its buffered elements; after
draining, the same operation returns `None`. This is a nonblocking receive,
not a separate query followed by a pop. It does not distinguish open-empty
from closed-empty, change existing task delivery rules, or change what
`TryReceive()`, `TryRecv()` and blocking receive already do.

The checked receiver is evaluated once. The VM uses its existing
queue-and-delivery guard. Default self-linked Windows x64 MSVC native builds
without plugins use one private runtime call: the same queue's existing lock
protects both the presence decision and the dequeue, and the caller reads its
own aligned payload slot only on presence. Cranelift constructs the existing
inline `Option<int64>` carrier with independent tag and payload, so no
signed value is reserved as a sentinel. No public C or package ABI changes.
Other native backends and plugin/hot native execution do not implement the new
method; they must reject it, not route through untagged `TryReceive()`.

## Validation boundary

The ordinary `checked-channel-option-drain.wang` fixture checks open-empty,
one receiver trace, `Some(0)`, `Some(i64::MIN)`, `Some(i64::MAX)`
and closed-empty, with every post-close dequeue before `Join`. The ordered
payloads are produced by a real worker and the consumer observes actual close;
bounded polling is a test safeguard, not a timing or wakeup guarantee.
The object-level test verifies references exclusively to the new private
bridge, and the selected Windows FS asset guard rejects a stale asset.

Run this one fixture on the source VM, a fresh standalone ABI 2 archive from
a source-and-manifest-free directory, and the actual default no-plugin Win64
PE. No claims about lock freedom, cancellation races, advanced root authority,
other payloads, legacy untagged behavior, or blocking receive are made by this
gate.
