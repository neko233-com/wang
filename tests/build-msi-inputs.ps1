# This test executes only build-msi.ps1's read-only entry, never a payload,
# Cargo, WiX or an installer. The real files must already exist and be pinned.
# The sealed-pair check uses inert byte inputs and a read-only binder callback.
[CmdletBinding(DefaultParameterSetName = 'Real')]
param(
    [Parameter(Mandatory, ParameterSetName = 'Real')][string]$PayloadDir,
    [Parameter(Mandatory, ParameterSetName = 'Real')][ValidatePattern('^[0-9A-Fa-f]{64}$')][string]$CliSha256,
    [Parameter(Mandatory, ParameterSetName = 'Real')][ValidatePattern('^[0-9A-Fa-f]{64}$')][string]$HostSha256,
    [Parameter(Mandatory, ParameterSetName = 'HeaderOnly')][switch]$HeaderOnly,
    [Parameter(Mandatory, ParameterSetName = 'SealedPairOnly')][switch]$SealedPairOnly,
    [Parameter(Mandatory)][string]$ScratchRoot
)

$ErrorActionPreference = 'Stop'
$script = Join-Path (Split-Path -Parent $PSScriptRoot) 'scripts/build-msi.ps1'
$root = Get-Item -LiteralPath $ScratchRoot -Force
if (!$root.PSIsContainer -or ($root.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
    throw 'Provide an owned scratch directory, not a link.'
}
if (!$HeaderOnly -and !$SealedPairOnly) {
    $fixtures = Get-Item -LiteralPath $PayloadDir -Force
    if (!$fixtures.PSIsContainer -or ($fixtures.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Provide an actual fixture directory, not a link.'
    }
}

$tokens = $null
$errors = $null
$ast = [Management.Automation.Language.Parser]::ParseFile($script, [ref]$tokens, [ref]$errors)
if ($errors) { throw $errors[0].Message }
$cmds = @($ast.FindAll({param($node) $node -is [Management.Automation.Language.CommandAst]}, $true))
$reads = @($cmds | Where-Object {$_.GetCommandName() -ceq 'Read-WangMsiPayload'})
$processes = @($cmds | Where-Object {
    $_.CommandElements[0].Extent.Text -in @('$cargo', '$wix')
})
$writes = @($cmds | Where-Object {$_.GetCommandName() -ceq 'New-Item'})
$stages = @($cmds | Where-Object {$_.GetCommandName() -ceq 'New-WangMsiStage'})
$copies = @($cmds | Where-Object {$_.GetCommandName() -ceq 'Copy-WangMsiSealedPayload'})
$arm = @($ast.FindAll({
    param($node)
    $node -is [Management.Automation.Language.StringConstantExpressionAst] -and
    $node.Value -ceq 'target\aarch64-pc-windows-msvc\release'
}, $true))
$branch = @($ast.FindAll({
    param($node)
    $node -is [Management.Automation.Language.IfStatementAst] -and
    $node.Clauses[0].Item1.Extent.Text -ceq '$PreflightOnly'
}, $true))
if ($reads.Count -ne 2 -or $processes.Count -ne 3 -or $writes.Count -ne 2 -or
    $stages.Count -ne 1 -or $copies.Count -ne 1 -or
    $arm.Count -ne 1 -or $branch.Count -ne 1) {
    throw 'Expected the real shared two-payload, arch-aware preflight before any build side effects.'
}
$returns = @($branch[0].FindAll({
    param($node)
    $node -is [Management.Automation.Language.ReturnStatementAst]
}, $true))
if ($returns.Count -ne 1 -or
    $arm[0].Extent.StartOffset -ge $reads[0].Extent.StartOffset -or
    $reads[0].CommandElements[1].Extent.Text -cne '(Join-Path $source "wang.exe")' -or
    $reads[1].CommandElements[1].Extent.Text -cne '(Join-Path $source "wang_host.dll")' -or
    $reads[0].CommandElements[3].Extent.Text -cne '$false' -or $reads[1].CommandElements[3].Extent.Text -cne '$true' -or
    $reads[1].Extent.EndOffset -ge $branch[0].Extent.StartOffset -or
    $reads[0].CommandElements[4].Extent.Text -cne '$payloadStreams' -or
    $reads[1].CommandElements[4].Extent.Text -cne '$payloadStreams' -or
    $copies[0].CommandElements[2].Extent.Text -cne '$payloadStreams[$index]' -or
    $copies[0].CommandElements[3].Extent.Text -cne '$payloads[$index]' -or
    @($processes + $stages + $copies | Where-Object {$_.Extent.StartOffset -lt $branch[0].Extent.EndOffset}).Count -ne 0 -or
    $stages[0].Extent.StartOffset -ge $copies[0].Extent.StartOffset -or
    $copies[0].Extent.StartOffset -ge $processes[-1].Extent.StartOffset -or
    $ast.Extent.Text -notmatch '(?m)^\s*"-d", "SourceDir=\$binderSource",\s*$') {
    throw 'The shared guard must precede the preflight-only return, then Cargo/WiX and output writes.'
}
'PASS AST shared preflight, two payload roles, ARM64 default and effects ordered after return'

function Refuses([string]$Label, [string]$Message, [scriptblock]$Action) {
    $got = ''
    try { & $Action | Out-Null } catch { $got = $_.Exception.Message }
    if (!$got.Contains($Message)) { throw "$Label gave an unexpected result: $got" }
    "PASS $Label"
}

$version = '1.2.3'

# Only these tracked production helper definitions are loaded.
$def = @($ast.EndBlock.Statements | Where-Object {
    $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq 'Read-WangMsiPayload'
})
if ($def.Count -ne 1) { throw 'Expected one physical production payload reader.' }
$sealing = @('Assert-WangMsiPlainDir','New-WangMsiStage','Assert-WangMsiOwnedStage',
    'Copy-WangMsiSealedPayload','Remove-WangMsiOwnedStage')
foreach ($name in @('Read-WangMsiPayload') + $sealing) {
    $fn = @($ast.EndBlock.Statements | Where-Object {
        $_ -is [Management.Automation.Language.FunctionDefinitionAst] -and $_.Name -ceq $name
    })
    if ($fn.Count -ne 1) { throw "Expected one tracked production helper: $name" }
    . ([scriptblock]::Create($fn[0].Extent.Text))
}

function Invoke-SealedPairPositive([switch]$CheckPreflight) {
    $parent = Assert-WangMsiPlainDir $root.FullName
    $dir = Join-Path $parent.FullName ('wang-msi-inputs-positive-' + [guid]::NewGuid().ToString('N'))
    [void](New-Item -Path $dir -ItemType Directory -ErrorAction Stop)
    $container = Assert-WangMsiPlainDir $dir
    if ($container.Parent.FullName -ine $parent.FullName) { throw 'Expected the exact owned test directory.' }
    try {
        # Positive control: one real staging pair from finite inert sources; the
        # binder-style reader independently measures actual source and stage bytes.
        # No payload, subprocess, WiX, MSI, source mutation, or fallback is used.
        $inputDir = Join-Path $dir 'inputs'
        [void](New-Item -Path $inputDir -ItemType Directory -ErrorAction Stop)
        if ((Assert-WangMsiPlainDir $inputDir).Parent.FullName -ine $dir) {
            throw 'Expected the exact owned inputs directory.'
        }
        $inputExe = Join-Path $inputDir 'wang.exe'
        $inputDll = Join-Path $inputDir 'wang_host.dll'
        $held = [System.Collections.Generic.List[IO.FileStream]]::new()
        $sealed = $null
        try {
            $bytes = [byte[]]::new(200)
            $bytes[0] = 0x4D; $bytes[1] = 0x5A; $bytes[60] = 64
            $bytes[64] = 0x50; $bytes[65] = 0x45; $bytes[68] = 0x64; $bytes[69] = 0x86
            $bytes[84] = 112; $bytes[86] = 2; $bytes[88] = 0x0B; $bytes[89] = 0x02
            [IO.File]::WriteAllBytes($inputExe, $bytes)
            $bytes[87] = 0x20
            [IO.File]::WriteAllBytes($inputDll, $bytes)
            $sourceDigests = @(
                (Get-FileHash -LiteralPath $inputExe -Algorithm SHA256).Hash
                (Get-FileHash -LiteralPath $inputDll -Algorithm SHA256).Hash
            )
            if ($sourceDigests.Count -ne 2 -or $sourceDigests[0] -ceq $sourceDigests[1]) {
                throw 'Expected two distinct independent source digests.'
            }
            if ($CheckPreflight) {
                $out = Join-Path $dir 'never-created-output'
                if (Test-Path -LiteralPath $out) { throw 'Expected a fresh absent preflight output path.' }
                $line = @(& $script -PreflightOnly -Version $version -SourceDir $inputDir -OutDir $out -Arch x64)
                if ($line.Count -ne 1) { throw 'Expected exactly one preflight input receipt.' }
                $receipt = $line[0] | ConvertFrom-Json
                if ($receipt.format -cne 'wang-msi-inputs/1' -or $receipt.version -cne $version -or
                    $receipt.target -cne 'x86_64-pc-windows-msvc' -or $receipt.files.Count -ne 2 -or
                    @($receipt.PSObject.Properties).Count -ne 4 -or
                    $receipt.files[0].file -cne 'wang.exe' -or $receipt.files[1].file -cne 'wang_host.dll' -or
                    $receipt.files[0].role -cne 'exe' -or $receipt.files[1].role -cne 'dll' -or
                    $receipt.files[0].machine -cne '0x8664' -or $receipt.files[1].machine -cne '0x8664' -or
                    @($receipt.files[0].PSObject.Properties).Count -ne 4 -or
                    @($receipt.files[1].PSObject.Properties).Count -ne 4 -or
                    $receipt.files[0].sha256 -cne $sourceDigests[0] -or $receipt.files[1].sha256 -cne $sourceDigests[1]) {
                    throw 'Preflight receipt differs from the exact inert x64 pair.'
                }
                $children = @(Get-ChildItem -LiteralPath $dir -Force)
                $inputs = @(Get-ChildItem -LiteralPath $inputDir -Force)
                if ((Test-Path -LiteralPath $out) -or $children.Count -ne 1 -or
                    $children[0] -isnot [IO.DirectoryInfo] -or $children[0].FullName -ine $inputDir -or
                    ($children[0].Attributes -band [IO.FileAttributes]::ReparsePoint)) {
                    throw 'Preflight must not create output, staging or unrelated paths.'
                }
                # File-set identity is exact and case-sensitive, not locale sort order.
                $names = @($inputs | ForEach-Object Name)
                if ($inputs.Count -ne 2 -or $names -cnotcontains 'wang.exe' -or
                    $names -cnotcontains 'wang_host.dll' -or
                    @($inputs | Where-Object {$_ -isnot [IO.FileInfo] -or
                        ($_.Attributes -band [IO.FileAttributes]::ReparsePoint)}).Count) {
                    throw 'Preflight must preserve exactly the two normal input files.'
                }
                if ((Get-FileHash -LiteralPath $inputExe -Algorithm SHA256).Hash -cne $sourceDigests[0] -or
                    (Get-FileHash -LiteralPath $inputDll -Algorithm SHA256).Hash -cne $sourceDigests[1]) {
                    throw 'Preflight must not write either input file.'
                }
                $line[0]
                'PASS inert x64 preflight preserves inputs and writes no output or staging'
            }
            $checked = @(
                Read-WangMsiPayload $inputExe 0x8664 $false $held
                Read-WangMsiPayload $inputDll 0x8664 $true $held
            )
            if ($held.Count -ne 2) { throw 'Expected the original two checked handles.' }
            $sealed = New-WangMsiStage $dir
            for ($i = 0; $i -lt $checked.Count; $i++) {
                Copy-WangMsiSealedPayload $sealed $held[$i] $checked[$i]
            }
            $binder = {
                param($sourceDir, $expected, $independent)
                if ($expected.Count -ne 2 -or $sourceDir -ieq $inputDir) { throw 'Binder must use the distinct actual stage.' }
                for ($i = 0; $i -lt $expected.Count; $i++) {
                    $hash = (Get-FileHash -LiteralPath (Join-Path $sourceDir $expected[$i].file) -Algorithm SHA256).Hash
                    if ($hash -cne $expected[$i].sha256 -or $hash -cne $independent[$i]) {
                        throw 'Binder did not read the exact checked bytes.'
                    }
                }
            }
            if ($sealed.Locks.Count -ne 2 -or @($sealed.Locks | Where-Object {$_.SafeFileHandle.IsClosed}).Count) {
                throw 'Binder must read while both files have read-only seals.'
            }
            & $binder (Assert-WangMsiOwnedStage $sealed).FullName $checked $sourceDigests
            $stagePath = $sealed.Directory
            Remove-WangMsiOwnedStage $sealed
            $sealed = $null
            if ((Test-Path -LiteralPath $stagePath) -or !(Test-Path -LiteralPath $inputExe) -or
                !(Test-Path -LiteralPath $inputDll)) { throw 'Cleanup must remove only staged files.' }
            'PASS inert binder reads same-stream sealed CLI and host payloads'
        } finally {
            foreach ($stream in $held) { $stream.Dispose() }
            if ($sealed) { Remove-WangMsiOwnedStage $sealed }
            $null = Assert-WangMsiPlainDir $inputDir
            [IO.File]::Delete($inputExe)
            [IO.File]::Delete($inputDll)
            [IO.Directory]::Delete($inputDir, $false)
        }
    } finally {
        $null = Assert-WangMsiPlainDir $dir
        [IO.Directory]::Delete($dir, $false)
    }
}

if ($SealedPairOnly) {
    Invoke-SealedPairPositive -CheckPreflight
    return
}

Refuses 'implicit source rejected in read-only mode' '-PreflightOnly requires explicit -SourceDir and -Version' {
    & $script -PreflightOnly -Version $version -Arch x64
}
if (!$HeaderOnly) {
    $exe = Join-Path $fixtures.FullName 'wang.exe'
    $dll = Join-Path $fixtures.FullName 'wang_host.dll'
    $beforeCli = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
    $beforeHost = (Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash
    if ($beforeCli -ne $CliSha256 -or $beforeHost -ne $HostSha256) { throw 'The approved real payload fixture differs.' }

    $line = @(& $script -PreflightOnly -Version $version -SourceDir $fixtures.FullName -Arch x64)
    if ($line.Count -ne 1) { throw 'Expected exactly one machine-readable receipt.' }
    $receipt = $line[0] | ConvertFrom-Json
    if ($receipt.format -cne 'wang-msi-inputs/1' -or $receipt.version -cne $version -or
        $receipt.target -cne 'x86_64-pc-windows-msvc' -or $receipt.files.Count -ne 2 -or
        $receipt.files[0].file -cne 'wang.exe' -or $receipt.files[1].file -cne 'wang_host.dll' -or
        $receipt.files[0].role -cne 'exe' -or $receipt.files[1].role -cne 'dll' -or
        $receipt.files[0].machine -cne '0x8664' -or $receipt.files[1].machine -cne '0x8664' -or
        $receipt.files[0].sha256 -cne $beforeCli -or $receipt.files[1].sha256 -cne $beforeHost -or
        @($receipt.PSObject.Properties).Count -ne 4 -or
        @($receipt.files[0].PSObject.Properties).Count -ne 4 -or @($receipt.files[1].PSObject.Properties).Count -ne 4) {
        throw 'Expected a deterministic, path-free x64 input receipt with exact digests and distinct roles.'
    }
    $line[0]
    'PASS real x64 CLI/host headers and SHA-256'
    Refuses 'same legitimate inputs rejected for wrong requested architecture' 'expected machine 0xAA64, got 0x8664' {
        & $script -PreflightOnly -Version $version -SourceDir $fixtures.FullName -Arch arm64
    }
    Refuses 'implicit input or version rejected in read-only mode' '-PreflightOnly requires explicit -SourceDir and -Version' {
        & $script -PreflightOnly -SourceDir $fixtures.FullName -Arch x64
    }
}


$dir = Join-Path $root.FullName ('wang-msi-inputs-seam-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($dir)
$blob = Join-Path $dir 'inert-header.bin'
try {
    $bytes = [byte[]]::new(64)
    $bytes[0] = 0x4D; $bytes[1] = 0x5A; $bytes[60] = 0xFF; $bytes[63] = 0xFF
    [IO.File]::WriteAllBytes($blob, $bytes)
    Refuses 'reject out-of-range offset' 'PE header offset is out of bounds' { Read-WangMsiPayload $blob 0x8664 $false }

    $bytes = [byte[]]::new(200)
    $bytes[0] = 0x4D; $bytes[1] = 0x5A; $bytes[60] = 64
    $bytes[64] = 0x50; $bytes[65] = 0x45
    $bytes[68] = 0x64; $bytes[69] = 0x86
    $bytes[84] = 112; $bytes[86] = 2
    $bytes[88] = 0x0B; $bytes[89] = 0x01
    [IO.File]::WriteAllBytes($blob, $bytes)
    Refuses 'reject PE32 when PE32+ is required' 'expected a complete PE32+' { Read-WangMsiPayload $blob 0x8664 $false }

    $bytes[89] = 0x02
    [IO.File]::WriteAllBytes($blob, $bytes)
    $headerExe = Read-WangMsiPayload $blob 0x8664 $false
    if ($headerExe.role -cne 'exe' -or $headerExe.machine -cne '0x8664' -or
        $headerExe.sha256 -cne (Get-FileHash -LiteralPath $blob -Algorithm SHA256).Hash) {
        throw 'Unexpected parse-only x64 executable-header result.'
    }
    'PASS inert x64 PE32+ EXE header and same-stream hash'
    Refuses 'reject EXE role selected for host DLL' 'expected an executable image with PE role dll' {
        Read-WangMsiPayload $blob 0x8664 $true
    }
    $bytes[87] = 0x20
    [IO.File]::WriteAllBytes($blob, $bytes)
    Refuses 'reject DLL role selected for CLI EXE' 'expected an executable image with PE role exe' {
        Read-WangMsiPayload $blob 0x8664 $false
    }
    $bytes[68] = 0x64; $bytes[69] = 0xAA
    [IO.File]::WriteAllBytes($blob, $bytes)
    $headerDll = Read-WangMsiPayload $blob 0xAA64 $true
    if ($headerDll.role -cne 'dll' -or $headerDll.machine -cne '0xAA64' -or
        $headerDll.sha256 -cne (Get-FileHash -LiteralPath $blob -Algorithm SHA256).Hash) {
        throw 'Unexpected parse-only ARM64 DLL-header result.'
    }
    'PASS inert ARM64 PE32+ DLL header and same-stream hash'

    $bytes[84] = 240
    [IO.File]::WriteAllBytes($blob, $bytes)
    Refuses 'reject truncated optional header' 'expected a complete PE32+' { Read-WangMsiPayload $blob 0xAA64 $true }

    Refuses 'reject missing required payload' 'MSI payload missing: absent.bin' {
        Read-WangMsiPayload (Join-Path $dir 'absent.bin') 0x8664 $true
    }

} finally {
    [IO.File]::Delete($blob)
    [IO.Directory]::Delete($dir, $false)
}

Invoke-SealedPairPositive

if ($HeaderOnly) {
    'NOTE real x64 Wang CLI/host payload pair not verified in header-only mode'
} elseif ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -cne $beforeCli -or
    (Get-FileHash -LiteralPath $dll -Algorithm SHA256).Hash -cne $beforeHost) {
    throw 'The approved real payload bytes changed.'
}
