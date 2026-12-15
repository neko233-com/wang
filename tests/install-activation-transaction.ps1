# Real junctions in private scratch, inert version files and a fake user PATH.
# Never executes the installer, a version file, a registry adapter or a notification.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$ScratchRoot)
$ErrorActionPreference = 'Stop'
$base = Split-Path -Parent $PSScriptRoot
$source = Join-Path $base 'scripts/install.ps1'
$mirror = Join-Path $base 'site/install.ps1'
if ([Convert]::ToBase64String([IO.File]::ReadAllBytes($source)) -cne
    [Convert]::ToBase64String([IO.File]::ReadAllBytes($mirror))) { throw 'Mirror mismatch.' }
$t = $null; $e = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($source, [ref]$t, [ref]$e)
if ($e) { throw $e[0].Message }
function Calls($Node, [string]$Name) {
    @($Node.FindAll({
        param($n)
        $n -is [Management.Automation.Language.CommandAst] -and $n.GetCommandName() -ceq $Name
    }, $true))
}
$top = $ast.EndBlock.Statements
$entry = @($top | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq 'Switch-Current' })
$pathWrites = @(Calls $ast 'Write-WangUserPath')
$activation = @(Calls $entry[0] 'Invoke-WangActivation')
$notify = @(Calls $entry[0] 'Send-WangPathNotification')
if ($entry.Count -ne 1 -or @(Calls $ast 'Switch-Current').Count -ne 3 -or $pathWrites.Count -ne 1 -or
    $activation.Count -ne 1 -or $notify.Count -ne 1 -or $activation[0].Extent.EndOffset -ge $notify[0].Extent.StartOffset) {
    throw 'Expected three ordinary entrypoints and the private activation adapter before notification.'
}
'PASS mirror and three shared activation call sites; notification follows activation'

$names = @('Get-OfflineEntry','Get-WangPathItem','Resolve-WangActivationDirectory','Enter-WangActivationLock',
    'Resolve-WangInstalledTarget','Get-WangOwnedJunction','Remove-WangOwnedJunction',
    'Test-WangPathState','Test-WangPathEntry','Invoke-WangActivation')
$defs = @($top | Where-Object { $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -cin $names })
if ($defs.Count -ne $names.Count) { throw 'Expected only production filesystem and transaction functions.' }
. ([scriptblock]::Create(($defs.Extent.Text -join [Environment]::NewLine)))

# Invoking any effectful production adapter from this test is a failure.
function Write-WangUserPath { throw 'Real user PATH write is not allowed.' }
function Read-WangUserPath { throw 'Real user PATH read is not allowed.' }
function Send-WangPathNotification { throw 'Shell notification is not allowed.' }
function Start-Process { throw 'No executable or installer may run.' }

$physical = Resolve-WangActivationDirectory $ScratchRoot
function New-State([bool]$Exists, $Kind, $Raw) { [pscustomobject]@{ Exists=$Exists; Kind=$Kind; Value=$Raw } }
$expand = [Microsoft.Win32.RegistryValueKind]::ExpandString
$string = [Microsoft.Win32.RegistryValueKind]::String
function Check([bool]$Yes, [string]$Message) { if (!$Yes) { throw $Message } }
function FailAs([string]$Contains, [scriptblock]$Action) {
    $reported = ''
    try { & $Action | Out-Null } catch { $reported = $_.Exception.Message }
    Check ($reported.Contains($Contains)) "Wrong refusal: $reported"
    return $reported
}
function Fresh-Case([bool]$HasCurrent) {
    $p = Join-Path $physical ('txn-' + [guid]::NewGuid().ToString('N'))
    $v = Join-Path $p 'versions'
    $a = Join-Path $v 'v1.2.3'
    $b = Join-Path $v 'v1.2.4'
    [void][IO.Directory]::CreateDirectory($a)
    [void][IO.Directory]::CreateDirectory($b)
    [IO.File]::WriteAllText((Join-Path $a 'wang.exe'), 'inert previous version A')
    [IO.File]::WriteAllText((Join-Path $b 'wang.exe'), 'inert candidate version B')
    $current = Join-Path $p 'current'
    if ($HasCurrent) { New-Item -ItemType Junction -Path $current -Target $a -ErrorAction Stop | Out-Null }
    [pscustomobject]@{ P=$p; V=$v; A=$a; B=$b; C=$current }
}
function End-Case($C) {
    foreach ($item in @(Get-ChildItem -LiteralPath $C.P -Force)) {
        if ($item.Name -ceq 'versions') { continue }
        if ($item.Name -ceq 'activation.lock') { [IO.File]::Delete($item.FullName); continue }
        if ($item.Name -ceq 'current' -or $item.Name -cmatch '\A\.wang-current-(next|prior)-[a-f0-9]{32}\z') {
            if ($item.LinkType -ceq 'Junction') { [IO.Directory]::Delete($item.FullName, $false); continue }
            if ($item.Name -ceq 'current' -and $item.PSIsContainer -and
                -not ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -and
                [IO.File]::Exists((Join-Path $item.FullName 'inert.txt'))) {
                [IO.File]::Delete((Join-Path $item.FullName 'inert.txt'))
                [IO.Directory]::Delete($item.FullName, $false)
                continue
            }
        }
        throw "Unexpected scratch entry retained: $($item.Name)"
    }
    foreach ($v in @($C.A,$C.B)) {
        [IO.File]::Delete((Join-Path $v 'wang.exe'))
        [IO.Directory]::Delete($v, $false)
    }
    [IO.Directory]::Delete($C.V, $false)
    [IO.Directory]::Delete($C.P, $false)
}
function Assert-Versions($C) {
    Check (([IO.File]::ReadAllText((Join-Path $C.A 'wang.exe')) -ceq 'inert previous version A') -and
       ([IO.File]::ReadAllText((Join-Path $C.B 'wang.exe')) -ceq 'inert candidate version B')) 'A version target changed.'
}
function Restore-Control($C, $Target, $Before) {
    Check ((Get-WangOwnedJunction $C.C $C.V) -ieq $Target) 'Previous selection not restored.'
    Check (Test-WangPathState $script:path $Before) 'Previous raw PATH state not restored.'
    Check (@(Get-ChildItem -LiteralPath $C.P -Force | Where-Object Name -like '.wang-current-*').Count -eq 0) 'Owned activation residue.'
    Assert-Versions $C
}
function Attempt-Test($C,[string]$Fault) {
    $script:fault = $Fault
    $script:moves = 0
    $script:writes = 0
    Invoke-WangActivation $C.P '1.2.4' { $script:path } {
        param($snapshot)
        $script:writes++
        if ($script:fault -ceq 'foreign-path' -and $script:writes -eq 1) {
            $script:path = New-State $true $string 'independent editor value'
            throw 'injected external PATH edit'
        }
        $script:path = $snapshot
        if ($script:fault -in @('path','restore-link') -and $script:writes -eq 1) { throw 'injected post-write PATH error' }
    } {
        param($from,$to)
        $script:moves++
        $name = [IO.Path]::GetFileName($from)
        if ($script:fault -ceq 'promote' -and $name -like '.wang-current-next-*') { throw 'injected promotion error' }
        if ($script:fault -ceq 'restore-link' -and $name -like '.wang-current-prior-*') { throw 'injected restore error' }
        [IO.Directory]::Move($from, $to)
    }
}

$c = Fresh-Case $true
try {
    $script:path = New-State $true $expand '%LOCALAPPDATA%\Existing;;C:\Other'
    $done = Attempt-Test $c 'none'
    Check ($done.PathChanged -and $script:writes -eq 1 -and $script:moves -eq 2 -and
         $script:path.Kind -eq $expand -and $script:path.Value -ceq ('%LOCALAPPDATA%\Existing;;C:\Other;' + $c.C)) 'Successful raw PATH update differs.'
    Restore-Control $c $c.B $script:path
    $before = $script:path
    $done = Attempt-Test $c 'none'
    Check (!$done.PathChanged -and $script:moves -eq 0 -and $script:writes -eq 0) 'Same version/PATH was not a no-op.'
    Restore-Control $c $c.B $before
    'PASS real junction promotion, verbatim expandable PATH append, and idempotent activation'
} finally { End-Case $c }

$c = Fresh-Case $true
try {
    $before = New-State $true $expand '%LOCALAPPDATA%\Existing'
    $script:path = $before
    $null = FailAs 'injected promotion error' { Attempt-Test $c 'promote' }
    Check ($script:writes -eq 0) 'Promotion failure attempted PATH.'
    Restore-Control $c $c.A $before
    'PASS failed promotion restores real old junction before touching PATH'
} finally { End-Case $c }

foreach ($kind in @('expandable','empty','missing')) {
    $c = Fresh-Case ($kind -cne 'missing')
    try {
        $before = switch ($kind) {
            'expandable' { New-State $true $expand '%LOCALAPPDATA%\Existing;;' }
            'empty' { New-State $true $string '' }
            'missing' { New-State $false $null $null }
        }
        $script:path = $before
        $null = FailAs 'injected post-write PATH error' { Attempt-Test $c 'path' }
        $expected = if ($kind -ceq 'missing') { $null } else { $c.A }
        Restore-Control $c $expected $before
        Check ($script:writes -eq 2) 'A post-write fault did not compensate exactly once.'
        "PASS late PATH fault restores raw $kind state and prior selection"
    } finally { End-Case $c }
}

$c = Fresh-Case $true
try {
    $before = New-State $true $string 'old path'
    $script:path = $before
    $text = FailAs 'injected post-write PATH error' { Attempt-Test $c 'restore-link' }
    $backups = @(Get-ChildItem -LiteralPath $c.P -Force | Where-Object Name -like '.wang-current-prior-*')
    Check ($text.Contains('injected restore error') -and $backups.Count -eq 1 -and
        (Get-WangOwnedJunction $backups[0].FullName $c.V) -ieq $c.A -and
        -not (Get-WangPathItem $c.C) -and (Test-WangPathState $script:path $before)) 'Failed rollback lost the actual old junction or original error.'
    Assert-Versions $c
    'PASS rollback error preserves old junction and original diagnostic'
} finally { End-Case $c }

$c = Fresh-Case $true
try {
    $script:path = New-State $true $string 'old path'
    $null = FailAs 'injected external PATH edit' { Attempt-Test $c 'foreign-path' }
    Restore-Control $c $c.A (New-State $true $string 'independent editor value')
    Check ($script:writes -eq 1) 'Unavailable compare-and-swap must not overwrite foreign PATH.'
    'PASS compensation leaves unrelated PATH value unchanged'
} finally { End-Case $c }

$c = Fresh-Case $false
try {
    [void][IO.Directory]::CreateDirectory($c.C)
    $file = Join-Path $c.C 'inert.txt'
    [IO.File]::WriteAllText($file, 'unknown current directory')
    $before = New-State $true $string 'old path'
    $script:path = $before
    $null = FailAs '不是已知 Wang 联接' { Attempt-Test $c 'none' }
    Check ($script:writes -eq 0 -and $script:moves -eq 0 -and
        [IO.File]::ReadAllText($file) -ceq 'unknown current directory' -and
        (Test-WangPathState $script:path $before)) 'An unknown current object was touched.'
    Assert-Versions $c
    'PASS unknown current is rejected without touching directory or PATH'
} finally { End-Case $c }

$c = Fresh-Case $false
try {
    $lock = Join-Path $c.P 'activation.lock'
    $first = Enter-WangActivationLock $lock
    try { $null = FailAs '无法获取独占激活锁' { $second = Enter-WangActivationLock $lock; $second.Dispose() } }
    finally { $first.Dispose() }
    $after = Enter-WangActivationLock $lock
    $after.Dispose()
    'PASS scratch lock refuses competing lease and reopens after release'
} finally { End-Case $c }
