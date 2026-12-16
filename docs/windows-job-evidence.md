# Windows held evidence and one-Job receipts

The Windows harnesses already own process launch, pipes, and their specific Job
handles. This support module does not launch or discover processes, impose an
OS policy, replace a runner, or execute JSON. Use it only with a trusted
producer and an existing task-owned directory. This change enables no new gate.

## Held files and typed receipt

- In a verified local task-owned directory, call Open-WangHeldFile with an
  absolute path and approved SHA-256. It rejects reparse ancestors and
  noncanonical local paths, holds a read-sharing-only handle, and hashes that
  handle rather than authorizing a pathname reopen. Dispose its Stream in a
  caller's finally block. Read-only attributes are not an integrity check.
  Untrusted parent namespace races and signer authentication are outside scope.
- ReadBytes is only for small JSON. Pass those held bytes to
  Read-WangJobEvidence with the approved stage, image SHA and exit. This is one
  typed record, not a launch recipe. On PowerShell 7.4, .NET JSON already
  preserves dates as strings; the seven-fraction UTC identity is validated and
  kept exactly. Reject BOM, malformed UTF-8, missing/duplicate/unknown or
  differently-cased keys, non-ASCII stages, and incorrectly typed numbers and
  booleans. Other receipt shapes are not automatically converted.
- The schema is wang-windows-job-evidence/1. Its keys and types appear in the
  validator and metadata tests. Compare returned stdout/stderr digests to
  independently held raw stream files; presence or length does not prove EOF.

## Outcome and eventual soak use

A natural result requires authentic before-execution enrollment, expected root
exit, root reap, both actual EOF records, zero members before cleanup and at
final readback, and no forced cleanup. Active count at root exit may be
nonzero if it naturally settles before cleanup. HeldKnownHelper means one
remaining member in the original Job whose PID, exact UTC start and image SHA
match separate approved pins, without any cleanup. It is neither a natural
result nor permission to terminate anything. Keep any later authorized
cleanup proof separately; never relabel the original record.

## Short infrastructure witness

The Windows resumable acceptance runner now requires PowerShell 7.7 with
ProcessStartInfo.StartSuspended and SafeProcessHandle.Resume() (provided by .NET 11 on Windows).
A missing pair is diagnosed as PostStart but rejected before any Wang child.
The ordinary gate does not collect raw receipts by default.

Run only the short infrastructure witness with the independently approved
PowerShell executable SHA-256:

```powershell
pwsh -NoProfile -File tests/verify-windows-resumable-process.ps1 -EvidenceOnly -ExpectedPowerShellSha256 <approved-sha256>
```

This path uses the same suspended launch/Job and marker reader as the
resumable acceptance runner. Its one noninteractive PowerShell child is
identified through the original held process handle while suspended. The
witness checks the original nonzero exit, both raw EOFs and byte digests
(including the consumed marker and mixed line endings), and natural zero
Job population before cleanup. It emits one typed receipt on success. It
does not launch Wang, run the ordinary fixture set, or prove a 72-hour soak.
Adopting receipts in a future long-run controller remains a separate step.

### Opt-in single-root custody

Only the short witness's explicit `-EvidenceOnly -SingleProcessCustody` path
uses this policy. A later managed-libtest gate may reuse the same `Launch` and
`Complete` helpers with one independently held executable, one root invocation,
and no planned subprocesses. Ordinary fixtures and receipt schema remain unchanged.

The runner configures a fresh unnamed Job with active-process limit 1,
kill-on-close and no breakaway before starting the suspended root. It reads
back the kernel policy and exact membership, and binds the original handle's
PID, creation FILETIME, and held image before resume. At natural completion it
requires the same process handle to signal, actual expected exit, both raw EOFs,
zero active count and empty membership. This process limit is independent of
Wang's managed scheduler limit of two in-process thread workers.

`SingleProcess.strict` is separate from ordinary process/stream evidence.
A bounded, nonblocking drain of the associated private completion port can flag
unexpected observations but does not manufacture an identity from a PID notice.
Win32 Job messages can be lost, and even a failed assignment can increment the
cumulative count. A limit violation, unexplained accounting, or foreign notice
refuses the strict result without claiming an extra process's identity or
repeating the run. A verified active-process limit does not prove that no child
creation was attempted. No historical result is recertified.
