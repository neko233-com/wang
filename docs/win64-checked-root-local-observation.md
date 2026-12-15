# Checked-root tool observation: local-only, not release approval

The source producer can check bytes, relocation semantics and a trusted
receipt. It cannot infer what the compiler read from the objects it emitted.
In particular, Microsoft's translation-unit dependency sideband is not an
exhaustive file-open report. An observed list of loaded modules is not one
either. No release runner is currently authorized to claim arbitrary
read-closure on a user's Windows computer.

## Safe fallback to review first

Keep the explicit checked Win64 Console/no-plugins selection local and
optional. Have a local operator approve exact compiler/assembler binaries,
ordered raw inputs and recipe, and use only fresh private stages. Observe
and validate the translation-unit dependencies as below. Keep even the
objects and any tool streams with absolute paths on that machine. Do not
upgrade a local receipt into a publishable manifest, put it into source
control, or upload a compiler image that embeds those objects. A separate
reviewer may still explicitly approve an exact **non-distributable** local
pair outside the observation runner, under the already reviewed source
checking and link-input role gates. No worker, app or assets are launched
or installed by this step. If the operator cannot review the objects and
recipe, the checked request remains unavailable; normal Wang builds are
unchanged.

Do not use global kernel file tracing, a system-wide debugger, a driver,
process-name cleanup, reads of arbitrary user paths, or a change to host
security settings to get a release proof. This runner never attaches a
debugger or reads process memory. It looks only at the loaded-module
metadata of the held process already proven to be a member of its own Job.
It does not pretend to observe every loaded module or any arbitrary file
read. This is a hard veto for distributing an asset pack, not a retry or a
warning label on one.

## What a watched local job can actually establish

A source-only standalone runner consumes two independently pinned, fresh
outputs of the optional producer's `prepare` phase and a separately reviewed
authority file. It checks the full raw role corpus, markers, actual tool
hashes, exact five jobs, and per-role include authority before starting
anything. Use two neutral roots with different absolute lengths, the same
relative `src/`, `raw/` and `tmp/` layouts, and different actual UTC start
times. One Cmdlet sets closed child environment. `CL`, `_CL_`, test
markers, developer environment overrides and implicit include paths do
not enter. Copies of the declared inputs are held read-only through both
individually bounded job groups.

Each C job's observation-only augmentation uses the pinned MSVC's
`/sourceDependencies` with a relative file in its own empty raw directory.
The structured dependency object, if in the exact reviewed schema, must
name the actual primary source and report precisely the expected normalized
set of local and reviewed SDK header paths. Rehash the raw pinned paths on
read-back. No module, PCH, import unit, unapproved path, unsupported field,
duplicate include, or schema drift is accepted. Do not print private path
values from compiler output. The assembler input is one pinned standalone
file; statically reject INCLUDE/INCLUDELIB or external declarations and
never make up an ML64 dependency sideband. The observation does not prove
that ML64 read no other files.

The production ENTRY marker still commits the **existing** semantic flag
recipe. For these local observations the added dependency-report switch is
carried separately in all invocations and measurements; no object from
this runner can serve as evidence that the production flags or resulting
bytes are unchanged. A future producer must first independently review
installed MSVC sideband behavior and freeze the complete approved flag
contract, updating the producer/consumer marker recipe if needed. No
inference about the installed compiler's sideband format is made by
writing this script. An unrecognized or absent sideband stops on its first
job.

The job wrapper checks the executable identity and actual suspended member,
then resumes only that held process. It samples its known module table
while it belongs to the Job, records approved role identities seen and
counts unmatched/unavailable observations **without reading unmatched
paths**. Root exit and both pipe EOFs precede any separately declared,
verified-only auxiliary teardown. No forced exit is a passing compiler
result. Only redacted path-free local observations and hashes of private
streams are recorded in the observation receipt. Raw compiler bytes and
dependency sidebands never leave private scratch; no candidate pack,
compiler trust digest manifest or release authorization is made.

## Gate still needed for distribution

1. Independently pin the portable compiler/assembler inputs, actual SDK
   and tool support modules, fixed producer code and raw corpus. Prove the
   installed tool emits the reviewed dependency sideband for the real
   selected commands; compare the full actual local and SDK header list to
   those exact locked bytes, not merely a declared input roster.
2. Require independently reviewed evidence covering other meaningful
   compiler/assembler reads, from an authorized per-process observer that
   cannot capture unrelated users **or** an approved isolated execution
   environment providing equivalent read confinement. Complete loader
   records alone are insufficient. If that environment does not exist,
   remain local-only. A self-produced JSON statement saying "closure
   verified" proves nothing.
3. Only after that evidence is real may a reviewer authorize the two
   independent neutral-path/time native builds and approve a separate
   canonicalization/candidate collection receipt. Require all five actual
   projected COFF byte sets to be deterministic and privacy-audited,
   against newly reviewed raw and retained ledgers. The existing private
   ready/abort PE evidence is a semantic reference, not portable reused
   output. Follow with a fresh paired explicit CLI/PE proof, including the
   original benign root failure, ordinary compatibility and no fallback.
   No default route, optional install or release signature is implied.

Neither this source assessment nor the earlier ten synthetic COFF tests
established actual include sidebands, real closure, reproducible native
artifacts, or new Windows program results.

## Standalone runner contract (source only)

The source runner is `scripts/watch-checked-root-assets-v1.ps1`. Its only
route requires `-LocalObservation -Reviewed <external review JSON>
-ReviewedSHA <its independently approved lowercase SHA-256>`. There is no
release switch, trust manifest writer, compiler provisioning path or
fallback. A future invocation also needs the suspended-process support
already exercised by the private Job template; it must reject older hosts
without that API rather than start and attach a live process.

The external review pins the runner's own bytes, exact producer recipe
bytes, exact separate stage A and B plan bytes, both raw-corpus markers, the
reviewed installed MSVC 1.2 dependency sideband schema, and actual allowed
per-role SDK include paths. The two stages and fresh private evidence
directory must be three distinct direct children of the explicitly
reviewed scratch scope. The two stages have different path lengths. Paths
in the recipe and in the two plans are operationally private and are not
part of a publishable receipt. The reviewer, not the runner, supplies and
approves this JSON. No authority envelope was created in this source step.

The ten observed jobs would be two groups of the existing five role
commands, with the observation-only MSVC dependency switch added to the
four C commands in each group. Each Job has a 60-second process bound,
bounded pipe close and owner-only cleanup. A nonzero, absent sideband,
unrecognized field, unknown allowed read, timeout, unverifiable owned
auxiliary or mismatch stops the group at once and preserves the private
streams/result. MSVC header paths must be in the reviewed installed VC
include or Windows Kits roots. The private Bank may contain paths in its
raw stdout/stderr, raw exception record or sidebands under the stage;
never distribute that Bank. The machine-readable final record is named
`local-observation-only.json` and carries
`releaseEligible=false`, `allToolReadsProved=false` and
`artifactCollectionAllowed=false`, independently of exit status. It is
deliberately not the format consumed by the portable candidate collector.
