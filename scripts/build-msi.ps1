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

    $wix = if ($WixPath) {
        (Resolve-Path -LiteralPath $WixPath).Path
    } else {
        Join-Path $env:USERPROFILE ".dotnet\tools\wix.exe"
    }
    if (-not (Test-Path -LiteralPath $wix)) {
        $dotnet = (Get-Command dotnet -ErrorAction SilentlyContinue).Source
        if (-not $dotnet) {
            throw "WiX not found and dotnet is not on PATH. Install .NET 8 SDK, then: dotnet tool install --global wix --version 5.0.2; or pass -WixPath to an existing wix.exe"
        }
        & $dotnet tool install --global wix --version 5.0.2
        if ($LASTEXITCODE -ne 0) { throw "dotnet tool install wix failed" }
    }

    New-Item -ItemType Directory -Force $OutDir | Out-Null
    $name = "wang-$Version-$target.msi"
    $out = Join-Path $OutDir $name
    & $wix build -arch $Arch `
        -d Version=$Version `
        -d SourceDir="$source" `
        deploy\wang.msi.wxs -o $out
    if ($LASTEXITCODE -ne 0) { throw "wix build failed" }

    $size = (Get-Item -LiteralPath $out).Length
    "{0} ({1:N2} MB)" -f $out, ($size / 1MB)
}
finally {
    Pop-Location
}
