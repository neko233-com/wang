# Produce local checked ENTRY objects (Windows x64 MSVC)

This is an explicit developer tool for the optional checked task-root
compiler. It does not produce a Wang compiler or executable, grant an
approval, write to the checkout, overwrite SDK objects, or install
anything. The ordinary build and stock distribution do not run this tool.

## Review before compiling

Use Windows x64 with PowerShell 7.4 or later and an existing Visual Studio
x64-native MSVC tool directory (its path ends in Hostx64\x64). Use an
isolated checkout and a private local output parent. Do not use a remote
share, a linked directory, a shared output, or a directory containing user
files. The exact Windows process primitives must support creation inside a
new Job; when they do not, the producer fails before running the compiler.
No developer shell activation, shell or Git hooks, downloading, or tool
auto-detection is used.

An independent reviewer records the chosen Git commit and tree, the
launcher SHA, and the raw SHA-256 of each file named in the launcher
(entryFiles plus chkstk.asm), based on that reviewed checkout. Also review
the actual installed x64 tools, tool directory and source/include closure.
The launcher treats commit/tree as **review labels**, not its own Git
attestation. It checks every named byte and the launcher itself against
the review. Do not convert line endings; each raw mismatch fails.

Prepare a private UTF-8 JSON review:

- format: the literal wang-checked-entry-local-review/1.
- reviewedCommit and reviewedTree: lowercase 40-digit Git identities.
- launcherSha256: lowercase SHA-256 of this exact launcher.
- sourceSha256: a mapping from the exact 19 slash-separated source names
  in the launcher to lowercase, nonzero 64-hex SHA-256 values. The root for
  these names is crates/wang-aot/src.
- tools: entries named cl.exe, ml64.exe, c1.dll and c2.dll. Each entry has
  path (canonical absolute local path), sha256 (same raw digest format)
  and version (the exact Windows FileVersion string). All entries must
  be from one Hostx64\x64 directory. Add vctip.exe in the same format only
  if the reviewer also authorizes control of that exact build helper.

Read the selected hashes, tool version and approved closure from the
independently chosen inputs, not from a previous producer result or a
mutable staging directory. For example, Get-FileHash with -Algorithm
SHA256 reads a raw file; Get-Item with -LiteralPath exposes
VersionInfo.FileVersion. The independently supplied SHA-256 of the entire
review JSON is also required. These are hash pins, not signatures or
proof of every DLL, header, or environment value the tools read.

Run with three explicit paths/pins (shown as variables already determined
by the reviewer):

    pwsh -NoProfile -File scripts/build-checked-root-entry.ps1 -ReviewFile $Review -ReviewSha256 $ReviewedSha -OutputDirectory $FreshOutput

The producer holds single-link inputs and tools read-only, stages only
the 19 reviewed source files under src with fixed relative C and
assembler paths, and compiles sequentially. The selected C flags
(including /Brepro) and the length-framed 18-input marker are identical to
the checked Rust asset verifier. The marker prefix, the complete flags
field through the equals sign, and each name and raw file are framed
separately with a little-endian u64 byte count.

- C: cl.exe /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC
  /DWANG_FREESTANDING /c /DWANG_FS_ROOT_ENTRY_V1=1
  /DWANG_FS_ROOT_INPUT_MARKER=<marker> /Foentry.obj src\runtime.c
- ASM: ml64.exe /nologo /c /Fostack.obj src\chkstk.asm

Each tool starts suspended and must be the sole initial member of its
fresh Job before execution. The producer does not wait indefinitely.
It only allows the independently pinned VCTIP file to be stopped after
successful C compiler exit and proof that it is the exact remaining
process in that Job. That outcome is recorded separately from natural
Job exit. An unknown lingering process fails the trial; cleanup is
limited to the owned Job. There is no retry or alternate compiler.

## Review after compiling

A successful trial creates entry.obj, stack.obj and
unapproved-result.json. It checks the standard AMD64 COFF envelope,
unique selected marker/role definitions, generated unresolved ENTRY
anchors, and the standalone stack labels; this is not the checked
linker's complete provider/relocation audit. A failed trial may contain
partial objects. Do not reuse the directory or approve a failed trial.
The copied sources, objects, and direct tool stdout/stderr files are
private and may include local paths. The result contains no machine
paths or raw output, and is explicitly not an approval.

Create or independently obtain the ordinary Types, Sync and Log objects.
The ordinary runtime build script can build them in a **separate,
disposable standard SDK checkout**; it is not this producer and can
replace that checkout's standard outputs. It must never be used to
replace a live SDK just to provision this optional pair.

An independent review must then check all six exact role inputs using
the [manual local approval procedure](release-inputs.md). Only that
reviewer can author the separate six-line local approval. The producer
does not install the pair, generate its approval file, enable it by
default, or change the project-supplied inputs. Once independently
approved, use an isolated paired checkout and rebuild that local Wang
compiler. The resulting compiler embeds the raw objects and is also
local-only.

## Reproducibility and distribution boundary

The selected C flags include the repository's /Brepro setting; the
standalone ML64 recipe has no established reproducible raw-COFF mode in
this repository. Standard assembler output may include a COFF timestamp,
CodeView metadata such as .debug$S, and .chks64. Fixed relative argv,
stable filenames, raw source pins, and no user-path strings in the JSON
do not prove deterministic object bytes or absence of private data in
the retained tables. No timestamp, CodeView, directive, relocation,
symbol or other COFF bytes are stripped or rewritten.

Before any future reproducibility claim, separately authorize two clean
trials with different neutral absolute staging roots and different
start times, pinned to independently reviewed identical source and
tool inputs. Observe and compare the complete raw ENTRY/stack digests
and their code/relocation/definition identities. A mismatch is a
reproducibility failure, even if both local objects link, and must not
be normalized away. Exact bytes across two trials would still not be
release approval: tool/SDK read provenance, retained-table privacy,
linked import/retention proof and approval/distribution decisions remain
separate. This change adds no supported distributable asset pack.

## Read-only COFF audit (optional)

After separate approval, build the cargo example checked-entry-coff-audit
from package wang-aot with feature local-coff-audit. It is not built for
the ordinary default feature set. Invoke that locally identified example
executable with exactly two arguments: the fresh producer trial directory
(an ASCII, absolute fixed-drive path) and the independently frozen
lowercase SHA-256 of that trial's unapproved-result.json. This command
does not produce, modify, approve, provision, link or execute any COFF.

The reader opens only the exact receipt and the two fixed role files. It
holds directory component handles against replacement, refuses reparse
points, and requires distinct normal single-link file identities, exact
bounded sizes and receipt digests. It does not accept an object filename
or a second interpretation from the working directory.

There is one JSON result, wang-unapproved-coff-audit/1. It contains only
fixed role/category names, numbers and digests. The structural report
uses the existing COFF reader and bounded independent range checks to
identify the actual standard AMD64 objects, raw timestamps, sections,
selected roles, symbol/COMDAT identities and real relocation targets.
The functional comparison digest includes linker directives and does
not replace the raw object digest or a linker's actual live closure.

The metadata reader follows bounded C13 string-table and checksum
filename references, known object-name, environment and compiler label
records, and COFF file auxiliaries. Other known opaque metadata and
unrecognized path-capable records stay indeterminate. A supplementary
raw scan only flags possible indicators; it cannot certify absence.
No raw paths, symbol names from untrusted tables, metadata text or
absolute directories are printed, including on refusal.

Exit 2 means the read was refused or failed; exit 3 means bounded
structural readback with a possible path or indeterminate privacy data.
Exit 0 means only bounded readback with no positive or unknown result
in the inspected categories. Every case has privacy_cleared=false and
release_eligible=false. Do not treat any return code as an authorization.
Neither matching structural digests nor a raw-string miss imply
reproducibility or metadata privacy. Compare complete raw hashes
from two independently identified trials, not two reads of one file.

The example has only synthetic source fixtures for a small structural
COFF/report, known-path redaction, unknown or malformed metadata and
receipt binding. No trial artifacts or generated assets are checked in.

## Measured synthetic check

On Windows x64 MSVC, one scoped Cargo command on the exact source
3dc125aa34007d79c7bf5a5d00a5034f1d40416f ran only the example's
seven synthetic tests, with all seven passing and none filtered:

    cargo test --locked --offline -j2 -p wang-aot --no-default-features --features local-coff-audit --example checked-entry-coff-audit --message-format=json-render-diagnostics -- --test-threads=1

The actual Cargo artifact and dependency file identified the test
harness and the three audited example sources. A single Windows Job
held the initial process before execution. The command exited 0 after
90.455 seconds, both captured streams reached EOF and the Job drained
naturally to zero active processes. There was no forced cleanup,
second launch, or separate execution of the built harness.

The test inputs were constructed in memory; the fixtures did not open
a real producer trial or call the Windows trial-path reader. The
ordinary tracked runtime remained unchanged, no optional pair was
provisioned, and the local producer was not invoked. These checks cover
the synthetic report and refusal behavior only. They do not measure
real COFF of either neutral-directory trial, privacy clearance, whole
toolchain reads, reproducibility or any distributed use.

## Measured neutral-directory readback

The repaired local producer completed two independently staged trials on
Windows x64 MSVC. Both used the same reviewed source and tool identities,
but distinct neutral staging roots and start times. Both raw role digests
changed, despite matching object sizes and section-header tables.

The non-test example built from source
3dc125aa34007d79c7bf5a5d00a5034f1d40416f was identified separately from
the synthetic test harness. A first freeze stopped on unaccounted Cargo
hardlinks. Read-only file-identity checks later proved exactly two names
for that one output within the private build target. Its separate
single-link copy and real compiler dependency record were verified before
use; Cargo was not rerun. The frozen executable SHA-256 was
`F3E6BAE9CD455D60AD3D702736CBE5FF93422B54C6B53BE97117927DB8E7C9AD`.

Each trial then had one read-only audit in a separately enrolled 15-second
Job. A exited naturally with status 3 in 222 ms; B did so in 113 ms. Both
produced a single validated redacted JSON record of 324,744 bytes, no
stderr, and EOF on both streams. Each Job drained to zero active
processes without a forced stop. The audits did not change or execute the
producer objects or create approval or provisioning state.

| Role | Differing section contents in the report | What stayed equal in the bounded comparison |
| --- | --- | --- |
| ENTRY | One CodeView-symbol section and one compiler-metadata section | 1,179 section shapes, 4,490 relocation records as projected, ordered symbol and functional projections |
| Stack | One CodeView-symbol section | Three section shapes, zero relocations, ordered symbol and functional projections |

The reported COFF header timestamps also differed for both roles. The
raw changes are **not only timestamps**. Matching projections do not
prove full link or semantic equivalence and do not explain all changed
bytes.

Both roles in both trials had a path indicator in a CodeView object-name
record and the supplementary ASCII scan. Each role reported one CodeView
contribution and zero decoded filename references; that zero does not
clear the object-name finding. ENTRY also remained indeterminate for
opaque compiler metadata, an unclassified section, and unparsed linker
directives. No metadata strings or input locations are retained here.

The two redacted report SHA-256 values are
`2C5E9B95A62AC1550AB456153F874B5CC94CE725196451A1FDBAADA08C442A58` and
`8FA25D00BACE13F90B3270EEC0800D3EBF60D6D63CB4C0CABCACBA43BD46A4B8`.
The comparison receipt SHA-256 is
`3B9CC40917D380DE2A2E844DFA8327F7F1A102C171CC014C576E6C83B1959280`.
These measurements support local diagnosis only. The recipe failed to
reproduce either role byte-for-byte. Neither trial is cleared for
privacy or distribution. The ordinary toolchain and runtime remain
unchanged.