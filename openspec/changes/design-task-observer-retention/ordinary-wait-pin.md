# Temporary ownership of a fresh ordinary Join target

The Windows x64 MSVC source and no-source ABI 2 VM already allow certain checked
ordinary workers to park at Join. For that existing fresh-main admission only,
the scheduler's dormant index owns the registered frame. The target's waiter map
links to that registration weakly. The claimable payload holds one temporary pin
to the exact observed record already validated for that worker and scheduler.
It never becomes a producer ticket or an observer value.

Terminal publication still hands off waiters after releasing the target gate.
A notifier or cancellation of the waiter claims the frame once. The winner
unlinks only its own registration, drops the target pin outside the gates, and
delivers the existing result or discards the waiter before the handoff tail
retires. Cancelling one waiter neither cancels the target nor consumes its
sibling registration. Fallback, explicit resumable admission, root ownership and
the terminal ordering are unchanged.

One pending Core proof uses checked source and an independently reopened ABI 2
archive. Two ordinary observers capture distinct lexical aliases of the same
live Task; the bounded controller observes both inserted weak links and cancels
the first. The second resumes once after normal completion. The test checks
physical registration release, one release of each real temporary pin, terminal
outcomes and quiet ownership accounting. It uses the existing fresh-main
eligibility; it does not enable the separate private fixture admission.

Ordinary Task values and cross-thread copies still use the current nominal
handle representation. Dropping one does not cancel the task, and this step
does not reclaim historical Task records, add a user-facing lifetime API, or
change PE, explicit resume, host or C ABI behavior. No execution evidence yet.
