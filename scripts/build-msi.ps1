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
function Read-WangMsiPayload([string]$Path, [UInt16]$ExpectedMachine, [bool]$IsDll) {
    $name = [IO.Path]::GetFileName($Path)
    if (-not [IO.File]::Exists($Path)) { throw "MSI payload missing: $name in $([IO.Path]::GetDirectoryName($Path))" }

    $stream = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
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
            [ordered]@{ file = $name; role = $role; machine = ('0x{0:X4}' -f $machine); sha256 = $digest }
        } finally {
            $reader.Dispose()
        }
    } finally {
        $stream.Dispose()
    }
}

$repo = Split-Path -Parent $PSScriptRoot
Push-Location $repo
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
    $payloads = @(
        Read-WangMsiPayload (Join-Path $source "wang.exe") $machine $false
        Read-WangMsiPayload (Join-Path $source "wang_host.dll") $machine $true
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
    #   3. wix.exe on PATH
    #   4. %USERPROFILE%\.dotnet\tools\wix.exe (dotnet tool install)
    #   5. Program Files WiX installs (v7 / v3.14)
    #   6. Portable tree under <repo>\tools\wix*\tools\net*\any\wix.exe
    $wix = if ($WixPath) {
        (Resolve-Path -LiteralPath $WixPath).Path
    } elseif ($env:WANG_WIX -and (Test-Path -LiteralPath $env:WANG_WIX)) {
        $env:WANG_WIX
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
    if (-not $wixVersion) {
        throw "wix.exe did not start at $wix. Install the .NET runtime/SDK it targets, " +
              "or set WANG_WIX to a working wix.exe; a portable runtime can live under <repo>\tools\dotnet*."
    }
    $wixMajor = 0
    if ($wixVersion -match "^(\d+)\.") { $wixMajor = [int]$Matches[1] }

    New-Item -ItemType Directory -Force $OutDir | Out-Null
    $name = "wang-$Version-$target.msi"
    $out = Join-Path $OutDir $name

    $wixArgs = @()
    $wixArgs += @(
        "build",
        "-arch", $Arch,
        "-d", "Version=$Version",
        "-d", "SourceDir=$source",
        "deploy\wang.msi.wxs",
        "-o", $out
    )
    & $wix @wixArgs
    if ($LASTEXITCODE -ne 0) { throw "wix build failed (exit $LASTEXITCODE)" }

    $size = (Get-Item -LiteralPath $out).Length
    "{0} ({1:N2} MB)" -f $out, ($size / 1MB)
}
finally {
    Pop-Location
}
