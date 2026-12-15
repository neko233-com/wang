## Verified fresh CLI quiet-error worker reaping

After the checked Windows fresh root exits with an error, its existing close
scope must first reach Quiet. That means its own reservations, bodies,
terminal publications and winning handoff tails have retired. The root has
already lost its admission authority. Only its exclusive ordinary scheduler
owner may then close the sole sender under the enqueue/grow gate, with zero
pending work, no deadline or private I/O service, and no self-join. It must
release that gate before waking or joining any real worker threads. The
original diagnostic remains exactly the returned diagnostic. No new wait
for tasks or services is added. Timeout, service, attached, and no-proof
paths keep the previous behavior. Success uses the prior path unchanged.

Verified targeted Windows x64 MSVC wang-core test:
interp::root_cli_bridge::tests::quiet_fresh_root_error_joins_its_ordinary_worker_pool.
The checked program launches one normal cooperative worker with a finite
worker-only sleep and signals readiness before the deliberate root assertion.
The observer retains only a queue Arc, so release of the last Arc is not an
exit witness. Require one original diagnostic (same source span and notes),
actual worker-handle joins, a single Cancelled worker terminal and body/final
retirement, and no owed work. Wall-clock proof is not inferred from the sleep;
timeouts, timer-service retirement, host/DLL unload, other platforms and
general P0 task closure are outside this slice.

The selected Windows x64 test on a71ee091 ran once and passed naturally, preserving the original diagnostic and confirming actual worker joins. Job SHA-256 `221A4D030E013281B4277F8EEBFC132475B0C97932D91B0AFE9B008B9178A221`. See the [W82 local record](../../../docs/windows-w82-validation.md) for measurement scope.
