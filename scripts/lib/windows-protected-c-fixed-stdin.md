# Prepared fixed-role file stdin for the protected C fixture

`windows-protected-c-fixed-stdin.cs` is an uncompiled acceptance helper
draft, not a Wang launcher, product entry point, stock SDK, or active test
gate. Its sole consumer is the explicit Win64/MSVC
[protected App C fixture](../../docs/protected-app-embed.md).

## Pinned composition, before any future execution

- Independently admit the exact target commit, toolchain and build outputs.
  Only two Cargo roles are required: the ignored same-source Core producer
  and the optional same-source `wang-embed --features protected-app-v1` DLL
  and import artifact. The fixed authored C fixture is compiled once
  against that exact import library and held header, with assertions on.
- Hold `scripts/verify-windows-resumable-tasks.ps1` with known tracked blob
  `4838130fc335e5c665a8367727a69c627340f91d`. The exact admitted raw digests are LF
  `921F626310CAA5380C6B36B55BC6FE56C95497C5162FAB5F6EBBC7947D26ED9A`
  or CRLF
  `691BA29C7E512C24E0D8C3D2412A802C12C0FA07776E9ECB0B3D3EC846E8C559`.
  Select only its existing `Initialize-ResumableJob` C# literal, without
  evaluating or executing the enclosing helper. In a fresh compile scope,
  review and require exactly one occurrence of each adaptation:
  `sealed class WangResumableJob` to `sealed partial class WangResumableJob`,
  `Flags = 0x2000` to `Flags = 0x2008, MaxProcesses = 1`, and
  `const int Limit = 65536` to `const int Limit = 8192` in the old evidence
  capture. Append this held C# file exactly. It reuses that Cap1 Job,
  image query, accounting, stop and byte evidence capture rather than
  modifying the original managed path. No reflection or reopening by PID.
  Require separate review of this composition before any local compile.
- The caller owns a prevalidated ordinary canonical local case root and
  excludes concurrent mutations or other process launches in this runner.
  Provide only pre-created `bin/` and `temp/`, a held standalone
  `bin/protected-app-session-v1.exe`, and exactly its same-source sibling
  `bin/wang_embed.dll`. Supply independently approved hashes, not paths
  or a hash computed to adopt an arbitrary existing executable. Windows
  system directory is explicitly verified by that caller, not selected by
  the fixture or an archive. Do not rely on the current user environment
  or profile.
- Capture the synthetic producer in capped memory. Do not send its raw
  output to progress or exception logs, and never use actual credentials.
  Build `transition.stdin.hex` and later `resume.stdin.hex` as separate
  exclusive files in the owned root. Use exact approved lengths and SHA-256
  of lowercase hex lines terminated by LF, no BOM, CR or trailing data.
  Nine fields fit under 9 KiB, including each wire at up to 2,000 bytes;
  the tenth field is the first child’s independently retained 112-byte
  record. Write no file or input from an unobserved process result.
- The typed coordinator below invokes `RunPreparedProtectedCFixture` for
  the transition then, after independent B-record custody, for resume. It computes all role names and
  the two command tails itself. For each input, its first ordinary one-link
  descriptor verifies the exact byte shape and digest under read-only
  sharing. A second separately opened descriptor with the same file
  identity and native cursor zero is the only inherited input; closing the
  parent’s launch descriptor does not change the still-held pin. It sends no
  managed/async input and does not read through a filename in the child.
- This path uses native suspended creation with the three explicit stdio
  handles and the private at-create Cap1 Job. Read actual PID, image,
  creation time and Job membership on the returned process handle before
  exactly the one authorized resume. Two independently capped output
  drains must reach actual EOF. Natural success also requires exact root
  exit, structured expected result and zero final Job population. Errors
  stop and reap only that owned Job, without leaking captured content or
  trying a different invocation.

The launch itself writes no files. The owning outer coordinator
cleans only independently admitted same-ID input files and scratch after
both owned processes and all held handles retire, never trees discovered
from unknown contents. Record only phase, lengths, file identities, exact
digests and the typed Job evidence, not the input (even synthetic). This
source draft does not demonstrate physical Windows compilation or launch.

## Prepared typed continuation (not run)

The only normal controller is the separately pinned, definitions-only
[proof module](windows-protected-c-proof.psm1). Run under an independently
admitted x64 PowerShell 7.7 / .NET 11 process. The approved outer stage
already loaded the exact scratch identity helper and the pinned
`windows-job-evidence.psm1` definitions as `WangProtectedPinnedEvidence`.
It separately compiled the admitted Cap1 literal and this fixed native
extension after source review, and retained exact same-source
`pwsh` / `consumer` / `embed` / `header` / `import` / `producer` roles and
hashes. The module compiles or starts none of the setup or producer roles.
The supplied WinDir must match the actual installed system directory’s
parent. No executable search, argv overrides, raw shell, or stock SDK.

Use the exact Core producer test with `--exact --ignored --format terse
--nocapture --test-threads=1`, stage identity `protected-c-fixture-producer`,
the full named selector, and capped in-memory stdout. The module verifies
the producer’s natural Job receipt and both stream digests, accepts exactly
the nine ordered fixture-marked rows, and independently SHA-256 checks
A/B bytes against their respective pins. Unexpected or repeated producer
markers, lengths, paths, host roles or receipts refuse before the first
consumer. The outer caller controls the read-only, independently
authenticated build receipt and owns producer input memory; do not print its
raw contents.

The coordinator exclusively creates both well-known files using original
read/write handles under the held case, flushes exact LF bytes, and records
native volume/FileId, cap and digest on each original creation handle
before it closes. The launcher refuses a differing identity prior to
creating a child. The first role must return its expected typed natural
evidence and stdout SHA for the exact 112-byte receipt line (LF or CRT CRLF)
before the second file can be allocated. Its tenth line is just the lowercase
receipt hex then LF after the identical first nine lines. A distinct second
process and later creation time, the same held PE/DLL and a separate stdin
FileId are required, with independently verified raw output SHA for the
single cold result and empty stderr.

After both phases or any first failure, attempt only exact fixed-frame
retirement. The helper opens the original FileId with exclusive read/delete
access, compares canonical path, one-link ordinary type, size and SHA,
resamples the same handle, marks deletion through it, then confirms the
fixed name is absent. No name-based delete. Unknown, raced, held or
unconfirmed objects are retained and prevent a green receipt. The module
does not delete the case root, the pinned build artifacts, or anything
outside the two created slots. A failure stops the sequence; do not retry.
A successful typed receipt contains only metadata and digests, never
the raw input frame, stdout, secret fields or record bytes.
