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
    [string]$SourceDir = "target\release",
    [string]$Version = "",
    [string]$OutDir = "dist",
    [string]$WixPath = ""
)

$ErrorActionPreference = "Stop"
$repo = Split-Path -Parent $PSScriptRoot
Push-Location $repo
try {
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

    $target = if ($Arch -eq "arm64") {
        "aarch64-pc-windows-msvc"
    } else {
        "x86_64-pc-windows-msvc"
    }

    $source = (Resolve-Path -LiteralPath $SourceDir).Path
    foreach ($file in @("wang.exe", "wang_host.dll")) {
        if (-not (Test-Path -LiteralPath (Join-Path $source $file))) {
            throw "$file not found in $source; build for $target first"
        }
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
    if ($wixMajor -ge 7) { $wixArgs += "--acceptEula" }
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
