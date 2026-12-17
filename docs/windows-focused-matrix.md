# Focused Windows matrix (not the Windows sign-off)

## Group the affected build before running cases

Use [the read-only Windows development planner](../scripts/plan-windows-dev-tests.ps1)
with exact baseline and candidate commits, or `-ChangedPath` for an advisory
draft. The existing `groups` still list the exact test intents. The
`build_targets` rollup lists each compatible Cargo package, target kind/name,
test profile, default/additional features and custody class once, with its exact
selectors underneath. For example, the two provisioned `git_update_ref` selectors
can share a single admitted no-run build of that integration target, but each
still needs its own case evidence. Provisioned and stock-linked cases do not
become ordinary matrix cases.

Keep one writer for the warm target, and reuse the same approved, held artifacts
only while their pins, runtime inputs and exact case commands and oracles still
match. This plan never authorizes a build, a launch, reuse of prior results or
skipping tests; `requires-review` still blocks automatic decisions. Preserve
the warm cache and receipts. Use owned scratch retirement below after each run;
do not make `clean-cache.ps1` a post-test step.

## Run the admitted focused matrix

After one approved Cargo no-run build, freeze its receipt, job and raw Cargo
streams, and the selected libtest executables, direct dependency files and
actual artifact events. Keep one Cargo writer for the actual target directory.
This reader takes that already measured bank, not a target directory or a new
build plan. It never calls Cargo, Git, a compiler, or a shell to run cases.

Prepare one externally approved, UTF-8 plan and its SHA-256. A minimal example
with placeholders (supply the actual candidate and evidence pins):

```json
{
  "schema": "wang-windows-focused-matrix/1",
  "source": "<40 lowercase hex>",
  "tree": "<40 lowercase hex>",
  "compile_bank": "C:\\Evidence\\frozen-build",
  "compile_sha256": "<64 uppercase hex>",
  "runtime_inputs": {},
  "cases": [
    {"id":"alpha","role":"wang_core","mode":"exact","selection":"one","names":["one"],"budget_ms":15000},
    {"id":"beta","role":"wang_aot","mode":"subgroup","selection":"leaf::","names":["leaf::a","leaf::b"],"budget_ms":25000}
  ]
}
```

Use independently approved fresh ordinary integration or libtest roles with
the actual per-role selector roster in the build receipt's selectors map.
Runtime fixtures read by the tests should be separately declared in
runtime_inputs (absolute local path → exact SHA-256). The runner holds those
inputs but is not an OS sandbox: select nonconflicting, local read-only test
cases, not code that may edit a shared checkout or use the network. It does not
admit stock-linked, ignored, tool-spawning, or custom argv cases. A subgroup
prefix chooses only the preapproved names; the actual Rust test binary receives
--exact and only those full names, never the prefix. Both names and exact pass
count are checked again from raw output after exit.

```powershell
.\scripts\verify-windows-focused-matrix.ps1 -Plan C:\Evidence\matrix.json `
    -PlanSha256 $approvedPlan -OutputDirectory C:\Evidence\matrix-run -Parallel 4
```

The command above checks pins only; add -Execute to run once. Use a fresh
private evidence output path, held exact runner/helper/module source, packaged
PowerShell 7.7/.NET 11 x64 and confirmed memory headroom. Choose 1–4 light
cases for each wave; heavyweight build/link/soak phases are not matrix cases
and remain separate under the local resource budget. Each wave stages distinct
empty working/temp/home directories, enrolls all roots suspended into separate
Jobs, and begins both raw pumps before resuming the whole wave. Case budgets
(10–45 s) are monotonic from wave admission and include pipe/Job completion.
Streams have separate 64 KiB limits. Normal acceptance requires the exact
held loaded image, root PID/birth, physical exit/EOFs, and natural zero
Job population. Do not use cumulative counts to infer children.

Read per-case original stdout/stderr bytes and receipt, and matrix.json for the
aggregate. The overlap field is a conservative observation of simultaneous
resumed live original roots, not additive duration or descendant count.
A bad case does not replay the other cases or hide first-attempt failure.
Carry prior passes only with independently proven unchanged frozen role,
declared runtime inputs and case command/oracle, never as newly executed
evidence. The matrix does not initiate a new full regression.


### Private scratch retirement

Each matrix case owns only its new private working/temp/home directory.
The controller registers the scope before creating it and tracks the normal
local directory's exact NTFS identity. On success, failure, timeout or an
interrupted preparation, it retires that literal directory if empty after
proving the case never attempted launch, or the Job is observed empty and
the returned root is reaped. A failed start that returns no process is not proof of zero births, even if its Job reports zero. Directory replacement, reparse points, unknown
leaves and unsettled processes are not swept. Unexpected residue is a
case failure, stops additional waves, and remains available for review. The opt-in stock case also
retains its one separately verified raw child witness at its existing path.

Per-case scratch.json reports disposition, observed logical bytes when
known, and whether the directory was removed. An empty directory is zero
logical payload bytes; retained unknown data is null, not zero or a measured
disk high-water mark. Ordinary cases must leave no writable fixtures here.
The runner is not a disk quota or filesystem sandbox: physical sample writers
need their own explicit pre-write limits and owned-file cleanup. The matrix
never removes compile banks, shared caches, or raw stdout/stderr/receipts.
Creation and initial handle acquisition assume a cooperating private output
root; this is not atomic authorization against a hostile host racing between
those operations. The final nonrecursive removal uses the same verified
filesystem object handle and does not follow a replaced pathname.

## Opt-in stock-bound case (plan schema 2)

A version-2 plan may add just the reviewed exact integration selector
'stock_matrix_zero_deadline_owns_exact_cli_before_execution' from role
'typed_source_deadline' with mode 'stock-exact'. Keep its full exact name
as the sole entry in names; it is never a prefix or shell command. Run
with an explicit '-HeavySlots 1' reservation (the coordinator accounts
for any concurrent compiler or other heavy group independently). Pure
version-1 plans still use the original exact/subgroup roles and charge no
stock slot. The stock mode does not admit previous deadline fixtures or
allow changing the child command.

The frozen ordinary receipt must contain the real normal, non-test Wang
artifact and the stock-bound integration role. The integration's direct
Cargo dependency file must give exactly the same CARGO_BIN_EXE_wang
absolute path. The launcher holds that **live bound path**, its frozen
copy, the original and frozen direct stock dependency files, and the
artifact events for the whole matrix. An optional build must not target
any of those live paths. No PATH search, alternate stock binary, arbitrary
child environment, or fallback is used.

The stock fixture starts one pinned CLI by the dedicated Windows
Job-at-creation path in isolated scratch. Its own inner kernel Job has an
active-process limit of one. Before resuming, the fixture checks the
original process handle for the expected loaded image, original PID,
creation time, and sole private Job membership. The receipt is written only
after actual exit, dual EOF, natural zero active members, and the expected
CLI bytes. The enclosing matrix also verifies its own harness Job and the
receipt's exact stock image and child lifetime. It never infers children
from Windows cumulative counts. Only one genuine stock execution is
authorized by this selector; a normal standalone test uses the same capped
path but does not publish a matrix receipt.

## Composite Cargo metadata for the in-process host libtest

Only the two reviewed exact hosted archive policy selectors may use the
logical 'wang_host' libtest role. Its real Cargo event still declares
'cdylib', 'staticlib', and 'rlib' for both target kinds and crate types.
Admission checks those raw arrays, test profile, the exact host manifest and
source paths, and the actual held direct dependency's own output row and
host policy source. It does not rewrite the event, admit a normal library
or a stock-linked role, or grant generic composite kinds to another crate.

The same bounded composite-target check admits only the exact pure
'ffi::sized_input_tests::sized_inputs_keep_legacy_empty_and_validate_representable_layout'
selector for the logical 'wang_embed' role. It binds the actual no-feature
Embed event to its own Cargo.toml, lib.rs and direct dependency row with
ffi.rs plus affected abi.rs and values.rs; ordinary Embed integration tests retain their normal test kind.
Neither exception admits other library crates, arbitrary selectors, or stock.
