# Build the offline Android playground APK.
#
# Usage:
#   .\scripts\build-apk.ps1
#   .\scripts\build-apk.ps1 -Jdk "C:\path\to\jdk-17" -AndroidSdk "C:\Android\Sdk"
#
# Requirements: JDK 17+, Android SDK platform 35 + build-tools 35.0.0.
# The script uses aapt2/javac/d8/zipalign/apksigner directly, so Gradle and
# network access are not needed at build time. The result is a debug-signed,
# side-loadable APK: dist\wang-playground.apk.
[CmdletBinding()]
param(
    [string]$WangExe = "",
    [string]$Jdk = "",
    [string]$AndroidSdk = "",
    [string]$OutDir = "",
    [switch]$SkipAssets
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not $WangExe) { $WangExe = Join-Path $root "target\debug\wang.exe" }
$appDir = Join-Path $root "mobile\android\playground"
$assetDir = Join-Path $appDir "assets\playground"
$buildDir = Join-Path $root "build\android"
$outDir = if ($OutDir) { $OutDir } else { Join-Path $root "dist" }
$finalApk = Join-Path $outDir "wang-playground.apk"

function Resolve-Jdk([string]$explicit) {
    $candidates = @(
        $explicit,
        $env:WANG_JDK,
        $env:JAVA_HOME,
        "C:\Program Files\Android\Android Studio\jbr",
        (Join-Path $env:LOCALAPPDATA "Programs\Android Studio\jbr")
    ) | Where-Object { $_ -and (Test-Path -LiteralPath (Join-Path $_ "bin\java.exe")) }
    if (-not $candidates) {
        throw "JDK not found. Pass -Jdk or set JAVA_HOME (JDK 17+)."
    }
    $first = $candidates | Select-Object -First 1
    return (Resolve-Path -LiteralPath $first).Path
}

function Resolve-AndroidSdk([string]$explicit) {
    $candidates = @(
        $explicit,
        $env:ANDROID_HOME,
        $env:ANDROID_SDK_ROOT,
        (Join-Path $env:LOCALAPPDATA "Android\Sdk")
    ) | Where-Object {
        $_ -and
        (Test-Path -LiteralPath (Join-Path $_ "platforms\android-35\android.jar")) -and
        (Test-Path -LiteralPath (Join-Path $_ "build-tools\35.0.0\aapt2.exe"))
    }
    if (-not $candidates) {
        throw "Android SDK 35 not found. Install platforms;android-35 and build-tools;35.0.0, or pass -AndroidSdk."
    }
    $first = $candidates | Select-Object -First 1
    return (Resolve-Path -LiteralPath $first).Path
}

$jdk = Resolve-Jdk $Jdk
$sdk = Resolve-AndroidSdk $AndroidSdk
$env:JAVA_HOME = $jdk
$env:PATH = "$jdk\bin;$sdk\build-tools\35.0.0;$sdk\platform-tools;$env:PATH"

$java = Join-Path $jdk "bin\java.exe"
$javac = Join-Path $jdk "bin\javac.exe"
$jar = Join-Path $jdk "bin\jar.exe"
$keytool = Join-Path $jdk "bin\keytool.exe"
$buildTools = Join-Path $sdk "build-tools\35.0.0"
$aapt2 = Join-Path $buildTools "aapt2.exe"
$d8 = Join-Path $buildTools "d8.bat"
$zipalign = Join-Path $buildTools "zipalign.exe"
$apksigner = Join-Path $buildTools "apksigner.bat"
$androidJar = Join-Path $sdk "platforms\android-35\android.jar"

if (-not $SkipAssets) {
    Write-Host "[apk] preparing wasm playground assets" -ForegroundColor Cyan
    if (Test-Path -LiteralPath $assetDir) { Remove-Item -LiteralPath $assetDir -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $assetDir | Out-Null

    if (Test-Path -LiteralPath $WangExe) {
        & $WangExe build (Join-Path $root "examples\tour.wang") --target wasm -o $assetDir
        if ($LASTEXITCODE -ne 0) { throw "wang build --target wasm failed" }
    } else {
        # Fresh clone: reuse the committed website playground instead of
        # requiring a Rust build first.
        $sitePlayground = Join-Path $root "site\playground"
        foreach ($file in @("index.html", "wang_wasm.wasm", "bundle.json")) {
            if (-not (Test-Path -LiteralPath (Join-Path $sitePlayground $file))) {
                throw "missing $file in site\playground; build the site or pass -WangExe"
            }
            Copy-Item (Join-Path $sitePlayground $file) $assetDir -Force
        }
        $index = Join-Path $assetDir "index.html"
        $html = Get-Content -LiteralPath $index -Raw
        $html = $html -replace '(?s)<style id="wang-site-back-style">.*?</style>\s*<a id="wang-site-back"[^>]*>.*?</a>', ''
        Set-Content -LiteralPath $index -Value $html -Encoding UTF8 -NoNewline
    }

    $hlDir = Join-Path $assetDir "assets"
    New-Item -ItemType Directory -Force -Path $hlDir | Out-Null
    Copy-Item (Join-Path $root "site\assets\wang-highlight.css") $hlDir -Force
    Copy-Item (Join-Path $root "site\assets\wang-highlight.js") $hlDir -Force

    # The website serves /assets/* from the domain root; inside the APK the
    # playground owns a prefix. Keep the page self-contained.
    $index = Join-Path $assetDir "index.html"
    $html = Get-Content -LiteralPath $index -Raw
    $html = $html.Replace('href="/assets/wang-highlight.css"', 'href="assets/wang-highlight.css"')
    $html = $html.Replace('src="/assets/wang-highlight.js"', 'src="assets/wang-highlight.js"')
    Set-Content -LiteralPath $index -Value $html -Encoding UTF8 -NoNewline

    $wasm = Join-Path $assetDir "wang_wasm.wasm"
    if (-not (Test-Path -LiteralPath $wasm)) { throw "missing generated $wasm" }
}

if (-not (Test-Path -LiteralPath (Join-Path $assetDir "index.html"))) {
    throw "missing playground assets; rerun without -SkipAssets"
}

Write-Host "[apk] compiling resources" -ForegroundColor Cyan
if (Test-Path -LiteralPath $buildDir) { Remove-Item -LiteralPath $buildDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $buildDir, $outDir | Out-Null

$compiledRes = Join-Path $buildDir "resources.zip"
$genDir = Join-Path $buildDir "gen"
New-Item -ItemType Directory -Force -Path $genDir | Out-Null
& $aapt2 compile --dir (Join-Path $appDir "res") -o $compiledRes
if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }

$unsigned = Join-Path $buildDir "unsigned.apk"
& $aapt2 link -o $unsigned -I $androidJar --manifest (Join-Path $appDir "AndroidManifest.xml") `
    -R $compiledRes --java $genDir --min-sdk-version 26 --target-sdk-version 35 `
    --version-code 1 --version-name "0.1.0" --auto-add-overlay
if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed" }

Write-Host "[apk] compiling Java" -ForegroundColor Cyan
$classesDir = Join-Path $buildDir "classes"
New-Item -ItemType Directory -Force -Path $classesDir | Out-Null
$sources = @(
    (Join-Path $appDir "src\com\neko233\wang\playground\MainActivity.java")
)
$sources += Get-ChildItem -LiteralPath $genDir -Recurse -Filter R.java | ForEach-Object { $_.FullName }
& $javac -encoding UTF-8 -source 8 -target 8 -Xlint:-options -classpath $androidJar -d $classesDir $sources
if ($LASTEXITCODE -ne 0) { throw "javac failed" }

Write-Host "[apk] dexing" -ForegroundColor Cyan
$dexDir = Join-Path $buildDir "dex"
New-Item -ItemType Directory -Force -Path $dexDir | Out-Null
$classFiles = Get-ChildItem -LiteralPath $classesDir -Recurse -Filter *.class | ForEach-Object { $_.FullName }
& $d8 --release --min-api 26 --lib $androidJar --output $dexDir $classFiles
if ($LASTEXITCODE -ne 0) { throw "d8 failed" }

Write-Host "[apk] assembling APK" -ForegroundColor Cyan
$assembled = Join-Path $buildDir "assembled.apk"
if (Test-Path -LiteralPath $assembled) { Remove-Item -LiteralPath $assembled -Force }
$sourceArchive = [System.IO.Compression.ZipFile]::OpenRead($unsigned)
$targetArchive = [System.IO.Compression.ZipFile]::Open($assembled, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($entry in $sourceArchive.Entries) {
        if ($entry.FullName -eq "classes.dex") { continue }
        $name = $entry.FullName.Replace('\', '/')
        $level = if ($name -eq "resources.arsc") {
            [System.IO.Compression.CompressionLevel]::NoCompression
        } else {
            [System.IO.Compression.CompressionLevel]::Optimal
        }
        $copy = $targetArchive.CreateEntry($name, $level)
        $input = $entry.Open()
        $output = $copy.Open()
        try { $input.CopyTo($output) } finally { $output.Dispose(); $input.Dispose() }
    }

    $dexEntry = $targetArchive.CreateEntry("classes.dex", [System.IO.Compression.CompressionLevel]::NoCompression)
    $dexInput = [System.IO.File]::OpenRead((Join-Path $dexDir "classes.dex"))
    $dexOutput = $dexEntry.Open()
    try { $dexInput.CopyTo($dexOutput) } finally { $dexOutput.Dispose(); $dexInput.Dispose() }

    # aapt2 35 on Windows stores -A entries with backslashes, which AssetManager
    # cannot open. Add the asset tree ourselves with forward-slash ZIP names.
    $assetRoot = Join-Path $appDir "assets"
    Get-ChildItem -LiteralPath $assetRoot -Recurse -File | ForEach-Object {
        $relative = $_.FullName.Substring($assetRoot.Length + 1).Replace('\', '/')
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $targetArchive,
            $_.FullName,
            "assets/" + $relative,
            [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
    }
} finally {
    $sourceArchive.Dispose()
    $targetArchive.Dispose()
}

$aligned = Join-Path $buildDir "aligned.apk"
& $zipalign -f 4 $assembled $aligned
if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }

$keystore = Join-Path $root "build\wang-debug.keystore"
if (-not (Test-Path -LiteralPath (Split-Path -Parent $keystore))) {
    New-Item -ItemType Directory -Force -Path (Split-Path -Parent $keystore) | Out-Null
}
if (-not (Test-Path -LiteralPath $keystore)) {
    & $keytool -genkeypair -keystore $keystore -storepass android -alias androiddebugkey `
        -keypass android -dname "CN=Android Debug,O=Android,C=US" -keyalg RSA -keysize 2048 `
        -validity 10000 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "keytool failed" }
}

if (Test-Path -LiteralPath $finalApk) { Remove-Item -LiteralPath $finalApk -Force }
& $apksigner sign --ks $keystore --ks-pass pass:android --key-pass pass:android --out $finalApk $aligned
if ($LASTEXITCODE -ne 0) { throw "apksigner sign failed" }
& $apksigner verify --verbose $finalApk
if ($LASTEXITCODE -ne 0) { throw "apksigner verify failed" }

$size = (Get-Item -LiteralPath $finalApk).Length
$mb = [math]::Round($size / 1MB, 2)
if ($mb -lt 0.01) { $mb = 0.01 }
Write-Host ("[apk] ready: {0} ({1:N2} MB)" -f $finalApk, $mb) -ForegroundColor Green
Write-Output $finalApk
