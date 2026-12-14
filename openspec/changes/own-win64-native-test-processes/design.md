## Boundary

A file owns its process tree; this does not establish ownership of tasks in the image.
No attempt to recover a second case after an infrastructure failure. This change does
not turn stdout into authenticated receipts or assign a meaning to exit 86.

## Supervision

One private, unnamed, non-inheritable Job with kill-on-close per executable. Use
STARTUPINFOEX with JOB_LIST and HANDLE_LIST, explicit application path, NUL stdin,
two independent pipes and a suspended primary thread. Release the parent's writes,
check membership and resume the returned thread. No late attach, shell, PID lookup,
named cancellation, or unsupervised fallback on unsupported hosts.

After compilation each worker services both pipes incrementally and checks the root
process and optional monotonic budget. On root exit with remaining processes, capture
error or timeout terminate only this Job. Bound final cleanup independently, including
active-count verification and both EOFs. A lost/truncated stream cannot pass.
Ordinary success needs a complete ordered result set and an agreeing exit status.
Failures retain artifacts and primary diagnostics. Existing file ordering, unsupported
accounting and parallel selection remain intact.

## Rollback and limits

Revert this isolated CLI change to remove the flag and Job path. No runtime asset
changes. Compatibility requires Windows JOB_LIST support and nested Job admission;
failure is explicit. Timeouts do not cover build, discovery, hooks or queued files.
The default remains unlimited for legitimate long-running tests.
