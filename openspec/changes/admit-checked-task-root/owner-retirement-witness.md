# Private checked-root owner retirement witness

This is a verification-only compiler/runtime pairing. It is not the ordinary
Win64 runtime, a release asset pack, or a new Wang function or command. A
witness must not issue, transfer, cancel or settle a runtime obligation. This
change only samples facts from the existing exclusive ENTRY_V1 kernel.

## Facts and placement

- `fsra_seal_locked` first spends the original root borrow, checks the same
  owner and freezes the actual TF prefix. Only there may the witness bind
  the nonzero generation, already admitted timer/service epoch and actual
  admitted captured-Join frame. Taken-with-failure is not ticket admission.
  A parked waiter may not have acquired its physical worker yet.
- `exit.inc` waits on each original worker/service handle outside the graph
  lock. On return, the existing checks revalidate its separately owned
  handle, generation and worker turn or timer-service epoch. Record the
  genuine `WK_WOKEN` edge just before the existing Close, then record Close
  only after that call actually succeeds and the role becomes REAPED.
  The implementation keeps the existing Close and lock placement; it does
  not add a wait, query, scheduler event, retry or close.
- `fsra_balance_locked` checks and commits its sole `FR_SETTLED_ONCE`
  transition before sampling actual timer, frame, receiver and notice
  residuals. These are readings of current owned state, not subtracted
  counters or inferred process output.
- After matching the actual checked main's return to the closed root,
  `fs_root_process_v1` emits one bounded ASCII record on stderr outside
  the graph lock. No user bytes, paths, callback names, handles, pointers,
  IDs or epoch values are emitted. If the distinct role receipts and final
  complete snapshot are not observed, the external gate is unmet. The
  observer cannot make this into a successful program or change a return
  code or diagnostic. It does not certify park, terminal cancellation kind
  or arbitrary resource recovery.

## Separate private materialization

Unset/empty `WANG_PRIVATE_FS_ROOT_RETIRE_WITNESS` at Cargo build time uses
the existing ordinary compiler asset recipe. Only exact `1` on an
x86_64-pc-windows-msvc host and target selects the private compiler recipe;
an unsupported nonempty value fails. The same explicit checked CLI is
needed to use the pair. It creates no public option and no lookup in a
project, runtime environment or cache. Standard assets are still discovered
only in their ordinary top-level directory.

The six independently reviewed pins use the existing role order and format,
but the private source reads only
`build_support/checked_root_retire_witness_v1.sha256` for this mode.
ENTRY and stack reside in the separately ignored
`assets/checked-root-retire-witness-v1/`; Types, Sync, Log and the raw
assembler source keep their current roles. Missing approval, mismatched
bytes, or the other ENTRY marker do not fall back to the normal pair.

The witnessed ENTRY uses both `WANG_FS_ROOT_ENTRY_V1=1` and
`WANG_PRIVATE_FS_ROOT_RETIRE_WITNESS_V1=1`. Its prefix is
`wang_fs_root_retire_witness_input_v1_` and its exact MSVC marker recipe is:

```text
/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_FS_ROOT_ENTRY_V1=1 /DWANG_PRIVATE_FS_ROOT_RETIRE_WITNESS_V1=1 /DWANG_FS_ROOT_INPUT_MARKER=
```

Frame prefix, flags, the existing 18 ordered ENTRY inputs and then
`fs_root/retire_witness.inc`, with each byte string preceded by its
little-endian u64 size. Use the exact raw checkout, including EOLs. The
ordinary ENTRY algorithm still uses its original prefix, flags and 18
inputs; guarded edits can change its raw source digest even though the
unguarded C preprocessor route is preserved. Do not reuse an old ordinary
ENTRY pin for newly changed raw files. Both variants recognize a marker
from the other family as unexpected, including a dormant symbol. Witness
contributions are local to the witnessed ENTRY; no new provider, Win32
import or public symbol is authorized.

An eventual execution must first create and independently review the
actual private object and paired CLI from the same source, and inspect the
actual retained provider/relocation closure. Keep it local, no executable or
object distribution, and no change to a stock build. A clean wrapper or
a manifest is not a runtime pass.

## Checked owner-retirement gate criteria

Use only the existing dependency-free Ready and benign Abort sources with
the actual local verified `build-bin --no-plugins --checked-task-root`
CLI. No change to the task graph or deadline, no sleeps added to arrange
events, and no reuse of a prior observed executable. Check each newly linked
AMD64 Console PE and run at most once in a fresh private directory under
an independent bounded BeforeExecution Job. Require actual exit, both EOFs
and natural zero Job membership. No app watchdog termination counts.

- Normal control: exit 0, stdout exactly `42` and LF, stderr exactly
  `FRW1:A=11,W=11,S=11,D=0000,E=1` and LF.
- Legitimate root interruption: exit 1, stdout exactly `43` and LF,
  stderr exactly original `wang: root interrupted` and LF followed by
  `FRW1:A=11,W=11,S=11,D=0000,E=2` and LF.

`A` is genuine T/F admission. `W` and `S` are the ordered physical
worker/service Wait/Close facts. `D` is actual remaining T/F/R/N debt
(in that order). `E=1` is the existing normal settled branch; `E=2`
is the existing drained root error, never successful exit. A racing actual
`42` on Abort or any missing fact is unproven, not a reason to rerun.
No absence of a parked interval or source-level Cancel can be inferred from
these fields. The uninstrumented Phase A/B receipts remain separate.

## Measured private result

At source 11ffc2cde1d2a5f8bcf143ce32adb81a3ba73c57, one fresh private
compiler build produced the selected witness recipe and embedded the five
reviewed object roles. The ordinary inventory recipe did not change. The
explicit checked CLI linked both unchanged Wang sources into fresh AMD64
Console executables; the retained imports and generated relocations were
checked against the link report. Neither executable reused the earlier
uninstrumented images.

- Ready exited 0 after 1.574 seconds. Stdout was exactly 42 then LF. Stderr
  was exactly this record then LF:

      FRW1:A=11,W=11,S=11,D=0000,E=1

- Abort exited 1 after 69 milliseconds. Stdout was exactly 43 then LF.
  Stderr kept the original diagnostic first, then the record, each ending
  in LF:

      wang: root interrupted
      FRW1:A=11,W=11,S=11,D=0000,E=2

Both records show genuine timer and frame admission for the same root
generation. Each role's Wait bit was captured only after its original
owned OS thread handle was signaled and revalidated; its Close bit only
after successful Close and the corresponding REAPED transition. The
post-settlement snapshot had no remaining timer, frame, receiver or
notice debt. These are observations of the actual transitions, not
deductions from exit status, elapsed time or an outer Job returning zero.
E=2 is the drained root error; it is not a successful return.

All five jobs (compiler, two links and two applications) were admitted
before execution, reached both stream EOFs and exited with natural zero
Job membership; there was no application watchdog cleanup or repeat.
In the earlier object-only stage, the C compiler itself exited 0 and both
streams reached EOF, but one independently identified, owned compiler
helper was stopped separately. That compiler Job did not drain naturally.
The assembler Job did.

This proves the retirement edges for these two instrumented Win64
freestanding graphs only. Stock or uninstrumented builds did not emit
these receipts. This gate does not establish a parked interval, the
terminal kind of every task, source-level cancellation, broader runtime
behavior, or availability of a distributable asset pack.
