# Dot-sourced by compile.ps1. Capture -Isolated runs with a source-only
# working directory and no tools on PATH. Only the outer gate invokes C tools.
function Test-WangRebuild {
    $inputRoot = Join-Path $work.FullName 'inputs'
    $goldens = @(Get-ChildItem -LiteralPath "$root/selfhost/cases" -Directory | Sort-Object Name)
    if ($goldens.Count -lt 17 -or 'case10_meta_interp' -notin $goldens.Name) { throw 'Incomplete interpreter fixtures' }
    $caseSources = foreach ($caseDir in $goldens) {
        foreach ($src in Get-ChildItem -LiteralPath $caseDir.FullName -Filter '*.wang' -File) {
            "selfhost/cases/$($caseDir.Name)/$($src.Name)"
        }
    }
    $sources = $projectSources + $toolSources + $caseSources + @(
        'selfhost/gates/fixtures/contracts/shape.wang',
        'selfhost/gates/fixtures/compiler/math.wang','selfhost/gates/fixtures/compiler/other.wang',
        'selfhost/gates/fixtures/objects/model.wang','selfhost/gates/fixtures/state/dep.wang'
    ) + $samples + $packages + @($suites.Values) + @($arrayBounds,$domainErrors)
    foreach ($source in ($sources | Sort-Object -Unique)) {
        $dest = Join-Path $inputRoot $source
        [void][IO.Directory]::CreateDirectory((Split-Path $dest))
        Copy-Item -LiteralPath (Join-Path $root $source) -Destination $dest
    }
    Set-Content -LiteralPath "$inputRoot/error.wang" -Value 'fn main() { let x: bool = 7; }'
    Set-Content -LiteralPath "$inputRoot/private.wang" -Value 'import "selfhost/gates/fixtures/objects/model.wang" as m; fn main() { m.create(0).hidden(); }'
    [IO.File]::WriteAllBytes("$inputRoot/bad-utf8.wang", [byte[]](0xf0,0x80,0x80,0x80))
    [void][IO.Directory]::CreateDirectory("$inputRoot/reject")
    Copy-Item -LiteralPath "$($work.FullName)/private.wang" -Destination "$inputRoot/reject/private.wang"
    $cases = [ordered]@{}
    foreach ($case in $bad.GetEnumerator()) {
        $file = "reject/case$($cases.Count).wang"
        Set-Content -LiteralPath "$inputRoot/$file" -Value $case.Value -Encoding utf8NoBOM
        $cases[$file] = $case.Key
    }
    Write-ProjectFailures $inputRoot
    if ($remote) { docker --context kiri cp $inputRoot "${KiriId}:$prefix/inputs" }

    $previous = $compiler
    foreach ($n in 1..3) {
        $c = "$log-stage$n.c"
        $binary = "$log-stage$n.bin"
        Capture $c @($previous,'selfhost/project/wang.toml','c','--stdlib',$stdlib) -Isolated
        if ($n -eq 1) {
            Capture "$log-entry.c" @($previous,'selfhost/compile.wang','c','--stdlib',$stdlib) -Isolated
            EqualBytes "$log-entry.c" $c
            $image = [IO.File]::ReadAllText($c)
            if ($image -notmatch 'static JNode \*hs_FsReadText\(' -or $image -notmatch 'static JNode \*hs_OsArgs\(' -or
                $image -match 'static Str fs_read\(|static JNode \*hs_Exec\(|static JNode \*hs_FsWriteText\(') {
                throw 'Compiler should rebuild using official fs/os without linking the writer or process launcher'
            }
        }
        if ($n -gt 1) { EqualBytes "$log-stage1.c" $c }
        Link $c
        $previous = "$prefix/gen$n$ext"
        if ($remote) {
            docker --context kiri exec $KiriId cp "$prefix/app" $previous
            docker --context kiri cp "${KiriId}:$previous" $binary
        } else {
            Copy-Item -LiteralPath "$prefix/app$ext" -Destination $previous
            Copy-Item -LiteralPath $previous -Destination $binary
        }
        if ($n -gt 1) { EqualBytes "$log-stage1.bin" $binary }
        "PASS generation $n C=$((Get-FileHash $c).Hash) executable=$((Get-FileHash $binary).Hash)"
    }

    Test-Projects $previous
    Test-DomainErrors $previous -Isolated
    foreach ($entry in $samples) {
        $key = if ($entry.StartsWith('examples/')) { [IO.Path]::GetFileNameWithoutExtension($entry) } else { Split-Path (Split-Path $entry -Parent) -Leaf }
        $sampleLinks = if ($entry -match '/(host|sourceprune)/') { $stdLinks } else { $links }
        Capture "$log-stage3-sample.c" (@($previous,$entry,'c') + $sampleLinks) -Isolated
        EqualBytes "$log-$key.c" "$log-stage3-sample.c"
        Link "$log-stage3-sample.c"
        if ($entry -like '*/structured/*') {
            Capture-Streams "$log-stage3-sample.txt" (@("$prefix/app$ext") + $arguments) -Isolated
            EqualBytes "$log-structured-ref.err" "$log-stage3-sample.txt.err"
        } else { Capture "$log-stage3-sample.txt" (@("$prefix/app$ext") + $arguments) -Isolated }
        EqualBytes "$log-$key-ref" "$log-stage3-sample.txt"
        "PASS stage 3 standalone compile + run: $entry"
    }
    Capture "$log-stage3-array.c" @($previous,$arrayBounds,'c') -Isolated
    EqualBytes "$log-array-bounds.c" "$log-stage3-array.c"
    Link "$log-stage3-array.c"
    foreach ($mode in $arrayCases) {
        $reason = if ($mode -eq 'pop') { 'pop from empty list' } else { 'out of bounds' }
        Capture "$log-stage3-array-run" @("$prefix/app$ext",$mode) $reason -Isolated
    }
    "PASS stage 3 rejected $($arrayCases.Count) invalid array operations"
    # The compiler being tested, not the native seed, builds both tools.
    Capture "$log-stage3-interpreter.c" @($previous,'selfhost/main.wang','c') -Isolated
    Link "$log-stage3-interpreter.c"
    foreach ($caseDir in $goldens) {
        $entry = "selfhost/cases/$($caseDir.Name)/input.wang"
        Capture "$log-interpreted" @("$prefix/app$ext",$entry) -Isolated
        $expected = [IO.File]::ReadAllText((Join-Path $caseDir.FullName 'expected.txt')).Trim()
        if ([IO.File]::ReadAllText("$log-interpreted").Trim() -cne $expected) {
            throw "Rebuilt interpreter mismatch: $entry"
        }
    }
    "PASS stage 3 built subset interpreter: $($goldens.Count) golden cases including meta-interpreter"
    Capture "$log-stage3-parser.c" @($previous,'selfhost/parse_only.wang','c') -Isolated
    Link "$log-stage3-parser.c"
    Capture "$log-stage3-summary" (@("$prefix/app$ext") + $toolSources) -Isolated
    EqualBytes "$log-summary-ref" "$log-stage3-summary"
    "PASS stage 3 built parser: $($toolSources.Count) summaries SHA256=$((Get-FileHash "$log-stage3-summary").Hash)"
    Get-Content -LiteralPath "$log-stage3-summary"
    foreach ($pair in $suites.GetEnumerator()) {
        $key = $pair.Key
        Capture "$log-stage3-test.c" @($previous,$pair.Value,'test-c','--stdlib',$stdlib) -Isolated
        EqualBytes "$log-$key-suite.c" "$log-stage3-test.c"
        Link "$log-stage3-test.c" -Vector:($key -like 'conformance-*')
        Capture "$log-stage3-test.txt" @("$prefix/app$ext") -Isolated -ChildFixture:($key -in 'native-fs','hosted-posix')
        $summary = [IO.File]::ReadAllText("$log-stage3-test.txt").Trim()
        if ($summary -cne [IO.File]::ReadAllText("$log-$key-suite-ref").Trim()) {
            throw "Stage 3 test mismatch: $key $summary"
        }
        "PASS stage 3 test $key : $summary [$($pair.Value)]"
    }
    # Alter only a copied package, leaving the caller and compiler untouched.
    # A baked-in package, skipped assertion or unconditional success fails here.
    $path = "$inputRoot/crates/wang-core/stdlib/binary.wang"
    $original = [IO.File]::ReadAllText($path)
    $mutated = $original.Replace('return read_field(data, offset, width, true, false);','return 0;')
    if ($mutated -ceq $original) { throw 'Missing package mutation target' }
    [IO.File]::WriteAllText($path, $mutated)
    if ($remote) { docker --context kiri cp $path "${KiriId}:$prefix/inputs/crates/wang-core/stdlib/binary.wang" }
    Capture "$log-mutated-suite.c" (@($previous,$suites.binary,'test-c') + $links) -Isolated
    Link "$log-mutated-suite.c"
    Capture "$log-mutated-output" @("$prefix/app$ext") 'field_vectors' -Isolated
    'PASS stage 3 source package mutation failed the correct assertion'
    Capture "$log-invalid" @($previous,'error.wang','ir') 'expected bool' -Isolated
    Capture "$log-private" @($previous,'private.wang','c') 'private method hidden' -Isolated
    Capture "$log-escape" @($previous,'../outside.wang','c') 'SandboxViolation' -Isolated
    Capture "$log-encoding" @($previous,'bad-utf8.wang','c') 'invalid source UTF-8' -Isolated
    'PASS stage 3 rejects type mismatch, private method, root escape and invalid UTF-8'
    foreach ($case in $cases.GetEnumerator()) {
        Capture "$log-stage3-neg" @($previous,$case.Key,'c') $case.Value -Isolated
    }
    "PASS stage 3 reproduced $($cases.Count) negative diagnostics with empty stdout"

    # Change only an isolated copy. A replayed C file cannot propagate this nonce.
    $probe = 'changed-' + [guid]::NewGuid().ToString('N')
    $main = Join-Path $inputRoot 'selfhost/compile.wang'
    $new = [IO.File]::ReadAllText($main).Replace('unknown output format', $probe)
    if (!$new.Contains($probe)) { throw 'Compiler mutation target not found' }
    [IO.File]::WriteAllText($main, $new)
    if ($remote) { docker --context kiri cp $main "${KiriId}:$prefix/inputs/selfhost/compile.wang" }
    Capture "$log-mutant.c" @($previous,'selfhost/compile.wang','c','--stdlib',$stdlib) -Isolated
    if ((Get-FileHash "$log-mutant.c").Hash -ceq (Get-FileHash "$log-stage1.c").Hash) { throw 'Source change ignored' }
    Link "$log-mutant.c"
    Capture "$log-probe" @("$prefix/app$ext",'examples/hello.wang','bad-mode') $probe -Isolated
    Capture "$log-mutant-next.c" @("$prefix/app$ext",'selfhost/compile.wang','c','--stdlib',$stdlib) -Isolated
    EqualBytes "$log-mutant.c" "$log-mutant-next.c"
    'PASS changed compiler propagates a fresh diagnostic and rebuilds itself'
}
