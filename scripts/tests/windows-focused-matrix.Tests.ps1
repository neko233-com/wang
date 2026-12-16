#requires -Version 7.7
# Matrix plan, output and bounded private scratch checks. No test launcher, child test processes or Cargo.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$utf8=[Text.UTF8Encoding]::new($false,$true)
$tok=$null;$err=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../verify-windows-focused-matrix.ps1'),[ref]$tok,[ref]$err)
if (@($err).Count) { throw ($err | Out-String) }
foreach ($name in 'Need','ExactKeys','IsHash','IsName','CheckMatrixPlan','AssertLibtest','PlainDirectory','Get-FocusedScratchDecision','Initialize-FocusedScratch','Complete-FocusedScratch') {
    $d=@($ast.EndBlock.Statements | Where-Object {
        $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq $name
    })
    if ($d.Count -ne 1) { throw "Missing exact pure function $name" }
    . ([scriptblock]::Create($d[0].Extent.Text))
}
function Shape {
    return [ordered]@{
        schema='wang-windows-focused-matrix/1'; source='a'*40; tree='b'*40
        compile_bank='C:\SharedReceipts\compile-producer'; compile_sha256='C'*64; runtime_inputs=[ordered]@{}
        cases=@(
            [ordered]@{id='case-a';role='wang_core';mode='exact';selection='alpha';names=@('alpha');budget_ms=15000},
            [ordered]@{id='case-b';role='wang_core';mode='subgroup';selection='beta::';names=@('beta::one','beta::two');budget_ms=40000}
        )
    }
}
function Reject([scriptblock]$Action,[string]$Expected) {
    try { & $Action } catch {
        if ($_.Exception.Message -cne $Expected) { throw }
        return
    }
    throw "Missing expected refusal: $Expected"
}
$p=Shape
CheckMatrixPlan $p
$p=Shape;$p.cases[0].budget_ms=9999
Reject { CheckMatrixPlan $p } 'Invalid case identity, role or budget'
$p=Shape;$p.cases[0].selection='--list';$p.cases[0].names=@('--list')
Reject { CheckMatrixPlan $p } 'Invalid or repeated exact test name'
$p=Shape;$p.cases[1].selection='beta::';$p.cases[1].names=@('beta::one','beta::one')
Reject { CheckMatrixPlan $p } 'Invalid or repeated exact test name'
$p=Shape;$p.cases[0]['argv']=@('run arbitrary')
Reject { CheckMatrixPlan $p } 'Wrong case fields'

$lines=@('running 2 tests','test beta::one ... ok','test beta::two ... ok',
    'test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.01s')
$good=$utf8.GetBytes(($lines -join [char]10)+[char]10)
$empty=[byte[]]::new(0)
AssertLibtest $good $empty @('beta::two','beta::one')
Reject { AssertLibtest $good $empty @('beta::other','beta::one') } 'Did not run the exact approved libtest names'
Reject { AssertLibtest $good $utf8.GetBytes('not silent') @('beta::two','beta::one') } 'Expected exact empty libtest stderr'
$zero=$utf8.GetBytes(('running 0 tests'+[char]10+'test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 9 filtered out; finished in 0.00s'))
Reject { AssertLibtest $zero $empty @('beta::one') } 'Wrong exact libtest result count'


# Terminals are judged by ownership, not by their exit code or "natural"
# classification; forced timeouts still need both retirement observations.
if (!(Get-FocusedScratchDecision $false $null $false $false) -or                  # never launched
    !(Get-FocusedScratchDecision $true 0 $true $true) -or                       # pass / nonzero / reaped timeout
    (Get-FocusedScratchDecision $true 0 $false $false) -or                      # no Process returned, Job Active0 not enough
    (Get-FocusedScratchDecision $true $null $false $false) -or                  # uncertain Start
    (Get-FocusedScratchDecision $true 1 $true $true) -or                        # surviving descendant
    (Get-FocusedScratchDecision $true 0 $true $false)) {                        # unreaped root
    throw 'Wrong scratch settlement decision'
}

if ($IsWindows) {
    Initialize-FocusedScratch
    $root=[IO.Path]::GetFullPath((Join-Path ([IO.Path]::GetTempPath()) ('wang-scratch-proof-'+[guid]::NewGuid().ToString('N'))))
    PlainDirectory ([IO.Path]::GetDirectoryName($root))
    $outer=[WangFocusedScratch]::Create($root)
    $owned=@()
    $leaf=$null
    $sentinel=$null
    $cleanup=[Collections.Generic.List[string]]::new()
    try {
        foreach ($label in @('not-started','success','failed','timed-out','unsettled','dirty')) {
            $local=Join-Path $root $label
            $case=[pscustomobject]@{Local=$local;Scratch=[WangFocusedScratch]::Create($local);Keeper=$null}
            $owned+=@($case)
            if ($label -cin @('unsettled','dirty')) {
                $case.Keeper=$case.Scratch.HoldSame()
            }
            if ($label -ceq 'dirty') {
                $leaf=Join-Path $local 'unknown.bin'
                # Never remove this pathname. Retire only the object created
                # by this still-owned exclusive CreateNew/delete-on-close.
                $sentinel=[IO.FileStream]::new($leaf,[IO.FileMode]::CreateNew,[IO.FileAccess]::ReadWrite,
                    [IO.FileShare]::Read,4096,[IO.FileOptions]::DeleteOnClose)
                $sentinel.WriteByte(17); $sentinel.Flush()
                $unowned=[pscustomobject]@{Local=$local;Scratch=$null}
                $unownedStatus=Complete-FocusedScratch $unowned $true $false
                if ($unownedStatus.status -cne 'retained_unowned') {
                    throw 'Unidentified partial-preparation path incorrectly retired'
                }
            }
            $status=Complete-FocusedScratch $case ($label -cne 'unsettled') $false
            switch -CaseSensitive ($label) {
                'unsettled' {
                    if ($status.status -cne 'retained_unsettled' -or !(Test-Path -LiteralPath $local)) { throw 'Unsettled scratch incorrectly retired' }
                }
                'dirty' {
                    $sentinel.Position=0
                    if ($status.status -cne 'retained_unexpected' -or $null -ne $status.logical_bytes_after -or
                        $sentinel.ReadByte() -ne 17) { throw 'Unknown scratch leaf incorrectly removed or counted' }
                }
                default {
                    if ($status.status -cne 'removed_empty' -or $status.logical_bytes_before -ne 0 -or
                        $status.logical_bytes_after -ne 0 -or $status.removed_directories -ne 1 -or
                        (Test-Path -LiteralPath $local)) { throw 'Owned empty scratch not retired' }
                }
            }
        }
    } finally {
        if ($sentinel) { $sentinel.Dispose() }
        # No children are actually started by this test. The simulated
        # unsettled/dirty cases are retired only by the saved owner handles.
        foreach ($case in $owned) {
            if ($case.Scratch -and $case.Keeper) { $case.Scratch.Dispose() }
            $anchor=if($case.Keeper){$case.Keeper}else{$case.Scratch}
            if (!$anchor) { continue }
            try {
                if (!$anchor.TryRemoveEmpty()) { $cleanup.Add("Test fixture preserved unexpected entries: $($case.Local)") }
            } catch { $cleanup.Add($_.Exception.Message) }
            finally { $anchor.Dispose() }
        }
        try { if (!$outer.TryRemoveEmpty()) { $cleanup.Add("Test fixture preserved unexpected entries: $root") } }
        catch { $cleanup.Add($_.Exception.Message) }
        finally { $outer.Dispose() }
    }
    if ($cleanup.Count -or (Test-Path -LiteralPath $root)) { throw ('Private scratch fixture cleanup incomplete: '+($cleanup -join '; ')) }
}
