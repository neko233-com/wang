## Scoped Windows fresh-main cancellation proof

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
root uses the ordinary Join call, then releases the peer before any checked
assertion. The peer alone has a bounded worker-side poll: if the cancellation
never happens, its natural fallback completes it and lets Join return without
a valid pending-peer observation or an acknowledgement. The separate controller
also has its own deadline. No spare-worker or sleep race counts as evidence.

Proposed gate: one exact Windows x64 MSVC wang-core library test,
interp::root_cli_bridge::tests::fresh_main_cancel_linked_join_observer_retires_without_touching_peer.
This is a production-admission in-process VM check, not a separate shipping CLI,
ABI2, native, old-worker replay, Windows pool saturation, or global worker-join
claim. No production API or cancellation semantics are changed.

## Measured on Windows x64

The proposed exact selector passed once on the original `75de9cdbd2023f6eb4105e5015014c82afeb3268` Core test artifact. PID 15896 was enrolled before execution, exited 0 with both streams closed, and drained naturally to zero live Job members without forced cleanup. The test checked an already linked observer's once-only cancellation/retirement, no cancelled observer delivery or suffix, and the separately released peer's normal completion. Job SHA-256 `3A22427D953A70CBB8749FE1D5970FE04E16DDAC8FD6E17BADEB65F5C5DEAE32`; stdout SHA-256 `D4E3A341C6F58C9F3292625335122E506BDF1B146B8CDB73DC29869BDA68331C`. The compiler Job is separate; the later signed64 repair did not replay this test. No new CLI, ABI2, native, pool saturation, or blanket task lifecycle result is asserted. See the [W81 verification](../../../docs/windows-w81-validation.md#scoped-join-and-aot-checks).
