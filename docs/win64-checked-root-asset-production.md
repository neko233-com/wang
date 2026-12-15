# Proposal: a portable producer for the optional Win64 checked task-root pack

Status: source-only candidate. No pack has been generated or authorized for
distribution. The public compiler at `44478bad92395b58303aa9c61d1cab11afc2f5e7`
does not yet carry the production checked-entry source. The private measured
compiler established that the explicit Win64 source path is viable; it did
not establish reproducible or publishable object inputs.

## 1. Packaging boundary

Keep the normal Win64 freestanding and Hosted recipes, their normal assets,
and the default CLI selection unchanged. Use an out-of-band, opt-in release
producer, tentatively `scripts/prepare-checked-root-assets.ps1`. It must not
run as a Cargo build script, discover or install itself from user projects,
write into the normal runtime asset directory, contain privileged flags, or
fall back to a raw object. The existing checked source eligibility, native
AMD64 Console target, no-plugins requirement and fail-closed selection hold.

The optional consumer directory should contain all five **dedicated** files:
`assets/checked-root-v1/{entry,stack,types,sync,log}.obj`. Do not transform or
replace the three ordinary Types/Sync/Log objects in place. The proposed
change to the private compiler is a fixed-path change to its optional pack
input table and its path assertions, not a fallback or broader ABI. Continue
binding the actual checkout's `src/chkstk.asm` bytes as the sixth role.
The six role names and ordering remain `entry-fs`, `chkstk`, `types`,
`sync`, `log`, `chkstk.asm`. Source markers and `win64-fs-entry-v1` are
unchanged. The producer recipe and its provenance format are independently
versioned because the build process, not the user program ABI, changes.

The current ignore glob for `assets/*.obj` does not cover the new
subdirectory. A later integration should add the exact optional asset path
(and local provisioning manifest path if it stays under `build_support`) to
the ignore rules, without weakening the explicit tracked ordinary FS
exception or blanket-ignoring build-support source. The signed or manually
reviewed release receipt is provisioned from the separate approved pack, not
staged by `git add -f`. The raw objects, raw build logs, private path names,
intermediate measurements and any compiled test CLI stay in scratch and are
never published. If shipping a compiler as well as a pack, inspect the
actual release image and ordinary embedded SDK too; an optional pack cleanup
does not sanitize independent bytes already embedded elsewhere.

## 2. Fixed source and compiler recipe

A reviewed invocation names one merged source tree, a newly created neutral
staging directory, and a particular trusted VS x64 toolset by path, version
and executable and subordinate-tool SHA-256. Do not find a replacement through
PATH or accept an alternate assembler silently. Use the installed MSVC x64
`cl` and `ml64` for the first proposed recipe. No deterministic `ml64`
switch or alternate LLVM tool is assumed. Clear compile input overrides
such as `CL`, `_CL_`, free-form include or library paths, and unrelated Wang
or test selectors. Export only the required Windows environment and known
SDK dependencies. Keep process bounds and first errors in an internal receipt;
no public report needs physical machine paths or those raw tool streams.

Materialize a clean narrow input projection under a relative `src/` and
neutral `out/`. Preserve leaf names, relative directories and all raw bytes
including line endings; reject junctions, path aliases, unapproved transitive
includes and retained absolute paths. Invoke relative arguments such as
`src/runtime.c`, `/Foout/entry.obj`, `src/chkstk.asm` and
`/Foout/stack.obj` using pinned absolute executable identities, not a
shell or cwd search. Names are neutral even if MSVC records absolute paths
in debug metadata. Use the same relative topology in both reproductions.
Lock or safely snapshot file identity before any read, recheck raw hashes
and actual include sets on read-back, and do not normalize CRLF to make a
marker match.

| Output role | Inputs and exact flag family |
|---|---|
| ENTRY | Existing 18-file selected freestanding C corpus. Same `/nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c /DWANG_FS_ROOT_ENTRY_V1=1`, then `/DWANG_FS_ROOT_INPUT_MARKER=<computed marker>`. Hash the existing length-framed marker prefix, flag recipe and raw labels/bytes in their specified order. |
| Stack | One raw `chkstk.asm`; x64 `ml64 /nologo /c` and a fixed relative output basename. Keep it a separate object, do not use the ordinary merge-into-FS path. |
| Types | Existing six raw files from `build_support/windows_types.inputs` in order, existing Types source-marker algorithm, ordinary freestanding C flags plus its marker definition. |
| Sync | Pin the actual `sync_runtime.c` closure and SDK/tool identity with the existing freestanding C flags and `/std:c11 /experimental:c11atomics`. No invented source marker. |
| Log | Pin the actual `log_runtime.c` closure and SDK/tool identity with the existing freestanding C flags. No invented source marker. |

The tool may emit new file bytes only in the intended staging area. A
different raw source marker, unknown compiler metadata profile, failed role
check, read-back mismatch, or unsupported tool halts the producer. It does
not yield a trusted receipt or a valid partial pack.

## 3. Candidate COFF metadata profile

Read-only inspection of the measured AMD64 MSVC objects showed an absolute
output path in exactly one `.debug$S` contribution in **each** of ENTRY,
stack, Types, Sync, and Log. ASCII and both UTF-16 alignments were examined
for known path witnesses. No such witness appeared in the remainder of the
scanned sections or symbol/string table. The observed stack objects had the
same 35 bytes in `.text$mn` but differed in header timestamp and in the
length and content of `.debug$S`. The four C objects additionally had
`.chks64` sections of eight bytes per original section, with no
relocations. Each discard candidate had only its own static section symbol
plus a single length-bearing section auxiliary record; no retained
relocation or COMDAT association pointed at it. This is evidence about the
measured dialect, not permission to accept every COFF input or a complete
secret audit. The present tracked ordinary FS left these contributions
empty, but that does not authorize using the ordinary merger for this lane.

The narrow structural canonicalizer, tentatively
`scripts/checked_root_coff.py`, is a **pre-digest** transformation for the
specified ordinary AMD64 relocatable COFF dialect and this self-linker only.
An optional producer must be able to abstain from distributing objects. Its
failure must not trigger reinterpretation by a generic stripper.

1. Parse and bound the file header, section headers, raw ranges, relocation
   tables, symbols including auxiliary records, and the COFF string table.
   Reject BigObj, archives, overlapping or overflowing ranges, unknown
   auxiliary/section profiles, unsupported line-number tables or extended
   relocation encodings, unexpected extra bytes, bad string indices and
   known code-bearing alternate sections. Validate unused input padding
   before omitting it. Do not accept unknown debug spellings by prefix.
2. Admit only the exact `.debug$S` and profile-checked `.chks64` metadata
   footprint. Both are unselected by the current Wang self-linker's
   `map_section`. Require a known discard-only/non-executable flag shape,
   expected section definition and zero line/relocation counts. Require no
   incoming target from **any** retained relocation, no dependency or
   COMDAT association in either direction, and no second label/export or
   auxiliary record carrying index or file-offset semantics into them.
   Check all indices and all known forms, not just relocation text names;
   ambiguous metadata or an unaccounted pointer blocks the object. Check
   that the link does not use the checksum-data format. Never discard a
   directive, unwind entry, a retained checksum/association record, or a
   section merely due to a name heuristic.
3. Emit a fresh object, not an in-place patch. Set only the known external
   COFF file-header timestamp to zero. Retain section and symbol order,
   section numbers and symbol indices, including the two known empty
   placeholder sections and their symbol records. Zero the removed metadata
   sections' physical storage/count fields and only the owned metadata
   section auxiliary length/count/checksum fields. Preserve other header
   fields, all associations and their aux fields, and the entire symbol
   and string data otherwise. Use deterministic alignment/padding; rebuild
   only file offsets for retained section data, relocation tables and the
   unchanged-index symbol table. Keep uninitialized data size, flags and
   absent backing data intact. Preserve exact raw bytes and relocation
   order/type/target of **all** retained sections, even `.drectve` or an
   unreferenced section. A semantic path found in code, preserved debug
   records, directives or symbols is a rejection, not a string to erase.
4. Independently reparse the result and compare a projected before/after
   ledger: machine/characteristics, section IDs, flags, sizes, bytes and
   relocations, unwind, symbol record/aux identity, COMDAT graph, imports and
   marker/required-symbol owners must match. Permit only the certified
   metadata deletions, cleared timestamp, zero padding and repositioned
   file offsets. Confirm idempotence, actual strong `mainCRTStartup` and
   seven checked hooks with generated `main`/image still undefined in
   ENTRY, exact stack labels, Types marker, and correct Sync/Log ownership
   with no private validation symbols. Retain `.drectve` verbatim even
   though this linker ignores it. This is not an MSVC linker or generic
   binary correspondence claim.
5. Run a static privacy review over the **whole final bytes**, including
   header, all preserved sections and padding, relocation and string
   tables, aux/debug records and trailing bytes. Extract ASCII and both
   alignments of UTF-16 strings. Detect drive/UNC, checkout, temp and user
   paths and likely credentials or private identifiers without printing
   their values. Review both automated findings and the retained strings
   against the approved sources. Do not deploy a regular expression
   replacement or consider a clean scan proof that an unknown secret
   cannot exist. Scan every file actually distributed, particularly any
   compiler into which the pack or other SDK assets were embedded.

If the standalone transform cannot prove every precondition, prefer
**local-only opt-in**. A user builds the exact allowed object set on their
machine with the reviewed flags, inspects it locally, and explicitly
provisions a separate approved pack for their own compiler build. Raw
objects and compilers made from them are not distributed; no raw local
receipt is silently promoted to a release approval. If even local review
or provisioning is unavailable, the checked request remains unavailable
and the ordinary compiler is unchanged.

## 4. Independent reproducibility and authority

After source review, compare two independent bounded builds of the same
profile at different times and under two fresh distinct neutral staging
roots (different absolute path lengths, same relative inputs and outputs).
Verify actual tool binaries, raw path-independent recipe and source closure,
both raw-to-canonical retained ledgers, privacy results and **all five
canonical SHA-256 values byte-for-byte** across the pair. The Stack and C
raw-object sameness are not acceptance conditions. If any code or retained
metadata differs, do not match the results by changing the parser's ignore
set. Require the actual private matched-image evidence as a semantic
reference, not authorization to run or redistribute an old binary. The
fresh approved canonical pack must also pass a later real explicit ready
and benign root-error CLI link and run plus a baseline ordinary control
(and a targeted missing/wrong-pack refusal), independently inspecting
actual COFF roles, new PE identity and observable output, with no defaults
changed. Nothing here proves internal task completion semantics.

Only a separate trusted reviewer may approve the exact purified objects.
The producer emits candidate measurements (tree, raw commit/file hashes,
compiler recipe and actual invocation identity, canonicalizer version,
per-role semantic evidence and digests) without writing a compiler trust
manifest. After both clean reproductions a release approver provides a
versioned receipt and authorizes the six exact digest lines. If signed
release distribution is desired, the publisher's detached signature covers
the versioned receipt and binds the six-line text; verification uses an
externally pinned publisher key, not a key or rules downloaded from the
same untrusted bundle. A consumer verifies both trusted approval and the
correct copied bytes before provisioning; the compiler continues embedding
and rechecking the approved role pins. Never issue a manifest by hashing
whatever the compiler found in its own assets directory. Assembly source
identity, reproducibility and approval are separate requirements.

## 5. Merge boundaries

The future smallest source integration is a private replay of the verified
explicit checker/linker/runtime on a reviewed public pin. Preserve both
trusted preview and checked dispatch in `wang-cli/src/main.rs`, and the
current shared CFG, packed locals and Result live-owner behavior in
`wang-aot/src/lib.rs`. The C raw recipe files were not changed by those
adjacent public changes at the pinned base; verify the assembled tree's
actual source bytes again. Put optional path changes and ignore rules in
their own reviewed commit with the producer. No generated objects, private
manifest, source maps containing internal paths, SDK install, release
signature or default activation belongs in the source-only merge.

## Source implementation and deferred gate

The detached implementation adds `scripts/checked_root_coff_v1.py`,
`scripts/prepare_checked_root_assets_v1.py` and the synthetic
`scripts/test_checked_root_coff_v1.py`. None is used by Cargo or the
existing runtime build. The producer is report/staging code, not a raw
compiler process runner, signature verifier, publisher or installer. This
separation ensures that the Python module cannot implicitly execute a tool
or install a trust input. It uses standard-library Python 3.12+ on Windows
for the producer CLI. The pure synthetic parser assertions require no
Windows process.

Three explicit commands are designed for a later reviewed run:

- `prepare --source <checkout>/crates/wang-aot/src --stage <fresh-stage>
  --recipe <reviewed-json> --approved-recipe-sha <external-pin>` copies only
  the exact raw corpus outside the checkout, writes a neutral relative
  runner plan and does not issue approval.
- A separately reviewed BeforeExecution Job runner uses only the plan's
  pinned absolute CL/ML64, relative argv and closed child environment, one
  independently tracked process per five roles. It records actual source
  and toolchain reads, exact include list, complete redirected stream EOFs,
  root rc0, deadline, unique PID and final Job active-zero. For CL alone,
  a separately proven, exact owned VCTIP auxiliary after actual root rc0
  and both EOFs may be reaped as such; do not report it as natural.
  The future runner must capture actual include/read provenance (or decline
  the run); a claimed source list in JSON is not an observation.
- `collect --stage <measured-stage> --candidate <fresh-sibling>
  --recipe <reviewed-json> --approved-recipe-sha <external-pin>
  --runner-receipt-sha <separately-pinned-runner-receipt>` checks the Job
  facts, raw corpus, build recipe, raw output identities and semantic
  projection. It emits exactly five dedicated canonical files and an
  informational `candidate.json`; the candidate contains no physical
  source or tool paths and is not a compiler trust file.
- `compare --first <candidate-A> --second <candidate-B>
  --comparison <new-sibling>/comparison.json --recipe <reviewed-json>
  --approved-recipe-sha <external-pin>` requires independent recorded stages,
  actual distinct timestamps and equal canonical bytes, reparses all five
  from both, and rechecks the retained ledgers and static privacy. It
  records a reproducibility candidate, never an approved manifest.

The reviewed recipe binds both producer script bytes, 18 ENTRY sources,
six Types sources, Sync/Log inputs and raw assembly, pinned tool and
support-DLL hashes, exact per-role system-input inventory and SDK search
directories. The execution receipt must bind that regenerated plan, record
the actual closed child environment and input reads, and be pinned
externally before collection. The current consumer keeps its trust decision
outside this pipeline. In particular, no builtin signer, release manifest,
`.gitignore` policy change or assets installation is included in this step.

First future gate, in order and only with approval:

1. Pure parser/source recipe tests
   (`python -B -m unittest discover -s scripts -p test_checked_root_coff_v1.py`).
   Require byte-equivalent retained directive, BSS, unwind and COMDAT
   semantics and reject real structural mismatch in the synthetic tests.
2. Two fresh neutral staging roots with different absolute lengths and
   separate times, the same relative filenames and one approved identical
   recipe. Run four CL jobs and one ML64 job per stage (60-second cap per
   job; no linking), compare the witnessed raw closures and the actual five
   paired canonical byte images. Require exact object/evidence identity
   and no path or secret audit finding. If strict parsing rejects a real
   compiler profile, stop rather than adjust an ignore list under the gate.
3. On an independently authorized and freshly provisioned canonical pack,
   one new offline Windows x64 CLI build and fresh true ready/abort
   `wang build-bin <isolated-source> --no-plugins --checked-task-root -o <fresh>`
   links. Parse generated roles, PE Console/binary identity and pack
   evidence; run each new PE once under its own bounded Job. Expect
   `42\n` / stderr empty / rc0, and separately `43\n` / one
   `wang: root interrupted\n` / rc1. Keep a different first observation
   and do not adjust timing for a repeat. Add only separately approved
   ordinary/missing-pack controls; do not use a previously measured raw
   binary as proof. The measured raw pair is a semantic reference only.
   Complete output and owned Job exit are not internal park, cancellation
   or physical Wait/Close receipts.

This source step has not run Python, the synthetic tests, native compilers,
linkers, or any program. Determinism, portable package eligibility, the
trusted runner's include/read capture, and the future compiler path remain
unverified. If an operator cannot meet those gates, keep the opt-in local
or unavailable rather than distributing objects with unproved semantics.
