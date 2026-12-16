#requires -Version 7.7
# Pure matrix plan/output cases. No launcher imports, children, files written or Cargo.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$utf8=[Text.UTF8Encoding]::new($false,$true)
$tok=$null;$err=$null
$ast=[Management.Automation.Language.Parser]::ParseFile((Join-Path $PSScriptRoot '../verify-windows-focused-matrix.ps1'),[ref]$tok,[ref]$err)
if (@($err).Count) { throw ($err | Out-String) }
foreach ($name in 'Need','ExactKeys','IsHash','IsName','CheckMatrixPlan','AssertLibtest') {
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
