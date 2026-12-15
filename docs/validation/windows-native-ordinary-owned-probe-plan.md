# Private Win64 ordinary owned task probe

Source-only handoff. No stock symbol, Rust route, execution, asset change, or acceptance
is implied. This code exists only in the freestanding runtime with the additional
`WANG_PRIVATE_ORDINARY_OWNED_PROBE` definition. Hosted/POSIX and all existing spawn,
capture, observer and error paths are unchanged.

The trusted caller passes a non-null typed thunk `void(void *context, i64 mode)`
and the initialized arena context once. A null context, or a missing thunk (outside
the admitted producer contract), transfers nothing. A valid pair is consumed on every
return, including a zero handle. In mode 0 the thunk may enter the body and must release
every typed slot; in mode 1 it releases the same initialized slots without entering
the body or relying on task TLS. Neither mode frees the base context; C alone frees it.
Neither mode unwinds through C. Argument evaluation, producer-side rejection before
this boundary, and typed retain/release generation are independent compiler work.

Before admission, allocation/setup/CreateThread refusal retires temporary private
allocations and delivers mode 1 after leaving the heap gate. The first successful
TLS allocation stays under the existing process owner, not a per-task ticket.
The normal worker starts behind the same heap gate that publishes its real handle,
registry entry and single pending count. It invokes only its own consumed-once
sidecar outside that gate. A never-started or pre-cancelled body is not called.
The worker releases typed slots and returns the arena block before the graph can see
terminal. Before entry it records one TLS phase: verified unbound, partial exact
self-bind, verified bind, or unknown. A never-bound release-only call must still
read as empty when it returns. Partial self-bind is release-only; it and a verified
bind require the exact same task pointer before a successful clear plus empty readback.
An empty read after a previously observed bind is not authenticated retirement.
An unknown phase never gains permission from a later read. Failed-but-clean TLS setup
uses the existing private task failure state.

A TLS cleanup or handle-close result that cannot prove safe return records the actual
unsettled sidecar, task, handle and pending obligation; it does not publish terminal,
retry the handle, replay the callback or assert clean Drain. Nothing tries to recover
this deliberately unsupported failure branch. Successful worker-side CloseHandle
only retires that handle, not the physical thread; the worker can still dispatch
ready work and return. No observer lifetime changes: handled records retain the
existing process lifetime.

Future exact Windows-only harness, compiled and run only by separate authorization:

- One ordinary fixture-owned initialized context with a real retainable control and
  scalar zero/negative sentinels. Start in mode 0, establish once-only ordered body
  and typed release, and use a finite fixture barrier inside cleanup to show Done and
  Completed remain false until release. Then observe Join and the surviving original
  owner; check balances before publishing anyone else's state. Each wait must be
  bounded by the owning harness.
- With the same legitimate initialized inputs, C test-only control
  `FS_OWNED_REFUSE_BEFORE_THREAD` checks one mode-1 release and zero handle, no
  business body, no increment of registry/pending/worker id. It is not real
  CreateThread failure evidence.
- With `FS_OWNED_REFUSE_BEFORE_TLS`, let a real worker cross admission but skip
  TLS install on an actually empty slot, then observe mode 1 and a once-failed
  terminal after cleanup. It is a deterministic control, not evidence of a Win32
  TLS failure or recovery from an unknown handle state. A null-context control has
  no callback or transfer. Do not test malformed pointers or execute old unsafe paths.

No claim for Windows release, async, Host, scoped/tokenized tasks, task-observer
retirement, arbitrary callbacks, failed OS ownership, or full native error unwind.
