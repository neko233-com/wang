# Windows MSI rollback evidence intake (passive)

This module checks the internal consistency of a small set of **raw, separately
authenticated disposable-guest evidence**. It does not collect or attest evidence,
start Windows Installer, read the registry on the current machine, manage guests,
or pass Windows release acceptance. No representative real Windows Installer log
has qualified the admitted transcript profile yet. A synthetic green test is
not evidence of an installation or of rollback.

## Where the trust starts

The eventual operator must establish a disposable Windows x64 guest and an
approval boundary distinct from the payload and from the candidate's installer.
Collect from the guest using separately trusted tools. Freeze the original
guest identity, the three actual packages, package inspection/journal and raw
outputs, then approve the exact manifest digest **out of band**. Do not derive
the approved digest by simply hashing whatever bundle a caller supplied.
Before approval, audit that the manifest package and guest pins reflect the
authenticated originals and that the raw files really came from this one run.
The passive reader checks byte digests; it does not verify signer identity,
guest provenance, completeness of arbitrary transcripts or actual machine state.
Run it only against a locally staged, private, non-reparse directory whose
namespace is already controlled; it is not an untrusted filesystem sandbox.

Use three separate package roles, with independently verified product codes and
whole-package hashes: historical baseline, exact release candidate, and a private
fault-only sibling of the candidate that is never shipped. The test sibling
must use the same version and byte-identical Wang executable and Host payload
as the release candidate. Verify its test-only CustomAction and separate
ProductCode before launch in a later authorized guest; no transform or sibling
is constructed by this module. The release receipt must continue to name the
unmodified candidate, not the test sibling.

## Read-only package-table exporter

For each of the three already independently approved MSI files, the Windows
PowerShell 7.4+ exporter 'scripts/export-windows-msi-tables.ps1' takes the
explicit 'baseline', 'candidate', or 'fault' role, a local '.msi' path, and its
externally approved whole-package SHA-256. Use a fresh PowerShell process and a
private fixed-volume directory under operator control for each package.

The exporter locks and hashes ordinary local package bytes before opening the
database with System32 'MsiOpenDatabaseW' in read-only mode. It queries only
allowlisted property, sequence, table-presence, and reserved fault rows. A
missing CustomAction table is distinguished from a failed query; NULL Source
is observed via the actual record null flag. It never creates an install
session, invokes a custom action, writes an MSI, reads registration, or
queries Win32_Product. On any refusal it emits no report.

For example, in a fresh PowerShell process:

```powershell
$report = & .\scripts\export-windows-msi-tables.ps1 `
    -Package C:\WangEvidence\candidate.msi -Role candidate -ApprovedPackageSha256 $approvedCandidate
if (!$? -or [string]::IsNullOrWhiteSpace($report)) { throw 'No MSI table report' }
$out = [IO.File]::Open('C:\WangEvidence\candidate.tables.json', 'CreateNew', 'Write', 'None')
try { $out.Write([Text.UTF8Encoding]::new($false, $true).GetBytes($report)) }
finally { $out.Dispose() }
```

Repeat with the matching baseline and fault roles and independent package
pins. This exports the one package report only; it checks neither which
products are installed nor actual CAB payload bytes, guest provenance, service
rollback, or authenticity of an approval. It does not create a fault package or
fill any snapshot/log. Do not give the passive bundle reader these exports
as a substitute for the other guest evidence.

## Required byte inputs

Call the Python function 'validate_msi_rollback_bundle(absolute_local_path,
approved_manifest_sha256)' with the out-of-band uppercase SHA-256. It returns
no acceptance token; it raises 'EvidenceError' for missing, unreadable,
unsupported, unauthenticated-by-pin or inconsistent bytes. There is no CLI.

- 'manifest.json' has schema 'wang-msi-guest-rollback/1', a canonical GUID
  'guest_run', three 'release_packages' role entries ('baseline', 'candidate',
  'fault'), and 'sha256' entries for all six files below. The role entries
  bind package 'sha256', canonical 'product', normalized MSI 'version',
  'wang_exe_sha256', and 'wang_host_sha256'. All byte digests are uppercase.
- 'baseline.tables.json', 'candidate.tables.json', and 'fault.tables.json' are
  the narrow exports of **actual built MSI** property and table rows, not
  generated from WiX source or from the desired result. 'package_sha256',
  'product', 'version', and 'upgrade_code' bind the role and table source.
  'execution' maps exact action names to their InstallExecuteSequence integers:
  InstallInitialize, RemoveExistingProducts, InstallFinalize, and only for the
  fault role WangAcceptanceRollbackFault, in that transaction order.
  'fault_action' is null in release roles (meaning a real query found no such
  CustomAction row), or the actual 'action', 'type', nullable 'source', and
  'target' row in the fault package. The admitted test fault is Type 19, null
  Source, exact message WANG_ACCEPTANCE_ROLLBACK_FAULT. Reject bad values,
  unknown members, duplicate JSON keys or aliased package roles.
- 'before.json' and 'after.json' are independently collected state snapshots
  from the same guest/run, before the replacement and after service-side
  completion/failure, not a single copied postcondition. Each includes
  'guest_run', 'stage', full machine 'machine_path', 'registered' (all three
  ProductCodes queried in per-machine Windows Installer context), 'exe_path',
  'exe_sha256', 'host_path', 'host_sha256', 'version', and 'resolved_exe'
  from a fresh shell with the observed machine PATH. The fixed release layout
  is C:\Languages\wang. Require baseline registration and actual baseline
  executable and Host hashes restored, both candidate codes absent, same
  version and Shell resolution, and the original full machine PATH unchanged
  with just one Wang entry. An "old file exists" boolean is not enough.
- 'fault-msi.log' is the unedited verbose Windows Installer log for the
  fault-only attempt, in strict UTF-8/ASCII or BOM-marked UTF-16LE. The first
  admitted profile requires unique ordered completed InstallInitialize and
  RemoveExistingProducts, the exact fault start/detail/failure, an observed
  server rollback script header with ScriptType=2, the exact server-side
  fault ProductCode, and a final server error 1603. The log is bounded and
  other or ambiguous profiles fail closed. The patterns are an initial narrow
  format contract; use a real approved witness before extending or accepting
  another envelope. Do not edit, interpolate or translate a capture to make
  it match.

JSON exports are bounded UTF-8 without a BOM. This intake does not treat a
client 'msiexec.exe' PID, exit status, EOF, or empty Job as Windows Installer
service completion: SCM-owned transaction work can run outside the client Job.
An eventually owned launcher may contain the client and record natural termination
plus real dual EOF, but needs the independent service transcript and post-state
observations above. If a controller times out or forces cleanup, classify that
attempt as non-authoritative and discard/revert the disposable guest; never
stop a current machine-wide installer service to try to make the receipt green.

This particular transcript is not evidence for normal installation, upgrade,
downgrade, uninstall, signatures, power-loss/reboot atomicity, or production
stability. Those acceptance items remain separate and unexecuted.
