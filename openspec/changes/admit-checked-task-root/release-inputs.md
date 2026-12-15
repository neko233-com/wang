## Optional local pairing

This change supplies source only. A normal checkout or distributed compiler
does not contain approved checked-entry assets. Ordinary AOT needs only its
existing SDK. The opt-in is for local Windows x64 MSVC development after
independent review of the exact inputs and COFF output. The application cannot
provide or redirect those inputs.

Use a disposable checkout and a separate output root. Do not commit, upload
or distribute the raw objects, approval file or a compiler embedding them.
Compiler-generated metadata may contain absolute local paths. Git ignore
rules are a local convenience, not a packaging or privacy check. There is no
supported reproducible distribution producer or distributed checked-entry pack in this change.

### Explicit local producer

The [checked ENTRY local producer](local-producer.md) can stage and build
the two raw objects from independently pinned inputs with existing Windows
tools. Its outputs are unapproved and not reproducible release assets.
The separate procedure below remains mandatory; the producer never
provisions an SDK or authors the approval.

### Independent local review

1. Pin the candidate tree, raw source bytes including the checkout's CRLF/LF
   policy, and the actual x64 MSVC compiler/assembler versions, identities and
   executable digests. Work in a fresh local output directory and verify
   resolved input/output paths and owners. Use the approved toolset includes.
   Avoid reparse points, aliasing, stale outputs, hidden compiler overrides
   (`CL`, `_CL_`) and test selectors. Do not accept an unverified tool or read
   closure as release evidence.
2. Frame the UTF-8 prefix `wang_fs_root_input_v1_`, the exact flags below
   through the final equals sign, then every relative UTF-8 name and raw file
   from `linker/coff/checked_fs/assets.rs::ENTRY_INPUTS` in order. Prefix each
   field with its little-endian u64 byte length. The ENTRY marker is the
   prefix plus lowercase SHA-256 of the framing. Verify all 18 inputs and the
   actual include closure. Do not normalize the raw bytes.
3. For the checked ENTRY only, use the authenticated compiler directly with
   the specified flags, computed marker, fresh `/Fo` output and this checkout's
   `runtime.c`. Do not add object-only, test, case or observation macros.
   Assemble the separate `src/chkstk.asm` contribution with the reviewed x64
   assembler (`ml64 /nologo /c /Fo<new-stack.obj> <source>`) or review an
   existing exact same-source, same-tool and same-flags artifact. Do not merge
   the stack contribution into ENTRY or substitute the ordinary merged FS.
4. Before approving any digest, independently inspect the actual AMD64 COFF
   definition owners, section flags, relocations and unresolved providers.
   Require exactly the selected ENTRY marker, the startup and seven checked
   hooks, and unresolved generated main and image; no instrumentation or
   ordinary scheduling providers. Check the stack labels and pair the
   ordinary Types, Sync and Log against their independent provenance. The
   Types marker follows its own raw six-file recipe
   (`build_support/windows_types.inputs`), not the ENTRY flags. Sync and Log
   use exact reviewed byte identities; there are no substitute markers.
5. Review the separate immutable input evidence before provisioning. Record
   the six independently accepted digests and verify the local copies
   against them. Never fill the approval file from the same directory being
   authenticated or copy a different checkout's pins. A digest is not a
   signature. A fresh assembler output may differ even when the instructions
   match; it does not inherit an older object's approval.

```text
/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_FS_ROOT_ENTRY_V1=1 /DWANG_FS_ROOT_INPUT_MARKER=
```

### What the local compiler reads

In the isolated checkout, under `crates/wang-aot`,
`build_support/checked_root_v1.sha256` is six lines of
`ROLE SPACE 64_HEX_DIGITS`, in the following order. LF or CRLF, optional final
newline, no BOM, padding, blank lines, comments, zero digests, repeated hashes
or paths. Hash raw bytes. These role names never select an arbitrary path.

| Role | Fixed file |
|---|---|
| entry-fs | assets/checked-root-v1/entry.obj |
| chkstk | assets/checked-root-v1/stack.obj |
| types | assets/runtime-types-x64-windows.obj |
| sync | assets/runtime-sync-x64-windows.obj |
| log | assets/runtime-log-x64-windows.obj |
| chkstk.asm | src/chkstk.asm |

The build script compares the files to the independent pins and embeds a
valid pairing at compiler build time. The selected linker rechecks those
same bytes and approved identities. The two dedicated objects do not enter
ordinary asset discovery. An absent, partial or mismatched set does not
change ordinary builds; explicit selection must fail closed. An application,
run directory, native cache or release package cannot override these files.

Build the local compiler in this disposable checkout only after review:
`cargo build --locked -p wang-cli --bin wang`. Use that exact local compiler
and a fresh destination with the documented
[`build-bin --no-plugins --checked-task-root` command](../../../docs/aot.md#显式受证任务入口windows-x64-msvc候选).
Removing files later does not remove the embedded package; build an
unprovisioned compiler separately when checking absence.

### Acceptance before claiming this source works with a local pair

Use two separately identified compiler builds of the same source and frozen
ordinary SDK. The first has no dedicated assets or approval file: a benign
ordinary no-plugins program should build and run normally, and an eligible
explicit request must fail with the missing-pair error and no new output or
cache. In the unprovisioned build, also submit the `checked_task_root/hooked`
fixture once: its entry is the ready source, but its manifest names a harmless
stdout marker hook in all three slots. The request must fail at the
`[build]` lifecycle diagnostic, not the asset diagnostic; no marker, object,
PE, pack or cache should appear. The second build has the independently
approved exact local pair. Link
only the fresh `ready` and `abort` checked source fixtures, then check their
80-byte role image, actual import/relocation closure, AMD64 Console PE and
fresh `wang.pack.json` with `win64-fs-entry-v1` and no incremental mode.
The two explicit cases must not fall back.

Run the new executables once each, no arguments and an empty directory, in
independent 15-second Windows Jobs that own the process before execution.
Always capture both complete streams, the actual result and final
active-process count. Ready must produce `42` plus LF, no stderr, exit 0.
Abort must preserve `wang: root interrupted` plus LF as its sole stderr
diagnostic and exit 1; the intended observation is `43` plus LF on stdout.
A racing `42` does not prove that intended observation, and must not be
retried to obtain it. Process status, timing, stdout or false Join alone do
not prove a parked frame, applied cancellation, task balance or internal
worker/service handle retirement. No other operating system, ordinary
runtime switch or packaged distribution is implied.
