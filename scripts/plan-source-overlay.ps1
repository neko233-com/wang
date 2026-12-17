#requires -Version 7.5
<#
.SYNOPSIS
Check reported source-overlay coordinates without opening Git or any files.
.EXAMPLE
./scripts/plan-source-overlay.ps1 -Evidence $heldBytes -EvidenceSha256 $independentPin -Json
.NOTES
The owner must obtain the raw evidence and its pin independently. The pin
binds the supplied bytes, not their provenance or authority to compose/push.
Only a strict UTF-8 JSON array is accepted:
  ["wang-source-overlay-evidence/1", "sha1" or "sha256",
   [base_commit, base_tree, raw_base_inventory],
   [[donor_commit, donor_tree, [reported_parents...], raw_donor_diff], ...],
   raw_object_types]
The inventory uses recursive ls-tree -r -t --full-tree -z rows. A donor must
report a single Base parent and raw diff-tree --raw -z rows against Base.
The object-type evidence reports one exact "oid commit|tree|blob" line for
each base/donor commit and root tree plus each changed old/new blob; no extras. The script cannot independently
prove that the commits, trees, parent lists, rows or local blobs are real or
complete. It never reads a file, starts a tool, or emits an execution command.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][byte[]]$Evidence,
    [Parameter(Mandatory)][string]$EvidenceSha256,
    [switch]$Json
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
if ($Evidence.Length -lt 1 -or $Evidence.Length -gt 4194304 -or
    $EvidenceSha256 -cnotmatch '\A[0-9a-f]{64}\z') {
    throw 'Expected bounded evidence bytes and an exact lowercase SHA256 pin.'
}
# Hash and parse the same owned snapshot even if the caller changes its array.
$bytes = [byte[]]$Evidence.Clone()
$actualPin = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($bytes)).ToLowerInvariant()
if ($actualPin -cne $EvidenceSha256) { throw 'The supplied evidence does not match its expected pin.' }
$source = [Text.UTF8Encoding]::new($false, $true).GetString($bytes)
$inputRows = ConvertFrom-Json -InputObject $source -Depth 8 -NoEnumerate -DateKind String
if ($inputRows -isnot [object[]] -or $inputRows.Length -ne 5 -or
    $inputRows[0] -isnot [string] -or $inputRows[0] -cne 'wang-source-overlay-evidence/1' -or
    $inputRows[1] -isnot [string] -or
    $inputRows[2] -isnot [object[]] -or $inputRows[2].Length -ne 3 -or
    $inputRows[3] -isnot [object[]] -or $inputRows[3].Length -lt 1 -or $inputRows[3].Length -gt 8 -or
    $inputRows[4] -isnot [string] -or $inputRows[4].Length -gt 65536) {
    throw 'Unsupported evidence shape or budget.'
}
$format = $inputRows[1]
$width = switch -CaseSensitive ($format) {
    'sha1' { 40 }
    'sha256' { 64 }
    default { throw 'Unknown reported Git object format.' }
}
$oid = '[0-9a-f]{' + $width + '}'
$exactOid = '\A' + $oid + '\z'
$zeros = '0' * $width
function Exact-Oid($Value) {
    return $Value -is [string] -and $Value -cmatch $exactOid -and $Value -cne $zeros
}
$Base, $baseTree, $inventory = $inputRows[2]
if (!(Exact-Oid $Base) -or !(Exact-Oid $baseTree) -or
    $inventory -isnot [string] -or $inventory.Length -gt 2097152) {
    throw 'Incomplete reported base identity or inventory.'
}
$donors = [Collections.Generic.SortedDictionary[string,object]]::new([StringComparer]::Ordinal)
$required = [Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
function Require-Object([string]$Id, [string]$Kind) {
    if ($required.ContainsKey($Id) -and $required[$Id] -cne $Kind) {
        throw 'One reported object identity has conflicting types.'
    }
    $required[$Id] = $Kind
}
Require-Object $Base 'commit'
Require-Object $baseTree 'tree'
foreach ($record in $inputRows[3]) {
    if ($record -isnot [object[]] -or $record.Length -ne 4) { throw 'Malformed donor evidence.' }
    $id, $tree, $parents, $diff = $record
    if (!(Exact-Oid $id) -or $id -ceq $Base -or !(Exact-Oid $tree) -or $tree -ceq $baseTree -or
        $parents -isnot [object[]] -or $parents.Length -ne 1 -or
        !(Exact-Oid ($parents[0])) -or $parents[0] -cne $Base -or
        $diff -isnot [string] -or $diff.Length -gt 262144 -or !$donors.TryAdd($id, $record)) {
        throw 'Expected distinct reported direct children and bounded raw donor rows.'
    }
    Require-Object $id 'commit'
    Require-Object $tree 'tree'
}

function Safe-Path([string]$Path) {
    if ($Path.Length -gt 240 -or $Path -cnotmatch '\A[A-Za-z0-9_.-]+(?:/[A-Za-z0-9_.-]+)*\z') {
        throw 'Unsupported path in the exact source overlay.'
    }
    foreach ($part in $Path.Split('/')) {
        if ($part -in @('.', '..', '.git') -or $part.EndsWith('.') -or
            $part -match '\A(?:con|prn|aux|nul|com[0-9]|lpt[0-9])(?:\.|\z)') {
            throw 'Ambiguous Windows path in the exact source overlay.'
        }
    }
}

function Read-NulRows([string]$Raw, [int]$MaxRows) {
    if ($Raw.Length -eq 0) { return }
    if ($Raw[-1] -ne [char]0) { throw 'Incomplete NUL-terminated evidence.' }
    $result = $Raw.Substring(0, $Raw.Length - 1).Split([char]0, ($MaxRows + 1), [StringSplitOptions]::None)
    if ($result.Length -gt $MaxRows) { throw 'Reported NUL row budget exceeded.' }
    $result
}

$baseRows = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::OrdinalIgnoreCase)
foreach ($line in @(Read-NulRows $inventory 16384)) {
    if ($line -cnotmatch ('\A(100644|100755|120000|040000|160000) (blob|tree|commit) (' + $oid + ')\t(.+)\z')) {
        throw 'Unsupported base tree inventory row.'
    }
    $mode, $kind, $hash, $path = $Matches[1], $Matches[2], $Matches[3], $Matches[4]
    Safe-Path $path
    $expectedKind = if ($mode -ceq '040000') { 'tree' } elseif ($mode -ceq '160000') { 'commit' } else { 'blob' }
    if ($kind -cne $expectedKind -or $hash -ceq $zeros -or
        !$baseRows.TryAdd($path, @{path=$path; mode=$mode; oid=$hash})) {
        throw 'Ambiguous or inconsistent base tree.'
    }
}

# A recursive inventory with tree rows cannot claim a nested entry without
# reporting its exact directory parent. This checks consistency, not whether
# the owner omitted a whole independent subtree.
foreach ($entry in $baseRows.Values) {
    $split = $entry.path.LastIndexOf('/')
    if ($split -lt 0) { continue }
    $parentPath = $entry.path.Substring(0, $split)
    $parentRow = $null
    if (!$baseRows.TryGetValue($parentPath, [ref]$parentRow) -or
        $parentRow.path -cne $parentPath -or $parentRow.mode -cne '040000') {
        throw 'Reported base inventory contains an inconsistent directory parent.'
    }
}

$rows = [Collections.Generic.SortedDictionary[string,object]]::new([StringComparer]::Ordinal)
$shape = [Collections.Generic.Dictionary[string,object]]::new([StringComparer]::OrdinalIgnoreCase)
$rawHeader = '\A:(000000|100644|100755) (100644|100755) (' + $oid + ') (' + $oid + ') ([AM])\z'
foreach ($id in $donors.Keys) {
    $pairs = @(Read-NulRows ($donors[$id][3]) 512)
    if ($pairs.Count -eq 0 -or $pairs.Count % 2 -ne 0) { throw 'Empty or incomplete donor diff.' }
    for ($i = 0; $i -lt $pairs.Count; $i += 2) {
        if ($rows.Count -ge 256 -or $pairs[$i] -cnotmatch $rawHeader) {
            throw 'Unsupported donor change or overlay row budget exceeded.'
        }
        $oldMode, $newMode, $old, $new, $status = $Matches[1], $Matches[2], $Matches[3], $Matches[4], $Matches[5]
        $path = $pairs[$i + 1]
        Safe-Path $path
        $prior = $null
        $present = $baseRows.TryGetValue($path, [ref]$prior)
        if ($new -ceq $zeros -or ($status -ceq 'A' -and ($present -or $oldMode -cne '000000' -or $old -cne $zeros)) -or
            ($status -ceq 'M' -and (!$present -or $prior.path -cne $path -or $prior.mode -cne $oldMode -or
                $oldMode -cne $newMode -or $prior.oid -cne $old -or $new -ceq $old))) {
            throw 'Donor preimage, mode or exact path does not agree with Base.'
        }
        $parts = $path.Split('/')
        $prefix = ''
        for ($j = 0; $j -lt $parts.Length; ++$j) {
            $prefix = if ($j -eq 0) { $parts[$j] } else { $prefix + '/' + $parts[$j] }
            $dirPart = $j -lt $parts.Length - 1
            if ($dirPart -and $baseRows.ContainsKey($prefix) -and
                ($baseRows[$prefix].mode -cne '040000' -or $baseRows[$prefix].path -cne $prefix)) {
                throw 'Donor and Base disagree on a directory or its spelling.'
            }
            if ($shape.ContainsKey($prefix)) {
                if (!$dirPart -or !$shape[$prefix].directory -or $shape[$prefix].path -cne $prefix) {
                    throw 'Donors overlap or introduce a file/directory or case collision.'
                }
            } else {
                $shape.Add($prefix, @{path=$prefix; directory=$dirPart})
            }
        }
        if ($status -ceq 'M') { Require-Object $old 'blob' }
        Require-Object $new 'blob'
        $rows.Add($path, [ordered]@{ path=$path; donor=$id; status=$status; old_mode=$oldMode; old_oid=$old; mode=$newMode; oid=$new })
    }
}
$lf = [string][char]10
$crlf = [string][char]13 + $lf
$objectTypes = $inputRows[4].Replace($crlf, $lf)
if (!$objectTypes.EndsWith($lf, [StringComparison]::Ordinal)) {
    throw 'Incomplete reported object-type evidence.'
}
$seen = [Collections.Generic.HashSet[string]]::new([StringComparer]::Ordinal)

$typeRows = $objectTypes.Substring(0, $objectTypes.Length - 1).Split([char]10, ($required.Count + 1), [StringSplitOptions]::None)
if ($typeRows.Length -ne $required.Count) { throw 'Expected one reported type row per required object.' }
foreach ($line in $typeRows) {
    if ($line -cnotmatch ('\A(' + $oid + ') (commit|tree|blob)\z')) { throw 'Malformed reported object type.' }
    $id, $kind = $Matches[1], $Matches[2]
    if (!$seen.Add($id) -or !$required.ContainsKey($id) -or $required[$id] -cne $kind) {
        throw 'Unneeded, duplicate or inconsistent reported object type.'
    }
}
if ($seen.Count -ne $required.Count) { throw 'Missing reported type evidence for an exact object.' }

$schema = 'wang-source-overlay/2'
$transcript = [Collections.Generic.List[string]]::new()
$transcript.Add($schema)
$transcript.Add($format)
$transcript.Add("base $Base $baseTree")
foreach ($id in $donors.Keys) { $transcript.Add("donor $id $($donors[$id][1])") }
foreach ($r in $rows.Values) {
    $transcript.Add("$($r.donor) $($r.status) $($r.old_mode) $($r.old_oid) $($r.mode) $($r.oid) $($r.path)")
}
$serialized = [string]::Join([string][char]10, $transcript.ToArray()) + [char]10
$sha = [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData([Text.Encoding]::ASCII.GetBytes($serialized))).ToLowerInvariant()
if ($Json) {
    [ordered]@{
        format=$schema; status='reported-plan'; object_format=$format; base=$Base; base_tree=$baseTree;
        donors=[string[]]$donors.Keys; paths=$rows.Count; evidence_sha256=$actualPin; sha256=$sha; rows=[object[]]@($rows.Values)
    } | ConvertTo-Json -Depth 5 -Compress
} else {
    "Reported plan only: $($rows.Count) paths / $($donors.Count) donors; SHA256 $sha"
}
