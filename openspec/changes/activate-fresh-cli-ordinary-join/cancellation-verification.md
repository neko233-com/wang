## Pending scoped Windows fresh-main cancellation proof

The existing outcome being checked is explicit cooperative cancellation of the
already linked ordinary Join observer, not cancellation of the target or root
shutdown. The checked fixture has one peer and one observer. The production
fresh-main entry must arm without an admission override. Existing test-only
ledger observation and the task cancellation probe are used only to synchronize
the check. A waiter count on the actual target slot, not a pre-link ledger mark
or elapsed time, authorizes the controller to call the same Task.Cancel path.

The observer must reach exactly one Cancelled terminal state without a ready
delivery, suffix turn, or channel message. The application observes that the
peer is still pending before release and that the observer was already done.
The peer must then complete normally and acknowledge that it received the
release. The ledger must record one body and final retirement per task in order
and return to no live or reserved work, with no waiter left on the peer. The
fixture releases the peer before checked assertions, and both the peer fallback
and controller use independent finite limits; no spare-worker or sleep race
counts as evidence.

Proposed gate: one exact Windows x64 MSVC wang-core library test,
interp::root_cli_bridge::tests::fresh_main_cancel_linked_join_observer_retires_without_touching_peer.
This is a production-admission in-process VM check, not a separate shipping CLI,
ABI2, native, old-worker replay, Windows pool saturation, or global worker-join
claim. No production API or cancellation semantics are changed.
