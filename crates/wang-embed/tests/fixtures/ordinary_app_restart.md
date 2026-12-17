# Ordinary App restart through the Win64 Embed C SDK

This is a focused, verified Windows x64/MSVC acceptance fixture for an ordinary
unsigned App. It does not use the protected App publisher, activation owner,
native role, or trust store. The exact observed run is recorded below.

## Exact authored flow

- **Write process:** An ordinary ABI 2 App A loaded from its archive starts
  at 40 and its main returns 42. The real public hot reload installs B and
  retains 42, instead of loading B's cold initial value 900. B's frame
  advances by 5 to 47. Its checkpoint writes a 52-byte typed WNGR1 record.
  The process also saves A's earlier 52-byte typed record to check the
  application's wrong-producer refusal. Both are exact independent binary
  oracles and are created exclusively under fixed leaves.
- **Fresh read process:** Cold-load only B through the C ABI and confirm it
  starts at 900. The truncated B record must be rejected by WNGR1 import
  without changing the output handle or active state. The valid A record
  has the same WNGR1 schema version and is accepted as a detached handle;
  the authored Wang restore function rejects its application epoch 1.
  The valid B record is also detached until explicit checked restore, and
  the host releases its handle. Then call B's actual main and frame and
  observe 52 and 57. The reader does not open A or write any files.

The two phases communicate only with the saved files. No engine or handle
crosses the process boundary. Application epoch is an ordinary payload
field validated by the example, not archive authentication or protected
anti-rollback. This is explicit application restore of one scalar and not
automatic VM recovery, transactionality across files, or power-loss proof.

## Owned staged acceptance

1. Freeze one clean source/tree and pin the exact x64 MSVC compiler, SDK
   header, matching Embed DLL and import library, producer EXE, and
   consumer EXE against that candidate. Reuse one already owned build root;
   do not rebuild the full workspace for the fixture. Compile only the
   same-source producer target (`cargo test --no-run --locked --offline -j1
   -p wang-embed --test ordinary_app_producer` on the sole warm writer),
   then in a bounded owned Job select
   ordinary_app_restart_producer::stage_exact_ordinary_app_restart_archives
   with `--exact --ignored --nocapture --test-threads=1`. Its absolute fixed-drive
   output and working directory must be the same preapproved empty
   directory. Supply WANG_D07_RESTART_SOURCE and WANG_D07_RESTART_TREE
   (exact lowercase Git IDs), WANG_D07_RESTART_OUTPUT, and
   WANG_D07_RESTART_INPUT_SHA256 (independently measured exact raw uppercase
   SHA-256 values joined A:B for ordinary_app_restart_a.wang and
   ordinary_app_restart_b.wang). The producer opens both exact App images
   before writing; each output is capped at 4 KiB. No loose source shall be
   in the consumer's execution directory.
2. Compile ordinary_app_restart.c as C11 using /utf-8 /W4 /WX /MT,
   an approved SDK include directory, exact import-library path, and
   separately owned output paths. Review its actual Embed DLL import
   and bind the exact sibling DLL, not a static or ambient Wang runtime.
   The C process also compares the actual loaded DLL path.
3. Use the prepared-only `scripts/verify-windows-ordinary-app-restart.ps1`
   adapter, not direct execution. The adapter accepts `-Plan`, its uppercase
   `-PlanSha256`, and an approved `-ScratchRoot`; only the optional switch
   `-VerifyPreparedOnly` stops after admission without launching either App.
   Its plan schema is `wang-ordinary-app-restart-assay/1`, with source, tree,
   an independently approved producer-binding path/hash, and held input
   roles. Its binding schema is `wang-ordinary-app-restart-producer-binding/1`,
   target `x86_64-pc-windows-msvc` and purpose
   `ordinary-unsigned-explicit-app-restore`. Review the one producer and one
   native C compile receipts, corroborate the same-source SDK manifest and
   actual import role, and approve the exact plan bytes before live use.
   The adapter creates one fresh run state directory and launches
   exactly two C processes after the separately completed preflight:
   first arguments are write, absolute archive A, absolute archive B,
   absolute sibling DLL; next arguments are read, absolute archive B,
   absolute sibling DLL. Each process starts in that same run-state
   directory; only the fixed predecessor.wngr and accepted.wngr are
   created by the first. Use minimal environment, no network, closed
   stdin, capped streams, and ten second per-process root deadlines plus
   the supervisor's finite drain/termination allowance. Do not reuse the
   prior rollback fixture adapter as if its argv and checks matched.
4. Require two independent Job receipts and distinct process identities:
   both exit 0 naturally, both captured streams reach physical EOF, no
   descendants remain, no cleanup issues. Writer stdout is exactly
   ordinary-app-restart-write/1 A=42 B=47 then one LF; reader stdout
   is exactly ordinary-app-restart-read/1 cold=900 restored=47 main=52 frame=57
   then one LF; stderr is empty. Verify both saved file identities, lengths
   and SHA-256 after writing and after reading. Retain only the small
   original receipt and retire verified owned artifacts afterwards; on an
   ownership mismatch stop instead of sweeping. No formal Windows or
   protected-client acceptance follows from this receipt.

## Observed Windows restart receipt

On Foshan / Windows x64 MSVC, the runtime-tested commit was `35270a9751758ecdd1206da26fa27e6bca5f1a26`, tree
`39bf93bffe6dd83a34e3a4ed7daa90b29cc32656`. The independently prepared x64 C host was
linked against the matching, held Windows Embed import library and used the
matching sibling DLL and public header. The two ordinary ABI 2 archives
were produced from their exact held Wang sources.

Two distinct C-host processes each entered their own Job before execution,
closed stdin, exited naturally with code 0, reached physical EOF on both
streams, and left zero active Job members. Stderr was empty. Each stdout
line ended with one LF:

```text
ordinary-app-restart-write/1 A=42 B=47
ordinary-app-restart-read/1 cold=900 restored=47 main=52 frame=57
```

A really ran before hot reload; B retained A's 42 and advanced it to 47.
The second process cold-loaded B alone and first saw 900. WNGR1 import
rejected the truncated record without publishing a handle or changing state;
the valid A record's application epoch was refused by the explicit Wang
restore function, not by archive or record authentication. B's detached
record was explicitly applied and its handle released. B's actual Wang
main and frame then returned 52 and 57. Both held 52-byte records kept
their file identity and exact bytes through the reader. The adapter retired
those records and its original, now-empty run-state directory.

The outer adapter took 2.416 seconds for this run; this is not a benchmark.
The separate MSVC compiler root returned 0. Its sole independently identified,
owned `vctip` helper needed forced retirement after an evidence-receipt
collision, so the toolchain preparation was not an entirely natural tree
exit. This does not affect the separate natural App receipts.

The evidence covers explicit restore of one scalar with the ordinary
unsigned Embed C API. It neither changes product behavior nor proves
automatic VM restore, trusted or protected App activation/storage,
authorization to roll back, power-loss recovery, formal Windows acceptance,
or Linux execution.
