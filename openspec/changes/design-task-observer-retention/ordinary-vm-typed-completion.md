# Ordinary checked Int32 task completion handoff

The existing global-free fresh-source Win64 typed leaf now has one owned
subscription to its final Int32 result or preserved failure/cancellation.
Its checked root has to match the original project and launch/await expression
records, the actual physical root, open scope, and scheduler. It consumes that
precise observer before subscribing; numeric task observers cannot fetch it.
A refused queue never returns the subscription.

The producer uses the original slot, not a second lookup of its private index.
It reads the committed terminal only after the leaf VM, staged arguments, active
flag and scheduler/body receipts retire. The checked leaf cannot spawn children.
Registration and completion use one gate: either the owned subscriber takes the
packet once, or it registers one wake target and the producer wakes it outside
the gate. Superseded wakes leave the gate before drop. A future parked consumer
must schedule owned continuation work, not call Wang reentrantly on the producer,
and should refer weakly to the frame owner from its wake target to avoid cycles.
Dropping the subscription detaches its wake without changing the producer.
The existing finite root observation requests cancellation on timeout only
while the original slot still owns its active flag.

This is not generic suspension, checked non-adjacent typed frame/PC validation,
a public task carrier, or a cross-target ABI. The existing root still
synchronously awaits a non-worker result. The checked deadline retire/close
protocol, ordinary Bool joins and native execution are unchanged. No runtime
or build sign-off is claimed by this source change.
