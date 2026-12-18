#requires -Version 7.5
# Normal invocation: from a VS developer pwsh. -KiriId is for the disposable
# verify-hosted-linux container with the full suite already staged.
[CmdletBinding()]
param([string]$WangBin = './target/debug/wang.exe', [string]$KiriId, [switch]$WithLibraries, [switch]$WithProtocolLibraries, [switch]$Conformance)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$remote = [bool]$KiriId
if ($remote) {
    if ($KiriId -cnotmatch '^[0-9a-f]{64}$' -or
        (docker --context kiri inspect --format '{{.Name}}' $KiriId) -cnotmatch '^/wang-(hosted|runtime)-[a-f0-9]{32}$') {
        throw 'Expected the disposable Wang Kiri container'
    }
    $wang = '/tmp/wang'
    $front = '/tmp/suite/selfhost/compile.wang'
} else {
    $wang = (Resolve-Path -LiteralPath $WangBin).Path
    $front = Join-Path $root 'selfhost/compile.wang'
}
$work = [IO.Directory]::CreateTempSubdirectory('wang-compiler-')
$prefix = if ($remote) { "/tmp/suite/$($work.Name)" } else { $work.FullName }
$ext = if ($IsWindows -and !$remote) { '.exe' } else { '' }
$compiler = "$prefix/compile$ext"

function Capture([string]$Output, [string[]]$Command, [string]$Reject = '', [switch]$Isolated, [switch]$ChildFixture) {
    # Multiple assignment yields a scalar for a lone argument; splatting
    # that string would pass one argument per character to the interpreter.
    $exe = $Command[0]
    $rest = @($Command | Select-Object -Skip 1)
    $PSNativeCommandUseErrorActionPreference = $false
    $err = "$Output.err"
    # Native stdout goes to disk unmodified, not through Out-String.
    # Only the two trusted child-process fixtures may find pwsh/printf/cat.
    # The compiler always runs with tool search disabled during reconstruction.
    if ($ChildFixture -and (!$Isolated -or $exe -cne "$prefix/app$ext")) { throw 'Invalid child fixture' }
    if ($remote -and $Isolated) {
        $search = if ($ChildFixture) { '/bin:/usr/bin' } else { '/nonexistent' }
        docker --context kiri exec -w "$prefix/inputs" $KiriId timeout 120 env "PATH=$search" @Command > $Output 2> $err
    } elseif ($remote) {
        docker --context kiri exec $KiriId timeout 120 @Command > $Output 2> $err
    } elseif ($Isolated) {
        Push-Location -LiteralPath "$prefix/inputs"
        $oldPath = $env:PATH
        try {
            $env:PATH = if ($ChildFixture) { if ($IsWindows) { $PSHOME } else { '/bin:/usr/bin' } } else { '' }
            & $exe @rest > $Output 2> $err
        } finally {
            $env:PATH = $oldPath
            Pop-Location
        }
    } else {
        & $exe @rest > $Output 2> $err
    }
    $rc = $LASTEXITCODE
    $message = [IO.File]::ReadAllText($err)
    if ($Reject) {
        if ($rc -ne 1 -or !$message.Contains($Reject) -or (Get-Item -LiteralPath $Output).Length) {
            throw "Expected exit=1, empty stdout and '$Reject'; got $rc $message"
        }
    } elseif ($rc -ne 0) {
        throw "$exe exit=$rc $message"
    }
}
# Preserve raw bytes on both channels, including when pwsh would otherwise
# decode and re-encode native stderr. Never give the isolated app a tool path.
function Capture-Streams([string]$Output,[string[]]$Command,[switch]$Isolated) {
    $p = [Diagnostics.Process]::new()
    $si = $p.StartInfo
    $si.UseShellExecute = $false
    $si.CreateNoWindow = $true
    $si.RedirectStandardOutput = $true
    $si.RedirectStandardError = $true
    $si.WorkingDirectory = $root
    if ($remote) {
        $si.FileName = (Get-Command docker -CommandType Application | Select-Object -First 1).Source
        $args0 = @('--context','kiri','exec')
        if ($Isolated) { $args0 += @('-w',"$prefix/inputs") }
        $args0 += @($KiriId,'timeout','120')
        if ($Isolated) { $args0 += @('env','PATH=/nonexistent') }
        foreach ($arg in $args0 + $Command) { $si.ArgumentList.Add($arg) }
    } else {
        $si.FileName = $Command[0]
        if ($Isolated) {
            $si.WorkingDirectory = "$prefix/inputs"
            $si.Environment['PATH'] = ''
        }
        foreach ($arg in ($Command | Select-Object -Skip 1)) { $si.ArgumentList.Add($arg) }
    }
    $stdout = [IO.File]::Create($Output)
    $stderr = [IO.File]::Create("$Output.err")
    try {
        [void]$p.Start()
        $a = $p.StandardOutput.BaseStream.CopyToAsync($stdout)
        $b = $p.StandardError.BaseStream.CopyToAsync($stderr)
        if (!$p.WaitForExit(130000)) { $p.Kill($true); throw 'Log sample timeout' }
        $a.GetAwaiter().GetResult() | Out-Null
        $b.GetAwaiter().GetResult() | Out-Null
        if ($p.ExitCode -or !$stdout.Length -or !$stderr.Length) { throw "Expected two nonempty log streams, exit=$($p.ExitCode)" }
    } finally {
        $stdout.Dispose()
        $stderr.Dispose()
        $p.Dispose()
    }
}
function EqualBytes([string]$A, [string]$B) {
    if ((Get-FileHash $A).Hash -cne (Get-FileHash $B).Hash) { throw "Different bytes: $A vs $B" }
}
function Fixture([string]$Name, [string]$Body) {
    $local = Join-Path $work.FullName $Name
    Set-Content -LiteralPath $local -Value $Body -Encoding utf8NoBOM
    if ($remote) { docker --context kiri cp $local "${KiriId}:$prefix/$Name" }
}
function Link([string]$Source, [switch]$Vector) {
    # Large generated vector suites measure semantics, not optimizer quality.
    # Preserve the optimized rebuild and compact fixtures.
    $opt = if ($Vector) { '-O0' } else { '-O2' }
    if ($remote) {
        docker --context kiri cp $Source "${KiriId}:$prefix/app.c"
        docker --context kiri exec $KiriId gcc $opt -pthread -std=c11 -pedantic-errors -static "$prefix/app.c" -lm -o "$prefix/app"
        $kind = docker --context kiri exec $KiriId file "$prefix/app"
        if ($kind -notmatch 'x86-64.+(statically|static-pie) linked') { throw $kind }
    } elseif ($IsWindows) {
        Copy-Item -LiteralPath $Source -Destination "$prefix/app.c"
        $msOpt = if ($Vector) { '/Od' } else { '/O2' }
        cl /nologo $msOpt /Brepro /std:c11 /TC "/Fo:$prefix/app.obj" "/Fe:$prefix/app.exe" "$prefix/app.c" /link /Brepro /STACK:67108864 | Out-Null
    } else {
        cc $opt -pthread -std=c11 -pedantic-errors $Source -lm -o "$prefix/app"
    }
}

Push-Location $root
try {
    $log = Join-Path $work.FullName 'result'
    # Run the same side-effecting consumers through both host AOT paths.
    # Compare actual stdout streams; building the executables isn't sufficient.
    foreach ($case in @(
        @{ src = 'tests/json_paths.test.wang'; stem = 'json_paths_test' }
        @{ src = 'tests/replace_unicode.test.wang'; stem = 'replace_unicode_test' }
        @{ src = 'tests/channel_try.test.wang'; stem = 'channel_try_test' }
        @{ src = 'tests/bool_slot.test.wang'; stem = 'bool_slot_test' }
        @{ src = 'tests/string_alias.test.wang'; stem = 'string_alias_test' }
        @{ src = 'tests/eval_order.test.wang'; stem = 'eval_order_test' }
        @{ src = 'selfhost/gates/fixtures/buffers/main.wang'; stem = 'main' }
        @{ src = 'selfhost/gates/fixtures/arrays/main.wang'; stem = 'main' }
    )) {
        Capture "$log-ref" @($wang,'run',$case.src)
        Capture "$log-host-native-link" @($wang,'build-bin',$case.src,'--backend','native','--no-plugins','-o',"$prefix/host-native")
        Capture "$log-host-default-link" @($wang,'build',$case.src,'-o',"$prefix/host-default")
        foreach ($backend in 'native','default') {
            Capture "$log-host-$backend" @("$prefix/host-$backend/$($case.stem)$ext")
            EqualBytes "$log-ref" "$log-host-$backend"
        }
        "PASS VM/explicit native/default build $($case.src)"
    }
    . "$PSScriptRoot/json-input.ps1"
    Test-JsonInput
    $bounds = 'selfhost/gates/fixtures/substr_bounds/main.wang'
    Capture "$log-bounds-native-link" @($wang,'build-bin',$bounds,'--backend','native','--no-plugins','-o',"$prefix/bounds-native")
    Capture "$log-bounds-default-link" @($wang,'build',$bounds,'-o',"$prefix/bounds-default")
    foreach ($mode in 'start','length','past') {
        $reason = if ($mode -eq 'past') { 'substr start is out of bounds' } else { 'substr start and length must be non-negative' }
        Capture "$log-bounds-vm" @($wang,'run',$bounds,'--',$mode) $reason
        foreach ($backend in 'native','default') {
            Capture "$log-bounds-$backend" @("$prefix/bounds-$backend/main$ext",$mode) $reason
        }
        "PASS VM/explicit native/default build rejected Substr: $mode"
    }
    Capture "$log-build" @($wang, 'build-bin', $front, '--backend', 'native', '--no-plugins', '-o', $prefix)
    $arrayBounds = 'selfhost/gates/fixtures/array_bounds/main.wang'
    Capture "$log-array-native-link" @($wang,'build-bin',$arrayBounds,'--backend','native','--no-plugins','-o',"$prefix/array-native")
    Capture "$log-array-default-link" @($wang,'build',$arrayBounds,'-o',"$prefix/array-default")
    Capture "$log-array-bounds.c" @($compiler,$arrayBounds,'c')
    Link "$log-array-bounds.c"
    $arrayCases = 'read','write','get','set','insert','remove','pop'
    foreach ($mode in $arrayCases) {
        $reason = if ($mode -eq 'pop') { 'pop from empty list' } else { 'out of bounds' }
        Capture "$log-array-vm" @($wang,'run',$arrayBounds,'--',$mode) $reason
        foreach ($backend in 'native','default') {
            Capture "$log-array-$backend" @("$prefix/array-$backend/main$ext",$mode) $reason
        }
        Capture "$log-array-run" @("$prefix/app$ext",$mode) $reason
        "PASS VM/explicit native/default build/bootstrap rejected array: $mode"
    }
    . "$PSScriptRoot/domains.ps1"
    Test-DomainErrors $compiler
    $packages = @()
    $stdlib = 'crates/wang-core/stdlib'
    $links = @('--package','unused','absent.wang')
    $stdLinks = @('--stdlib',$stdlib)
    $suites = [ordered]@{}
    $catalog = Get-Content -LiteralPath (Join-Path $root 'libraries/libraries.json') -Raw | ConvertFrom-Json
    $bootstrapMap = [IO.File]::ReadAllLines((Join-Path $root 'selfhost/front/graph.wang'))
    foreach ($pkg in 'binary','stopwatch','cli','cron','datetime','server','sync','fs','os','io') {
        $rows = @($catalog.builtin_packages | Where-Object name -CEQ $pkg)
        if ($rows.Count -ne 1 -or $rows[0].source -cnotmatch '^crates/wang-core/stdlib/[A-Z][A-Za-z0-9]*\.wang$' -or
            $rows[0].tests -cnotmatch '^crates/wang-core/stdlib/tests/[A-Z][A-Za-z0-9]*\.test\.wang$') {
            throw "Invalid standard library catalogue paths: $pkg"
        }
        $path = $rows[0].source
        $expected = '    if (name == "{0}") {{ return "{1}"; }}' -f $pkg,[IO.Path]::GetFileName($path)
        if (@($bootstrapMap -ceq $expected).Count -ne 1) {
            throw "Bootstrap standard library filename does not match the catalogue: $pkg"
        }
        $packages += $path
        if ($pkg -notin 'fs','os') { $links += @('--package',$pkg,$path) }
        $suites[$pkg] = $rows[0].tests
        $folder = "crates/wang-core/stdlib/tests/$pkg"
        if (Test-Path -LiteralPath $folder) {
            foreach ($file in (Get-ChildItem -LiteralPath $folder -File -Filter '*.test.wang' | Sort-Object Name)) {
                $suites["$pkg-$($file.BaseName)"] = "$folder/$($file.Name)"
            }
        }
    }
    if ($suites.Count -lt 14) { throw 'Missing standard library test vectors' }
    $suites['bytes'] = "$stdlib/tests/Bytes.test.wang"
    $suites['mock'] = 'examples/mock.test.wang'
    $suites['mock-registry'] = 'tests/mock_registry.test.wang'
    $suites['global'] = "$stdlib/tests/Global.test.wang"
    $suites['math'] = "$stdlib/tests/Math.test.wang"
    $suites['log'] = "$stdlib/tests/Log.test.wang"
    $suites['ownership'] = "$stdlib/tests/Ownership.test.wang"
    $suites['ownership-arc'] = "$stdlib/tests/OwnershipArc.test.wang"
    $suites['ownership-scope'] = 'tests/selfhost_ownership_scope.test.wang'
    $suites['ptr'] = "$stdlib/tests/Ptr.test.wang"
    $suites['ptr-call'] = "$stdlib/tests/PtrCall.test.wang"
    $suites['native-pointer'] = 'tests/native-pointer.test.wang'
    $suites['pointer-text'] = 'tests/selfhost_pointer_text.test.wang'
    $suites['native-log'] = 'tests/native-log.test.wang'
    $suites['player-math'] = 'tests/player-math.test.wang'
    $suites['native-fs'] = 'tests/native-fs.test.wang'
    if ($remote -or $IsLinux) { $suites['hosted-posix'] = 'tests/hosted-posix.test.wang' }
    $suites['collections'] = 'tests/collection_parity.test.wang'
    $suites['eval-order'] = 'tests/eval_order.test.wang'
    $suites['integers'] = 'tests/integer-boundaries.test.wang'
    $suites['selfhost-compile'] = 'tests/selfhost_compile.test.wang'
    $suites['selfhost-graph'] = 'tests/selfhost_graph.test.wang'
    $suites['task'] = 'crates/wang-core/stdlib/tests/Task.test.wang'
    $suites['sync-notify'] = 'tests/sync-notify.test.wang'
    $suites['channel-try'] = 'tests/channel_try.test.wang'
    $suites['bool-slot'] = 'tests/bool_slot.test.wang'
    $suites['string-alias'] = 'tests/string_alias.test.wang'
    $suites['net'] = 'crates/wang-core/stdlib/tests/Net.test.wang'
    $suites['native-network'] = 'tests/native-network.test.wang'
    $suites['json-paths'] = 'tests/json_paths.test.wang'
    $suites['replace-unicode'] = 'tests/replace_unicode.test.wang'
    if ($Conformance) { Add-ConformanceSuites }
    $samples = 'selfhost/gates/fixtures/contracts/main.wang','examples/interface.wang',
        'selfhost/gates/fixtures/state/main.wang','selfhost/gates/fixtures/structured/main.wang',
        'selfhost/gates/fixtures/generic/main.wang','selfhost/gates/fixtures/host/main.wang','examples/generics.wang',
        'selfhost/gates/fixtures/parallel/main.wang','selfhost/gates/fixtures/json/main.wang','selfhost/gates/fixtures/domain/main.wang',
        'examples/hello.wang','selfhost/gates/fixtures/compiler/main.wang','selfhost/gates/fixtures/objects/main.wang',
        'selfhost/gates/fixtures/buffers/main.wang','selfhost/gates/fixtures/sourceprune/main.wang',
        'selfhost/gates/fixtures/arrays/main.wang','crates/wang-core/stdlib/tests/Binary.test.wang'
    $arguments = 'first', 'two words', '', '末尾'
    foreach ($entry in $samples) {
        $sampleLinks = if ($entry -match '/(host|sourceprune)/') { $stdLinks } else { $links }
        $streams = $entry -like '*/structured/*'
        if ($streams) { Capture-Streams "$log-ref" (@($wang,'run',$entry,'--') + $arguments) }
        else { Capture "$log-ref" (@($wang,'run',$entry,'--') + $arguments) }
        foreach ($format in 'ir','c') {
            Capture "$log-vm.$format" (@($wang,'run',$front,'--',$entry,$format) + $sampleLinks)
            Capture "$log-native.$format" (@($compiler,$entry,$format) + $sampleLinks)
            EqualBytes "$log-vm.$format" "$log-native.$format"
        }
        $ir = [IO.File]::ReadAllText("$log-native.ir")
        $source = [IO.File]::ReadAllText("$log-native.c")
        if (!$ir.StartsWith('wang-ir/1 entry ') -or !$source.Contains('int main(')) { throw 'Missing compiler output' }
        if ($entry -eq 'examples/hello.wang' -and $source -match 'fs_read|os_args|map_set|seq_new|seq_has_|ascii_case') {
            throw 'Unreachable runtime domain in hello'
        }
        if ($entry -like '*/compiler/*' -and ($ir.Contains('fn w2 ') -or $source.Contains(' w2(') -or
            $source.Contains('\x55\x4e\x52\x45\x41\x43\x48\x41\x42\x4c\x45'))) { throw 'Dead function emitted' }
        if ($entry -like '*/sourceprune/*' -and ($source -notmatch 'byte_get\(' -or
            $source -match 'byte_set\(|byte_decode\(|byte_encode\(|hex_data\(|now_ms\(|fs_read\(|seq_new\(|json_|JNode|queue_|str_replace|t_k256|math_iabs|net_|rpc_|job_launch|sx_table|ch_create|hs_|lg_|mock_|wp_|wl_|ow_(track|hold|alloc|pop|arc|rc)|g_w\d+|CreateProcessW|posix_spawn|pthread_|winsock2|sys/socket')) {
            throw 'Linked package not pruned by reachability'
        }
        if ($entry -like '*/host/*' -and ($source -notmatch 'hs_FsReadText\(' -or $source -match 'CreateProcessW|posix_spawn|static Str fs_read\(')) {
            throw 'Host source graph or process pruning mismatch'
        }
        Link "$log-native.c"
        if ($streams) {
            if ($source -notmatch 'lg_record\(' -or $source -match 'lg_Configure\(|hs_open\(|lg_append\(') {
                throw 'Console-only logger linked file support or omitted logging'
            }
            Capture-Streams "$log-run" (@("$prefix/app$ext") + $arguments)
            EqualBytes "$log-ref.err" "$log-run.err"
            Copy-Item -LiteralPath "$log-ref.err" -Destination "$log-structured-ref.err"
        } else { Capture "$log-run" (@("$prefix/app$ext") + $arguments) }
        EqualBytes "$log-ref" "$log-run"
        $key = if ($entry.StartsWith('examples/')) { [IO.Path]::GetFileNameWithoutExtension($entry) } else { Split-Path (Split-Path $entry -Parent) -Leaf }
        Copy-Item -LiteralPath "$log-ref" -Destination "$log-$key-ref"
        Copy-Item -LiteralPath "$log-native.c" -Destination "$log-$key.c"
        "PASS $entry IR=$((Get-FileHash "$log-native.ir").Hash) C=$((Get-FileHash "$log-native.c").Hash) stdout=$((Get-FileHash "$log-run").Hash)"
    }
    # The same real sources must work with or without a main. Compare
    # single-file test totals with the host, not a hand-written constant.
    foreach ($pair in $suites.GetEnumerator()) {
        $suite = $pair.Value
        $key = $pair.Key
        Capture "$log-$key-suite-ref" @($wang,'test',$suite,'--strict','-q')
        $expected = [IO.File]::ReadAllText("$log-$key-suite-ref").Trim()
        $hostSkips = if (($key -eq 'native-log' -and !$remote -and !$IsLinux) -or
            ($key -eq 'ptr-call' -and ($remote -or !$IsWindows))) { 1 } else { 0 }
        if ($expected -cnotmatch '^result: ([1-9][0-9]*) passed, ([0-9]+) skipped, 0 failed, ([1-9][0-9]*) total$' -or
            [int]$Matches[2] -ne $hostSkips -or [int]$Matches[1] + $hostSkips -ne [int]$Matches[3]) {
            throw "Expected nonempty host suite: $expected"
        }
        Capture "$log-$key-suite.c" (@($compiler,$suite,'test-c') + $stdLinks)
        if ($key -notlike '*-*.test') {
            Capture "$log-test-vm.c" (@($wang,'run',$front,'--',$suite,'test-c') + $stdLinks)
            EqualBytes "$log-test-vm.c" "$log-$key-suite.c"
        }
        $testCode = [IO.File]::ReadAllText("$log-$key-suite.c")
        if ($key -like 'conformance-*') { Test-VectorIdentities $suite $testCode }
        if ($key -like 'conformance-*' -and $suite -clike '*/codec/Json.test.wang' -and
            ($testCode -notmatch 'json_parse\(' -or $testCode -match 'json_remove\(|json_set\(|order_set\(|t_k256')) {
            throw 'Unexpected JSON decoder dependencies'
        }
        if ($key -like 'server-*.test' -and ($testCode -notmatch 'frame_' -or
            $testCode -match 'rpc_|net_|winsock2|sys/socket|pthread_')) {
            throw "Frame codec must not link the server: $key"
        }
        if ($key -like 'sync-*.test' -and ($testCode -notmatch 'sx_Atom' -or
            $testCode -match 'job_launch|ch_create|sx_MutexLock|sx_CondWait|net_|rpc_')) {
            throw "Atomic test linked unrelated runtime: $key"
        }
        if ($key -eq 'fs-segments.test' -and ($testCode -notmatch 'hs_FsNormalize' -or
            $testCode -match 'hs_FsRemove|hs_FsWriteText|hs_open\(|hs_Exec|posix_spawn|CreateProcessW')) {
            throw "Path operations linked unrelated IO"
        }
        if ($key -eq 'ownership' -and ($testCode -notmatch 'ow_alloc\(' -or $testCode -match 'job_launch\(|pthread_|CreateThread')) {
            throw 'Single-thread ownership linked tasks or lost arena support'
        }
        if ($key -eq 'native-pointer' -and ($testCode -notmatch 'wp_StoreI64\(' -or $testCode -match 'wl_load\(|dlopen\(|LoadLibraryW\(')) {
            throw 'Memory-only pointer suite linked loader or lost width helpers'
        }
        if ($key -eq 'net' -and ($testCode -notmatch 'net_recv_into\(' -or
            $testCode -match 'rpc_|frame_read|pthread_|net_recv_hex|decode_text')) {
            throw 'Unexpected dependencies in the binary socket path'
        }
        if ($key -eq 'cron' -and ($testCode -notmatch 'seq_has_i\(' -or $testCode -notmatch 'upper_ascii\(' -or $testCode -match 'lower_ascii\(|seq_remove\(')) {
            throw 'Unexpected runtime selection for cron'
        }
        if ($key -eq 'stopwatch' -and ($testCode -notmatch 'now_ms\(' -or $testCode -match 'byte_decode\(')) {
            throw 'Missing clock or unrelated byte decoder in stopwatch'
        }
        "PASS test discovery: $key ($expected)"
    }
    . "$PSScriptRoot/projects.ps1"
    $toolSources = 'lexer','parser','eval','modules','main','parse_only','compile','front/graph',
        'front/symbols','front/ir','front/check','back/c','front/intrinsics','back/runtime','front/manifest','back/json','back/codec','back/network','back/server','back/parallel','back/host','back/process','back/logging','back/foreign','back/ownership' |
        ForEach-Object { "selfhost/$_.wang" }
    Capture "$log-build-parser" @($wang,'build-bin','selfhost/parse_only.wang','--backend','native','--no-plugins','-o',"$prefix/parse-ref")
    Capture "$log-summary-ref" (@("$prefix/parse-ref/parse_only$ext") + $toolSources)
    if ([IO.File]::ReadAllLines("$log-summary-ref").Length -ne $toolSources.Count) { throw 'Incomplete parse reference' }
    # The file reader is sandboxed at the compiler process working directory.
    if (!$remote) { Set-Location -LiteralPath $work.FullName }
    Fixture 'private.wang' 'var secret: int = 4; fn hidden() -> int { return 1; }'
    $bad = [ordered]@{
        'expected own:arc, found own:rc' = 'fn worker(a: Arc<int>) {} fn main() { Task.Launch(worker, Rc.New(1)); }'
        'unsupported task payload own:rc' = 'fn worker(a: rc<int>) {} fn main() { Task.Launch(worker, Rc.New(1)); }'
        'unsupported ownership payload string' = 'fn f(x: Arc<string>) {} fn main() {}'
        'unsupported nested ownership handle' = 'fn main() { let xs: List<rc<int>> = List.New(); }'
        'unsupported ownership global' = 'let owner = Rc.New(1); fn main() {}'
        'unsupported foreign argument type string' = 'fn main() { Ptr.CallVoid(Ptr.Null(), "not a pointer"); }'
        'extern function has no library binding' = 'extern fn missing(); fn main() {}'
        'foreign call exceeds 8 floating-point arguments' = 'fn main() { Ptr.CallVoid(Ptr.Null(), 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0); }'
        'foreign call expects an address and up to 14 arguments' = 'fn main() { Ptr.CallVoid(Ptr.Null(), 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15); }'
        'expected named task target' = 'fn main() { Task.Launch(1); }'
        'private declaration hidden.hidden' = 'import "private.wang" as hidden; fn main() { Task.Launch(hidden.hidden); }'
        'wrong argument count for worker' = 'fn worker(i: int) {} fn main() { Task.Launch(worker); }'
        'worker.i: expected int64' = 'fn worker(i: int) {} fn main() { Task.Launch(worker, true); }'
        'unsupported task payload' = 'fn worker(q: List<int>) {} fn main() { let q: List<int> = List.New(); Task.Launch(worker, q); }'
        'unsupported worker operation Net' = 'fn op() { Net.Close(1); } fn worker() { op(); } fn main() { Task.Launch(worker); }'
        'unsupported channel payload' = 'fn bad(ch: Channel<json>) {} fn main() {}'
        'missing channel element type' = 'fn main() { let q = Channel.Create(1); }'
        'ch_send: expected bool' = 'fn main() { let q: Channel<bool> = Channel.Create(1); q.Send(1); }'
        'Channel.Select expects a channel array' = 'fn main() { Channel.Select([1]); }'
        'json_set: expected json' = 'fn main() { Json.Set(Json.Object(), "x", 1); }'
        'unsupported Json operation New' = 'fn main() { Json.New(); }'
        'queue_push: expected int64' = 'fn main() { let q: Queue<int> = Queue.New(); q.Push("x"); }'
        'wrong argument count for math_pow' = 'fn main() { Math.Pow(1); }'
        'str_replace: expected string' = 'fn main() { "a".Replace(1,"x"); }'
        'map_add_key: expected string' = 'fn main() { let a: Set<string> = Set.New(); a.Add(1); }'
        'map_default: expected int32' = 'fn main() { let a: Map<string, int32> = Map.New(); a.GetOr("k","x"); }'
        'unsupported collection key: json' = 'fn main() { let a: Set<json> = Set.New(); }'
        'unsupported read-only collection operation Set' = 'fn bad(a: ReadOnlyMap<int, bool>) { a.Set(1, true); } fn main() {}'
        'unsupported read-only collection operation Push' = 'fn bad(a: ReadOnlyList<string>) { a.Push("no"); } fn main() {}'
        'unsupported read-only collection operation Add' = 'fn bad(a: ReadOnlySet<int>) { a.Add(2); } fn main() {}'
        'duplicate type parameter' = 'fn bad<T,T>(x: T) -> T { return x; } fn main() {}'
        'conflicting type parameter' = 'fn bad<T>(x: T, y: T) -> T { return y; } fn main() { bad(1,"x"); }'
        'cannot infer type parameter' = 'fn bad<T>() {} fn main() { bad(); }'
        'generic class arity mismatch' = 'class Pair<T,U> { x: T; y: U; } fn bad(x: Pair<int>) {} fn main() {}'
        'unsupported worker operation Sys.Fs' = 'fn io_worker() { Sys.FsRemove("no"); } fn main() { Task.Launch(io_worker); }'
        'hs_FsWriteByteBuf expects' = 'fn main() { Sys.FsWriteByteBuf("x", "text"); }'
        'invalid unicode escape' = 'fn main() { let b = b"\u{d800}"; }'
        'unsupported attribute' = '@other fn main() {}'
        'byte_set: expected int32' = 'fn main() { let b = b"ok"; b[0] = false; }'
        'invalid indexed assignment' = 'fn main() { let s = "text"; s[0] = 0; }'
        'cannot infer empty array' = 'fn main() { let a = []; }'
        'array element: expected int32, found bool' = 'fn main() { let a = [1,true]; }'
        'array element: expected string' = 'fn main() { let a: [[string]] = [[],[3]]; }'
        'seq_set: expected int32' = 'fn main() { let a = [1]; a[0] = "wrong"; }'
        'seq_get: expected int64' = 'fn main() { let a = [1]; a[true]; }'
        'expected L:string, found A:string' = 'fn main() { let a: List<string> = "a".Split(","); }'
        'duplicate method' = 'class X { fn v() {} fn v() {} } fn main() {}'
        'duplicate field' = 'class X { v: bool; v: int; } fn main() {}'
        'unsupported floating remainder' = 'fn main() { let x = 3.0 % 1.0; }'
        'duplicate declaration f' = 'fn f() {} fn f() {} fn main() {}'
        'duplicate parameter a' = 'fn f(a: int, a: bool) {} fn main() {}'
        'private declaration m.hidden' = 'import "private.wang" as m; fn main() { m.hidden(); }'
        'net_send_bytes expects byte[] or memview' = 'fn main() { Net.TcpSendBytes(1, "text"); }'
        'net_connect: expected string' = 'fn unused() { Net.TcpConnect(2); } fn main() {}'
        'wrong argument count for net_recv_into' = 'fn main() { Net.TcpRecvInto(1, Bytes.New(1), 0); }'
        'unsupported net operation' = 'fn main() { Net.Missing(); }'
        'rpc_start: expected string' = 'fn main() { Sys.ServerStart(1, 2); }'
        'unknown declaration nope' = 'fn main() { nope(); }'
        'wrong argument count' = 'fn f(a: int) {} fn main() { f(); }'
        'expected int64, found bool' = 'fn f(a: int) {} fn main() { f(false); }'
        'missing return' = 'fn bad(a: bool) -> int { if (a) { return 1; } } fn main() {}'
        'return: expected bool' = 'fn bad() -> bool { return 1; } fn main() {}'
        'immutable binding' = 'fn main() { let a = 1; a = 2; }'
        'unknown local x' = 'fn main() { if (true) { let x = 1; } Io.Println(x); }'
        'if: expected bool' = 'fn main() { if (1) { return; } }'
        'loop control outside loop' = 'fn main() { break; }'
        'unsupported value type' = 'fn main() { let a: complex128 = 1; }'
        'immutable binding count' = 'let count: int = 1; fn main() { count = 2; }'
        'private declaration m.secret' = 'import "private.wang" as m; fn main() { Io.Println(m.secret); }'
        'unsupported worker operation global' = 'var total: int = 1; fn bump() { total += 1; } fn job() { bump(); } fn main() { Task.Launch(job); }'
        'unsupported worker operation Log' = 'fn job() { Log.Info("worker"); } fn main() { Task.Launch(job); }'
        'missing interface method' = 'interface I { fn f(); } class A implements I {} fn main() {}'
        'interface signature mismatch' = 'interface I { fn f(x: int) -> int; } class A implements I { fn f(x: bool) -> int { return 0; } } fn main() {}'
        'implements expects an interface' = 'class I {} class A implements I {} fn main() {}'
        'cannot construct interface' = 'interface I {} fn main() { let it = new I {}; }'
        'interface methods cannot have a body' = 'interface I { fn f() {} } fn main() {}'
        'generic interfaces not supported' = 'interface I<T> {} fn main() {}'
        'duplicate implemented interface' = 'interface I {} class A implements I, I {} fn main() {}'
        'unsupported worker operation Mock' = 'fn job() { Mock.Clear(); } fn main() { Task.Launch(job); }'
        'log template required' = 'fn main() { Log.Info(); }'
        'log template: expected string' = 'fn main() { Log.Debug(3); }'
        'missing exponent digits' = 'fn main() { let x = 3.5e+; }'
        'unsigned operand: expected uint64' = 'fn main() { let u: uint64 = 3; let n: int = 2; let x = u + n; }'
        'unresolved package kafka' = 'import kafka; fn main() {}'
        'integer literal does not fit in int8' = 'fn main() { let a: int8 = 128; }'
        'expected int8, found int64' = 'fn main() { let a: int = 2; let b: int8 = a; }'
        'integer literal out of range' = 'fn main() { Io.Println(9223372036854775808); }'
        'missing operator' = 'fn main() { let x = 1 2; }'
        'expected expression' = 'fn main() { let x = 1 + ; }'
        'unknown field' = 'class X { a: int; } fn main() { let x = new X { b: 1 }; }'
        'duplicate initializer' = 'class X { a: int; } fn main() { let x = new X { a: 1, a: 2 }; }'
        'missing field' = 'class X { a: int; } fn main() { let x = new X {}; }'
        'expected string, found int32' = 'fn main() { let a: List<string> = List.New(); a.Push(1); }'
        'expected bool, found string' = 'fn main() { let a: Map<string, bool> = Map.New(); a.Set("k","bad"); }'
        'unsupported package function fs.write_text' = 'import fs; fn main() { fs.write_text("a","b"); }'
        'unterminated raw string' = 'fn main() { Io.Println(r#"unfinished"); }'
    }
    foreach ($case in $bad.GetEnumerator()) {
        Fixture 'input.wang' $case.Value
        Capture "$log-neg-vm" @($wang,'run',$front,'--',"$prefix/input.wang",'c') $case.Key
        Capture "$log-neg-native" @($compiler,"$prefix/input.wang",'c') $case.Key
        "PASS rejected: $($case.Key)"
    }
    $runtimeBad = [ordered]@{
        'arena reference released' = 'let ar = Arena.Begin(); let old = ar.Alloc(1); ar.End(); old.Get();'
        'arena slot released' = 'let ar = Arena.Begin(); ar.End(); ar.Alloc(1);'
        'ptr.alloc: size must be a positive integer' = 'Ptr.Alloc(0);'
        'ptr: null pointer dereference' = 'Ptr.LoadU8(Ptr.Null());'
        'ptr.free: pointer not owned' = 'let p = Ptr.Alloc(8); Ptr.Free(p); Ptr.Free(p);'
        'ptr: access out of bounds' = 'let p = Ptr.Alloc(8); Ptr.LoadI32(Ptr.Add(p, 6));'
        'ptr.add: access out of bounds' = 'Ptr.Add(Ptr.Alloc(4), -1);'
        'ptr: dangling pointer' = 'let p = Ptr.Alloc(8); Ptr.Free(p); Ptr.LoadI64(p);'
        'ptr.call: null function pointer' = 'Ptr.CallI32(Ptr.Null());'
        'channel is closed for send' = 'let ch: Channel<int> = Channel.Create(1); ch.Close(); ch.Send(1);'
        'channel is closed for receive' = 'let ch: Channel<int> = Channel.Create(1); ch.Close(); ch.Receive();'
        'empty channel result' = 'let ch: Channel<int> = Channel.Create(1); Io.Println(ch.TryReceive() as int64);'
        'cancellation token was cancelled' = 'let t = Cancel.Token(); t.Cancel(); t.ThrowIfCancelled();'
        'map key not found' = 'let a: Map<string, int32> = Map.New(); a.Remove("missing");'
        '1 placeholder(s) {} but 0 argument(s)' = 'Log.Warn("missing \{}");'
        'is not registered' = 'Mock.Set("k", "v"); Mock.Clear(); Mock.Get("k");'
        'is not an integer' = 'Mock.Set("k", false); Mock.GetI64("k");'
        'is not a bool' = 'Mock.Set("k", 1); Mock.GetBool("k");'
        'is not a string' = 'Mock.Set("k", "v"); Mock.Set("k", true); Mock.Get("k");'
        'unknown log format' = 'Log.SetFormat("csv");'
        'unknown log appender' = 'Log.SetAppender("remote");'
        'unknown log level' = 'Log.SetLevel("verbose");'
        'log path not writable in sandbox' = 'Log.Configure("../outside.log","info",1,1); Log.Info("bad");'
        'division by zero' = 'var x: int = 0; Io.Println(1 / x);'
        'byte[] index -1 out of bounds' = 'let x = b"a"; x[-1] = 0;'
        'memview index 1 out of bounds' = 'let b = b"abc"; Io.Println(b.View().Sub(0, 1).Get(1));'
        'byte range out of bounds' = 'let b = b"abc"; b.Slice(2, 1);'
        'invalid UTF-8 in buffer' = 'Crypto.HexDecodeBytes("eda080").AsString();'
        'invalid hex digit' = 'Crypto.HexDecodeBytes("gx");'
        'odd hex length' = 'Crypto.HexDecodeBytes("a");'
        'invalid buffer length' = 'Bytes.New(-1);'
        'invalid integer' = 'ParseI64("9223372036854775808");'
        'non-ASCII case mapping' = '"ß".ToUpper();'
        'assertion failed' = 'AssertEq(b"a", b"b");'
    }
    foreach ($case in $runtimeBad.GetEnumerator()) {
        Fixture 'input.wang' ("fn main() { " + $case.Value + " }")
        Capture "$log-runtime.c" @($compiler,"$prefix/input.wang",'c')
        Link "$log-runtime.c"
        Capture "$log-runtime" @("$prefix/app$ext") $case.Key
        "PASS generated rejection: $($case.Key)"
    }
    Fixture 'input.wang' 'fn main() {}'
    Capture "$log-options" @($compiler,"$prefix/input.wang",'test-c') 'no @Test functions'
    Capture "$log-options" @($compiler,"$prefix/input.wang",'c','--package','fs','a.wang') 'reserved host package'
    Capture "$log-options" @($compiler,"$prefix/input.wang",'c','--package','x','a.wang','--package','x','b.wang') 'duplicate package link'
    Fixture 'input.wang' '@Test fn invalid(arg: int) {}'
    Capture "$log-options" @($compiler,"$prefix/input.wang",'test-c') 'expected @Test fn'
    Fixture 'input.wang' 'import again; fn main() {}'
    Capture "$log-options" @($compiler,"$prefix/input.wang",'c','--package','again',"$prefix/input.wang") 'import cycle:'
    'PASS link and test entry rejection'
    . "$PSScriptRoot/rebuild.ps1"
    Test-WangRebuild
} finally {
    Pop-Location
    $parent = [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath())
    if ((Split-Path $work.FullName -Parent) -ceq $parent -and $work.Name -like 'wang-compiler-*' -and
        !$work.LinkType -and (Resolve-Path -LiteralPath $work.FullName).Path -ceq $work.FullName) {
        Remove-Item -LiteralPath $work.FullName -Recurse -Force
    }
}
