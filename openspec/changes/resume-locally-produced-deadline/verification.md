# Checked locally produced deadline: Windows evidence

Detached baseline `7aa3257fb13fed1720edc92c64edcc51a4369b68`, NEKO233
Windows x64 MSVC. The existing capture wait graph still produces its original
descriptor. The new exact shape uses one private descriptor tag and the
previously unused top spill position for a single scheduler-created receipt.
PC 0 executes the new start body before the sole checked wait. Its result
carries a signed int32 duration, not a Task identity. The existing timer service
creates the Task in the continuation's own scope. The normal waiter gate
handles a timer that has already settled, cancellation during registration, or
dormancy. Neither mode launches a new worker per pending deadline.

The required tracked freestanding object is generated from the changed
`crates/wang-aot/src/runtime.c` with `pwsh -NoProfile -File scripts/build-aot-runtime.ps1`.
The normalized COFF (including the existing chkstk merge) has SHA-256
`55b0ce1bd2c96336ba40c37fcae4a56362ada1217effd92de2c7018169fba31f`.
No ignored auxiliary runtime object belongs to this change.

```powershell
cargo test -p wang-cli --test resumable_task_parity local_deadline_ --offline
cargo test -p wang-cli --test resumable_task_parity after_ms_ --offline
cargo test -p wang-core --lib local_deadline_single_worker_owns_start_pending_and_ready_cancellation --offline
pwsh -NoProfile -File scripts/verify-windows-local-deadline-resume.ps1 -Wang <wang.exe>
# In the same PowerShell:
& ./scripts/verify-windows-resumable-tasks.ps1 -Wang <wang.exe> -Fixtures scheduled_workers -Modes VM,PE -Rounds 1
```

The ordinary game-wave source in `resumable_local_deadline.wang` runs through
source VM, a cold checked archive, and a freshly generated default in-tree PE.
One prologue is observed per launch. Zero and a positive interval resume once
with success; a dynamically invalid 60001 ms resumes with false and the
existing scoped Failed terminal. The caller's retained integer Arc returns to
its initial count after every Join. Both application streams are exact; the
archive has its one standard installation/provenance line on stderr, not an
application diagnostic. Native compilation requires the default self-linker
and `--no-plugins`; no hosted run was performed.

The physical PE probe holds the caller and an existing timer service behind
scratch-file gates. It observes the prologue and a nonterminal scope before
sampling. Baseline and parked states had the same two OS thread IDs (main and
the existing reactor), not merely the same count. The caller then cancels the
parent; the frame and locally produced timer drain without running the awaited
tail, and the Arc ownership count returns to baseline. The baseline timer is
also cancelled and drained. No short elapsed-time ratio is the test oracle.

The single-worker Windows VM test additionally holds exact gates before queued
start, during a registered pending timer, and after readiness is queued but
before delivery. It sees one frame ticket, one timer producer ticket only while
pending, independent work on the same one worker while parked, cancellation
of the scope, zero tail effects and exact owner release. It distinguishes
before-start (no timer receipt) from admitted timer cases. These logical
readiness gates are independent of the physical PE pending-thread probe.
Ordinary aliases/direct calls, implicit main/test entry, a second or escaping
local await and explicit Win64 hosted override fail closed. No general async call migration, scheduler
reclamation, arbitrary waitable, I/O, or non-Windows result is asserted.
