# Checked ordinary Join Bool carry: one concrete suspension frame

Stock fresh-main Windows VM may now park the original ordinary worker for
a second exact shape, without a native or Rust VM stack bound to that wait.
It accepts a direct known worker with an ordinary Task, Channel<bool> and
one evaluated Bool capture. Its checked structure is one immutable copy
from that capture, ordinary Join, one Bool equality of the saved bit and
Join result, and blocking Send of that comparison. The original direct
Join/send pair is unchanged. This is not an arbitrary body interpreter:
mutable bindings, non-Bool or erased values, user calls and unsupported
control flow do not select the optimized shape.

Before parking, the existing owner validates the exact live observed
target and copies one actual Bool into the one-shot frame alongside its
original program/producer/worker receipts. The checked plan carries wait
and resume PCs, distinct lexical bindings and checked instruction identities.
After delivery it rebinds to the original checked program, injects only
the saved Bool and actual Join result, then executes the two checked
suffix instructions once. No whole VM, unproved value, unchecked source
expression or ordinary blocking fallback runs after a parked frame exists.
Cancellation is checked before resumed delivery; refusal and diagnostics
still use the original producer and retire the original pending/body
and observer links. Unsupported shapes choose their existing ordinary
path before any split authority moves.

The new fresh-source witness requires real Parked/Ready/Suffix/Retired
ordering and an independent worker to run while the target is pending;
the completed target returns true, but one saved false results in a
sent false. A checker-only mutable variant remains allowed as ordinary
source but is not admitted to the split. No new timers, external data
or repeated full gate are needed. This proves neither general typed
await nor capture arbitrary layouts, portable VM/PE native parity,
or checked archives for the added shape. Verification is still pending.
