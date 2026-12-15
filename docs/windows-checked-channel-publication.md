# Checked buffered Channel publication and drain

The checker, VM, and default Win64 codegen share the resolved call plan for
TrySend, ReceiveOr, Close, the three closed queries, and Len/Size. Existing
methods take the receiver first, then evaluate the existing arguments once
in source order. ReceiveOr remains eager: the fallback runs even when the
queue contains an element. A successful send of zero is still an element,
not absence. The closed queries use one runtime operand (the receiver), not
a receiver plus an invented zero argument.

The existing queue lock remains the publication boundary. The producer
enqueues 0 and 37 in a two-slot int64 channel and closes it. Before Join, the
root observes closure through an alias, checks that a separate channel remains
open, sees both slots, and drains 0 then 37 before getting -7 as the empty
fallback. The observation does not itself consume an element. The fixture
uses a named worker and two fresh channels, a finite poll, and visible
receiver/fallback effects. The same queue identity and lock establish the
handoff; timing, wake notifications, or Join are not its proof.

Validation pending: one narrow Rust layout check, one default x64 COFF
ordered-call check, and the single ordinary fixture through source VM,
source-free ABI2, and the actual no-plugin AMD64 PE. Other payload carriers
keep their previous path. No new handle tenure, borrow authority, scheduler,
lock/ABI, blocking receive, untagged try-receive, close/cancel race, or
cross-platform claim.
