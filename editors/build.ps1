#Requires -Version 7.4
param(
    [Parameter(Mandatory)] [string]$IdeHome,
    [string]$ReleaseTag
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$IdeHome = (Resolve-Path -LiteralPath $IdeHome).Path
Set-Location "$PSScriptRoot/.."
$root = $PWD.Path
$version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages.Where({ $_.name -eq 'wang-cli' })[0].version
if ($version -notmatch '^\d+\.\d+\.\d+$' -or ($ReleaseTag -and $ReleaseTag -cne "v$version")) {
    throw "Expected Wang release tag v$version, got $ReleaseTag"
}
$stage = "$root/target/editor-stage-$([guid]::NewGuid().ToString('N'))"
$out = "$root/build/editors/$version"
$ide = Get-Content "$IdeHome/product-info.json" -Raw | ConvertFrom-Json
Write-Host "Wang $version / $($ide.name) $($ide.version) ($($ide.buildNumber))"
$null = New-Item -ItemType Directory -Force -Path $stage, $out
function Pack([string]$folder, [string]$name, [string[]]$required) {
    $file = "$stage/$name"
    if ($folder) { [IO.Compression.ZipFile]::CreateFromDirectory($folder, $file) }
    $archive = [IO.Compression.ZipFile]::OpenRead($file)
    try {
        foreach ($entry in $required) {
            if (!$archive.GetEntry($entry).Length) { throw "Missing $entry in $name" }
        }
    } finally { $archive.Dispose() }
    Copy-Item -LiteralPath $file -Destination $out -Force
}

# Use the actual Wang CLI, not a separately reimplemented style.
cargo build -p wang-cli
$cli = (Resolve-Path "target/debug/$(if ($IsWindows) {'wang.exe'} else {'wang'})").Path
$env:CARGO_TARGET_DIR = "$root/target/editor-cargo"
$ts = "$root/editors/typescript"
cargo build --manifest-path "$ts/Cargo.toml" --release --target wasm32-unknown-unknown
npx --yes --package typescript@5.9.3 tsc "$ts/index.mts" --strict --declaration --target es2022 --module nodenext --outDir "$ts/dist"
Copy-Item "$env:CARGO_TARGET_DIR/wasm32-unknown-unknown/release/wang_language_api.wasm" "$ts/dist/wang.wasm"
node "$ts/test.mjs"
$null = New-Item -ItemType Directory -Path "$stage/typescript"
Copy-Item "$ts/dist", "$ts/README.md", "$ts/LICENSE" "$stage/typescript" -Recurse
$npm = Get-Content "$ts/package.json" -Raw | ConvertFrom-Json
$npm.version = $version
$npm | ConvertTo-Json -Depth 10 | Set-Content "$stage/typescript/package.json"
npm pack "$stage/typescript" --ignore-scripts --pack-destination $out
node editors/test-vscode.cjs $cli

# VS Code and Rider share the grammar, but Rider never executes extension.js.
$null = New-Item -ItemType Directory -Path "$stage/vscode"
foreach ($file in 'extension.js','language-configuration.json','LICENSE','README.md','syntaxes','.vscodeignore') {
    Copy-Item "editors/vscode/$file" "$stage/vscode" -Recurse
}
Copy-Item "$ts/dist" "$stage/vscode/language" -Recurse
$pkg = Get-Content editors/vscode/package.json -Raw | ConvertFrom-Json
$pkg.version = $version
$pkg | ConvertTo-Json -Depth 15 | Set-Content "$stage/vscode/package.json"
$vsix = "wang-lang-$version.vsix"
Push-Location "$stage/vscode"
try {
    npx --yes @vscode/vsce@3.9.2 package --no-dependencies --out "$stage/$vsix"
} finally { Pop-Location }
Pack '' $vsix @('extension/package.json', 'extension/extension.js', 'extension/syntaxes/wang.tmLanguage.json','extension/language/wang.wasm')

$plugin = "$stage/jetbrains/Wang"
$classes = "$stage/classes"
$null = New-Item -ItemType Directory -Path "$plugin/lib", "$plugin/bundle", "$classes/META-INF" -Force
Copy-Item "$stage/vscode/syntaxes", "$stage/vscode/language-configuration.json" "$plugin/bundle" -Recurse
$pkg.PSObject.Properties.Remove('main')
$pkg | ConvertTo-Json -Depth 15 | Set-Content "$plugin/bundle/package.json"
$xml = (Get-Content editors/jetbrains/META-INF/plugin.xml -Raw).Replace('@VERSION@', $version)
$xml | Set-Content "$classes/META-INF/plugin.xml"
$cp = @('lib/*','lib/modules/*','plugins/textmate-plugin/lib/*','plugins/textmate-plugin/lib/modules/*') |
    ForEach-Object { "$IdeHome/$_" }
$src = (Get-ChildItem editors/jetbrains/src/*.java).FullName
javac -proc:none --release 21 -encoding UTF-8 -classpath ($cp -join [IO.Path]::PathSeparator) -d $classes @src
jar --create --file "$plugin/lib/wang.jar" -C $classes .
javac -proc:none --release 21 -encoding UTF-8 -cp $classes -d $classes editors/jetbrains/test/FormatTest.java
java -cp $classes com.neko233.wang.FormatTest $cli
$zip = "wang-jetbrains-$version.zip"
Pack "$stage/jetbrains" $zip @('Wang/lib/wang.jar','Wang/bundle/package.json','Wang/bundle/syntaxes/wang.tmLanguage.json')
$descriptor = ([xml]$xml).'idea-plugin'
$download = "https://github.com/neko233-com/wang/releases/download/v$version/$zip"
@"
<plugins>
  <plugin id="$($descriptor.id)" url="$download" version="$version">
    <name>Wang</name>
    $($descriptor.'idea-version'.OuterXml)
  </plugin>
</plugins>
"@ | Set-Content "$out/updatePlugins.xml"

# OpenIDEA has its own plugin API. Keep the pinned SDK out of Wang's workspace.
$rev = '11134b72c0ec60a5fad7ae430f24840729e75158'
$sdk = "$root/target/openidea-sdk"
if (!(Test-Path "$sdk/$rev.ready")) {
    $archive = "$root/target/oi-sdk-$rev.zip"
    if (!(Test-Path $archive)) {
        Invoke-WebRequest "https://codeload.github.com/l0ng-ai/openidea/zip/$rev" -OutFile "$stage/sdk.zip"
        Copy-Item "$stage/sdk.zip" $archive
    }
    if ((Get-FileHash $archive).Hash -ne '7B4BD71263E07A937207439E07AEB814AB633AAB52B1379B651315B345E42CFD') { throw "Invalid OpenIDEA SDK archive: $archive" }
    $null = New-Item -ItemType Directory -Path $sdk -Force
    Expand-Archive -LiteralPath $archive -DestinationPath "$stage/sdk"
    Copy-Item "$stage/sdk/openidea-$rev/sdk" $sdk -Force -Recurse
    New-Item -ItemType File "$sdk/$rev.ready" | Out-Null
}
$env:CARGO_TARGET_DIR = "$root/target/editor-cargo"
$manifest = 'editors/openidea/Cargo.toml'
cargo test --manifest-path $manifest
cargo build --manifest-path $manifest --release --target wasm32-wasip2
$oi = "$stage/openidea"
$null = New-Item -ItemType Directory -Path $oi
(Get-Content editors/openidea/plugin.toml -Raw).Replace('@VERSION@', $version) | Set-Content "$oi/plugin.toml"
Copy-Item editors/openidea/languages $oi -Recurse
Copy-Item "$env:CARGO_TARGET_DIR/wasm32-wasip2/release/wang_openidea.wasm" "$oi/plugin.wasm"
Pack $oi "neko233-com.wang-$version.oiplugin" @('plugin.toml','plugin.wasm','languages/wang.toml')
Write-Host "Editor packages: $out"
