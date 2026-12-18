#requires -Version 7.4
# Check Markdown as data. Do not execute shell snippets from the documentation.
param([string]$Wang)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/..").Path
$files=@('README.md','README-cn.md') + @(
    Get-ChildItem -LiteralPath "$root/docs/i18n" -Filter 'README-*.md' -File | ForEach-Object { 'docs/i18n/'+$_.Name }
)
$version=([regex]::Match((Get-Content -Raw "$root/Cargo.toml"),'(?ms)^\[workspace\.package\]\s+version\s*=\s*"([^"]+)"')).Groups[1].Value
if (!$version -or $files.Count -lt 14) { throw 'Missing workspace version or locale' }
$blocks=$null
foreach ($path in $files) {
    $file=Join-Path $root $path
    $doc=[IO.File]::ReadAllText($file).ReplaceLineEndings([string][char]10)
    if (!$doc.Contains("**$version**")) { throw "Version mismatch: $path" }
    $nav=$doc.Split([char]10)[2]
    $local=$path.StartsWith('docs/')
    $testName=if ($local) { 'round_score' } else { 'mock_replaces_dependency' }
    $testDecl="fn[ \t]+${testName}\("
    $testExamples=@(
        [regex]::Matches($doc,'(?ms)^\x60{3}wang\n(.*?)^\x60{3}$') |
            ForEach-Object { $_.Groups[1].Value } |
            Where-Object { $_ -cmatch "(?m)^[ \t]*(?:@[A-Za-z]+[ \t]+)?$testDecl" }
    )
    if ($testExamples.Count -ne 1 -or
        $testExamples[0] -cnotmatch "(?m)^[ \t]*@Test(?:[ \t]+|[ \t]*\n[ \t]*)$testDecl" -or
        $testExamples[0] -cmatch '(?m)^[ \t]*@(test|skip)\b') {
        throw "Expected canonical @Test annotation in the runnable example: $path"
    }
    $targets=@()
    $links=if ($local) { $doc } else { $nav }
    foreach ($m in [regex]::Matches($links,'\]\(([^)]+)\)')) {
        $href=$m.Groups[1].Value
        if ($href.StartsWith('https://')) { continue }
        $dest=[IO.Path]::GetFullPath($href,(Split-Path $file))
        if (!(Test-Path -LiteralPath $dest)) { throw "Broken link in $path -> $href" }
        if (!$local -or $m.Index -lt ($doc.IndexOf($nav) + $nav.Length)) {
            $targets += [IO.Path]::GetRelativePath($root,$dest).Replace('\','/')
        }
    }
    $other=@($files | Where-Object { $_ -cne $path })
    if (Compare-Object $other $targets -CaseSensitive) { throw "Language menu mismatch: $path" }
    if (!$local) { continue }
    foreach ($word in '--input','--each','--strict','hot var','wang.lock','[experimental]','.wanglib','--backend native','--backend vm','int32x4') {
        if (!$doc.Contains($word)) { throw "$path missing $word" }
    }
    $snippets=@([regex]::Matches($doc,'(?ms)^\x60{3}(?:powershell|wang)\n(.*?)^\x60{3}$') | ForEach-Object { $_.Groups[1].Value })
    if ($snippets.Count -ne 7) { throw "Missing example in $path" }
    if (!$blocks) { $blocks=$snippets }
    if (($blocks -join [char]0) -cne ($snippets -join [char]0)) { throw "Example drift: $path" }
}
"Checked $($files.Count) editions, $($files.Count*($files.Count-1)) language switches, version $version"
if (!$Wang) { return }
$cli=(Resolve-Path -LiteralPath $Wang).Path
$PSNativeCommandUseErrorActionPreference=$true
Push-Location $root
try {
    $work=[IO.Directory]::CreateDirectory("$root/build/readme-$([guid]::NewGuid().ToString('N'))").FullName
    $hello=[IO.File]::ReadAllText("$root/examples/hello.wang").ReplaceLineEndings([string][char]10)
    if ($hello.TrimEnd() -cne $blocks[1].TrimEnd()) { throw 'hello.wang no longer matches' }
    if ((& $cli version) -cne "wang $version") { throw 'CLI version mismatch' }
    & $cli check examples/hello.wang
    if ((& $cli run examples/hello.wang) -cne 'hello wang, total = 10') { throw 'hello output mismatch' }
    [IO.File]::WriteAllText("$work/score.test.wang",$blocks[5])
    & $cli test "$work/score.test.wang" --strict
    & $cli test tests/conformance --group loops --strict -q -j 8
    & $cli format examples/hello.wang --check
    & $cli script --check scripts/wang-source-report.script.wang
    & $cli script scripts/wang-source-report.script.wang -- crates/wang-core/stdlib
    if ((& $cli script -e 'import datetime; datetime.is_leap_year(2028)') -cne 'true') { throw 'datetime mismatch' }
    if ((& $cli script -e 'let who = args[0]; "Hello, {who}!"' -- Wang) -cne 'Hello, Wang!') { throw 'args mismatch' }
    & "$PSScriptRoot/script-smoke.ps1" -Wang $cli
} finally { Pop-Location }
