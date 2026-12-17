## Boundary

A file owns its process tree; this does not establish ownership of tasks in the image.
No attempt to recover a second case after an infrastructure failure. This change does
not turn stdout into authenticated receipts or assign a meaning to exit 86.

## Supervision

One private, unnamed, non-inheritable Job with kill-on-close per executable. Use
STARTUPINFOEX with JOB_LIST and HANDLE_LIST, explicit application path, NUL stdin,
two independent pipes and a suspended primary thread. Use DETACHED_PROCESS with
STARTF_USESTDHANDLES: this detaches the console, **not** the Job. CREATE_NO_WINDOW
could leave a second Job member past the exit of a program that launched no child
([controlled comparison](verification.md)). Never ignore a member by name or assume
it is a console host. Compare the original root ID only while its process handle is
held; a signaled root can still appear in accounting. Require zero active members
before success.

After successful creation, release the parent's write handles, check membership
and resume the returned thread. No late attach, shell, PID-based handle lookup,
named cancellation, or unsupervised fallback on unsupported hosts.

After compilation each worker services both pipes incrementally and checks the root
and its monotonic per-file deadline from primary-thread resume. The stock native
test command defaults to 60 seconds, accepts a positive override and retains at most
1 MiB of each output stream. On root exit with remaining processes, capture error,
output excess or timeout terminate only this Job. Bound final cleanup independently,
including active-count verification and both actual EOFs. A dropped or truncated
stream cannot pass; exceeding a cap keeps the prefix and discards later bytes during
bounded cleanup, not a synthetic EOF.
Ordinary success needs a complete ordered result set and an agreeing exit status.
Failures retain artifacts and primary diagnostics. Existing file ordering, unsupported
accounting and parallel selection remain intact.

## Rollback and limits

Revert this isolated CLI change to remove the flag and Job path. No runtime asset
changes. Compatibility requires Windows JOB_LIST support and nested Job admission;
failure is explicit. Timeouts do not cover build, discovery, hooks or queued files.
The default bounds the generated test image, not the compile queue, independent
programs or total output across many files. This scope does not promise immediate
disappearance of every descendant at root exit, containment of external services,
per-invocation task-memory retirement/notification, or general scheduler quiescence.
