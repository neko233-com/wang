# Full-width unsigned buffered Channel transfer

The checked buffered transfer plan admits the existing `TrySend`,
`TryReceiveOption`, and `ReceiveOr` methods on exact `Channel<uint64>`
receivers with their exact checked result and operand types. The descriptor
keeps this separate from signed `int64`. No value is reserved: `Some(0)`
is not empty, and `18446744073709551615` keeps all 64 payload bits.
Reaching the capacity returns false from `TrySend`; it does not replace the
queued value. A dequeue frees actual capacity. `ReceiveOr` evaluates the
receiver then the fallback exactly once, even when a queued value wins.

The VM still uses the existing queue and delivery guard. Default self-linked
Windows x64 MSVC without plugins uses the same private runtime bridges and
same 64-bit queue storage as signed transport. Only the checked Rust/Cranelift
projection interprets the payload as unsigned: the C bridge does no arithmetic
on the word, and its separate status is unchanged. The current tagged receive
native backend restriction, existing untagged methods, and all package and
runtime ABIs remain unchanged.

The narrow ordinary fixture `checked-unsigned-channel-backpressure.wang`
uses a capacity-one mailbox with two aliases. It distinguishes absence from
zero, verifies that a full send does not replace the queued item, observes
capacity return on dequeue, checks the high bit on a ready receive and
`uint64` max while draining a closed queue, and checks the eager fallback
trace. This is a nonblocking transfer and backpressure contract, not a
scheduler, cancellation, Close-authority, lock-free or blocking wait proof.

Required evidence is that fixture as checked source, in a source-and-manifest
free ABI 2 cold archive, and as a real default no-plugin Win64 PE. The targeted
object test verifies the old private word bridges are reused, with no untagged
receive fallback. No C asset refresh is part of this slice.
