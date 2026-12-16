# Build a Windows MSI for Wang without GitHub Actions.
#
# Examples:
#   .\scripts\build-msi.ps1 -Arch x64
#   .\scripts\build-msi.ps1 -Arch arm64 -SourceDir target\aarch64-pc-windows-msvc\release
#
# The source directory must contain wang.exe and wang_host.dll for the selected
# architecture. The output name matches scripts/install.ps1:
#   wang-<version>-<target>.msi
param(
    [ValidateSet("x64", "arm64")]
    [string]$Arch = "x64",
    [string]$SourceDir = "",
    [string]$Version = "",
    [string]$OutDir = "dist",
    [string]$WixPath = "",
    [switch]$PreflightOnly
)

$ErrorActionPreference = "Stop"

# This inspects the same open file stream that supplies the input digest. It
# identifies the requested PE shape, not a valid signature or a runnable image.
function Read-WangMsiPayload([string]$Path, [UInt16]$ExpectedMachine, [bool]$IsDll,
    [System.Collections.Generic.List[IO.FileStream]]$Retain = $null) {
    $name = [IO.Path]::GetFileName($Path)
    if (-not [IO.File]::Exists($Path)) { throw "MSI payload missing: $name in $([IO.Path]::GetDirectoryName($Path))" }

    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $retained = $false
    try {
        $reader = [IO.BinaryReader]::new($stream, [Text.Encoding]::UTF8, $true)
        try {
            if ($stream.Length -lt 64 -or $reader.ReadUInt16() -ne 0x5A4D) {
                throw "MSI payload $($name): missing or incomplete DOS header"
            }
            $stream.Position = 60
            $pe = [long]$reader.ReadUInt32()
            # Read only fixed fields, never allocate from any size in the file.
            if ($pe -lt 64 -or $pe -gt 16777216 -or $stream.Length - $pe -lt 26) {
                throw "MSI payload $($name): PE header offset is out of bounds"
            }
            $stream.Position = $pe
            if ($reader.ReadUInt32() -ne 0x00004550) { throw "MSI payload $($name): invalid PE signature" }
            $machine = $reader.ReadUInt16()
            if ($machine -ne $ExpectedMachine) {
                throw ('MSI payload {0}: expected machine 0x{1:X4}, got 0x{2:X4}; check -Arch and -SourceDir' -f $name, $ExpectedMachine, $machine)
            }
            $stream.Position = $pe + 20
            $optionalSize = $reader.ReadUInt16()
            $flags = $reader.ReadUInt16()
            if ($optionalSize -lt 112 -or $optionalSize -gt ($stream.Length - $pe - 24) -or $reader.ReadUInt16() -ne 0x020B) {
                throw "MSI payload $($name): expected a complete PE32+ optional header"
            }
            $role = if ($IsDll) { 'dll' } else { 'exe' }
            $isDllImage = ($flags -band 0x2000) -ne 0
            if (($flags -band 0x0002) -eq 0 -or $isDllImage -ne $IsDll) {
                throw "MSI payload $($name): expected an executable image with PE role $role"
            }

            $stream.Position = 0
            $hasher = [Security.Cryptography.SHA256]::Create()
            try { $digest = [BitConverter]::ToString($hasher.ComputeHash($stream)).Replace('-', '') }
            finally { $hasher.Dispose() }
            if ($null -ne $Retain) {
                $Retain.Add($stream)
                $retained = $true
            }
            [ordered]@{ file = $name; role = $role; machine = ('0x{0:X4}' -f $machine); sha256 = $digest }
        } finally {
            $reader.Dispose()
        }
    } finally {
        if (!$retained) { $stream.Dispose() }
    }
}

function Assert-WangMsiPlainDir([string]$Path) {
    $full = [IO.Path]::GetFullPath($Path)
    if ($full -cnotmatch '^[A-Za-z]:\\') { throw 'MSI staging needs a local fully resolved directory' }
    $dir = Get-Item -LiteralPath $full -Force
    if ($dir -isnot [IO.DirectoryInfo] -or $dir.FullName -ine $full) {
        throw 'MSI staging directory identity changed'
    }
    for ($p = $dir; $null -ne $p; $p = $p.Parent) {
        if ($p.Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Refusing an MSI staging directory or ancestor that is a link'
        }
    }
    $dir
}

function New-WangMsiStage([string]$Root) {
    $parent = Assert-WangMsiPlainDir $Root
    $name = 'wang-msi-' + [guid]::NewGuid().ToString('N')
    $dir = Join-Path $parent.FullName $name
    # No -Force: claim a previously absent leaf, never reuse a directory.
    [void](New-Item -Path $dir -ItemType Directory -ErrorAction Stop)
    $verified = Assert-WangMsiPlainDir $dir
    if ($verified.Parent.FullName -ine $parent.FullName -or $verified.Name -cne $name) {
        throw 'MSI staging directory is not the owned child'
    }
    @{
        Directory = $verified.FullName
        Parent = $parent.FullName
        Name = $name
        Files = [System.Collections.Generic.List[string]]::new()
        Locks = [System.Collections.Generic.List[IO.FileStream]]::new()
    }
}

function Assert-WangMsiOwnedStage($Stage) {
    $dir = Assert-WangMsiPlainDir $Stage.Directory
    if ($dir.Name -cne $Stage.Name -or $dir.Parent.FullName -ine $Stage.Parent -or
        $dir.Name -cnotmatch '^wang-msi-[0-9a-f]{32}$') {
        throw 'MSI staging ownership no longer matches'
    }
    $dir
}

function Copy-WangMsiSealedPayload($Stage, [IO.FileStream]$InputHandle, $Receipt) {
    if ($Receipt.file -cnotin @('wang.exe', 'wang_host.dll')) { throw 'Unexpected MSI staged payload name' }
    $dir = Assert-WangMsiOwnedStage $Stage
    $path = Join-Path $dir.FullName $Receipt.file
    $dest = [IO.File]::Open($path, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try {
        $Stage.Files.Add($path)
        $InputHandle.Position = 0
        $InputHandle.CopyTo($dest)
        $dest.Flush($true)
    } finally {
        $dest.Dispose()
    }
    # WiX can read the staged payload. The lock rejects writes and deletion
    # through the entire bind; verify bytes while holding that same lock.
    $verified = Get-Item -LiteralPath $path -Force
    if ($verified -isnot [IO.FileInfo] -or $verified.FullName -ine $path -or
        ($verified.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'MSI staged payload is not the owned normal file'
    }
    $seal = [IO.File]::Open($path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $locked = $false
    try {
        $sha = [Security.Cryptography.SHA256]::Create()
        try { $digest = [BitConverter]::ToString($sha.ComputeHash($seal)).Replace('-', '') }
        finally { $sha.Dispose() }
        if ($digest -cne $Receipt.sha256) { throw 'MSI staged payload bytes differ from the checked stream' }
        $Stage.Locks.Add($seal)
        $locked = $true
    } finally {
        if (!$locked) { $seal.Dispose() }
    }
}

function Remove-WangMsiOwnedStage($Stage) {
    foreach ($seal in $Stage.Locks) { $seal.Dispose() }
    $dir = Assert-WangMsiOwnedStage $Stage
    foreach ($path in $Stage.Files) {
        $file = Get-Item -LiteralPath $path -Force
        if ($file -isnot [IO.FileInfo] -or $file.FullName -ine $path -or
            $file.Directory.FullName -ine $dir.FullName -or
            $file.Name -cnotin @('wang.exe', 'wang_host.dll') -or
            ($file.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'Refusing to remove a changed MSI staged payload path'
        }
        [IO.File]::Delete($file.FullName)
    }
    [IO.Directory]::Delete($dir.FullName, $false)
}

$repo = Split-Path -Parent $PSScriptRoot
Push-Location $repo
$payloadStreams = $null
$stage = $null
$operationError = $null
try {

    if ($PreflightOnly -and ([string]::IsNullOrWhiteSpace($SourceDir) -or [string]::IsNullOrWhiteSpace($Version))) {
        throw "-PreflightOnly requires explicit -SourceDir and -Version; it never invokes Cargo or WiX."
    }
    $target = if ($Arch -eq "arm64") { "aarch64-pc-windows-msvc" } else { "x86_64-pc-windows-msvc" }
    $machine = if ($Arch -eq "arm64") { [UInt16]0xAA64 } else { [UInt16]0x8664 }
    if ([string]::IsNullOrWhiteSpace($SourceDir)) {
        $SourceDir = if ($Arch -eq "arm64") { "target\aarch64-pc-windows-msvc\release" } else { "target\release" }
    }
    if (-not (Test-Path -LiteralPath $SourceDir -PathType Container)) {
        throw "MSI source directory not found: $SourceDir; build for $target or pass -SourceDir"
    }
    $source = (Resolve-Path -LiteralPath $SourceDir).ProviderPath
    if (!$PreflightOnly) { $payloadStreams = [System.Collections.Generic.List[IO.FileStream]]::new() }
    $payloads = @(
        Read-WangMsiPayload (Join-Path $source "wang.exe") $machine $false $payloadStreams
        Read-WangMsiPayload (Join-Path $source "wang_host.dll") $machine $true $payloadStreams
    )
    if ($PreflightOnly) {
        [ordered]@{
            format = 'wang-msi-inputs/1'
            version = $Version
            target = $target
            files = $payloads
        } | ConvertTo-Json -Depth 5 -Compress
        return
    }

    if ([string]::IsNullOrWhiteSpace($Version)) {
        $cargo = Join-Path $env:USERPROFILE ".cargo\bin\cargo.exe"
        if (-not (Test-Path -LiteralPath $cargo)) {
            $cargo = (Get-Command cargo -ErrorAction SilentlyContinue).Source
        }
        if (-not $cargo) { throw "cargo not found; install Rust or pass -Version" }
        $meta = & $cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
        $Version = ($meta.packages | Where-Object { $_.name -eq "wang-cli" }).version
    }
    if ([string]::IsNullOrWhiteSpace($Version)) {
        throw "cannot determine wang-cli version; pass -Version"
    }

    # WiX resolution order:
    #   1. -WixPath parameter
    #   2. WANG_WIX environment variable
    #   3. Portable tree under <repo>\tools\wix*\tools\net*\any\wix.exe
    #   4. wix.exe on PATH
    #   5. %USERPROFILE%\.dotnet\tools\wix.exe (dotnet tool install)
    #   6. Program Files WiX installs (v7 / v3.14)
    $wix = if ($PSBoundParameters.ContainsKey('WixPath') -or (Test-Path Env:WANG_WIX)) {
        $explicit = if ($PSBoundParameters.ContainsKey('WixPath')) { $WixPath } else { $env:WANG_WIX }
        if ([string]::IsNullOrWhiteSpace($explicit)) { throw 'Explicit WiX path is empty' }
        $tool = Get-Item -LiteralPath $explicit -ErrorAction Stop
        if ($tool -isnot [IO.FileInfo]) { throw 'Explicit WiX path must name a file' }
        $tool.FullName
    } else {
        $candidates = @(
            (Join-Path $env:USERPROFILE ".dotnet\tools\wix.exe"),
            "C:\Program Files\WiX Toolset v7.0\bin\wix.exe",
            "C:\Program Files\WiX Toolset v3.14\bin\wix.exe"
        )
        $onPath = (Get-Command wix.exe -ErrorAction SilentlyContinue).Source
        if ($onPath) { $candidates = @($onPath) + $candidates }
        $portable = Get-ChildItem -Path (Join-Path $repo "tools") -Recurse -Filter wix.exe -ErrorAction SilentlyContinue |
            Where-Object { $_.FullName -match "tools[\\/]wix[^\\/]*[\\/]tools[\\/]net[^\\/]*[\\/]" } |
            Select-Object -First 1 -ExpandProperty FullName
        if ($portable) { $candidates = @($portable) + $candidates }
        ($candidates | Where-Object { $_ -and (Test-Path -LiteralPath $_) } | Select-Object -First 1)
    }
    if (-not $wix) {
        throw "WiX not found. Fix it with one of:`n" +
              "  - set WANG_WIX to a wix.exe path, or pass -WixPath`n" +
              "  - dotnet tool install --global wix --version 5.0.2 (needs .NET SDK)`n" +
              "  - place a portable WiX 5 tree under <repo>\tools\wix5\tools\net6.0\any\wix.exe"
    }

    # A portable framework-dependent wix.exe needs a .NET runtime. If a portable
    # runtime lives next to it under <repo>\tools\dotnet*, point DOTNET_ROOT at it.
    $portableRoot = Join-Path $repo "tools"
    $portableRuntime = Get-ChildItem -Path $portableRoot -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like "dotnet*" -and (Test-Path (Join-Path $_.FullName "dotnet.exe")) } |
        Select-Object -First 1
    if ($portableRuntime -and -not $env:DOTNET_ROOT) {
        $env:DOTNET_ROOT = $portableRuntime.FullName
    }

    # Probe the wix binary actually starts; a missing .NET runtime fails here with
    # a launcher error rather than an obscure build failure later.
    $wixVersion = (& $wix --version 2>$null | Select-Object -First 1)
    if ($LASTEXITCODE -ne 0 -or -not $wixVersion) {
        throw "wix.exe did not start at $wix. Install the .NET runtime/SDK it targets, " +
              "or set WANG_WIX to a working wix.exe; a portable runtime can live under <repo>\tools\dotnet*."
    }

    New-Item -ItemType Directory -Force $OutDir | Out-Null
    $name = "wang-$Version-$target.msi"
    $out = Join-Path $OutDir $name

    if ([string]::IsNullOrWhiteSpace($env:LOCALAPPDATA)) {
        throw 'A local user profile is required for MSI payload staging'
    }
    $stage = New-WangMsiStage (Join-Path $env:LOCALAPPDATA 'Temp')
    for ($index = 0; $index -lt $payloads.Count; $index++) {
        Copy-WangMsiSealedPayload $stage $payloadStreams[$index] $payloads[$index]
    }
    $binderSource = (Assert-WangMsiOwnedStage $stage).FullName

    $wixArgs = @()
    $wixArgs += @(
        "build",
        "-arch", $Arch,
        "-d", "Version=$Version",
        "-d", "SourceDir=$binderSource",
        "deploy\wang.msi.wxs",
        "-o", $out
    )
    & $wix @wixArgs
    if ($LASTEXITCODE -ne 0) { throw "wix build failed (exit $LASTEXITCODE)" }

    $size = (Get-Item -LiteralPath $out).Length
    "{0} ({1:N2} MB)" -f $out, ($size / 1MB)
}
catch {
    $operationError = $_
    throw
}
finally {
    try {
        foreach ($stream in $payloadStreams) { $stream.Dispose() }
        if ($null -ne $stage) { Remove-WangMsiOwnedStage $stage }
    } catch {
        if ($null -eq $operationError) { throw }
        Write-Warning ("Could not clean owned MSI input staging: " + $_.Exception.Message)
    } finally {
        Pop-Location
    }
}
