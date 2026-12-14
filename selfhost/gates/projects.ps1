# Dot-sourced by compile.ps1 at repository root. Stage only named local inputs.
$fixture = 'selfhost/gates/fixtures/project'
$projectCases = @(@{dir=$fixture; stem='scoped-app'; expected='42'})
$projectSources = @('selfhost/project/wang.toml')
$projectTests = @()
$stdlib = 'crates/wang-core/stdlib'
$projectLibraries = @()
if ($WithLibraries) {
    $projectLibraries += 'libraries/wang-cache','libraries/wang-guava'
    $projectCases += @{dir='selfhost/gates/fixtures/official'; stem='cache-guava'; expected='actor_id'}
}
if ($WithProtocolLibraries) {
    $projectLibraries += 'libraries/wang-mysql','libraries/wang-redis'
}
if ($projectLibraries.Count) {
    foreach ($lib in $projectLibraries) {
        foreach ($part in $lib,"$lib/src","$lib/tests") {
            if ((Get-Item -LiteralPath $part).LinkType) { throw "Linked checkout: $part" }
        }
        $projectSources += "$lib/wang.toml","$lib/src/lib.wang"
        $tests = @(Get-ChildItem -LiteralPath "$lib/tests" -File -Filter '*.test.wang' | Sort-Object Name)
        if (!$tests.Count) { throw "Missing tests in $lib" }
        foreach ($file in $tests) {
            $projectSources += "$lib/tests/$($file.Name)"
            $projectTests += @{lib=$lib; entry="tests/$($file.Name)"}
        }
    }
}
foreach ($app in $projectCases) {
    foreach ($file in Get-ChildItem -LiteralPath $app.dir -File -Recurse) {
        if ($file.Name -eq 'wang.toml' -or $file.Extension -eq '.wang') {
            $projectSources += [IO.Path]::GetRelativePath($root,$file.FullName).Replace('\','/')
        }
    }
}
foreach ($path in $projectSources) {
    if ((Get-Item -LiteralPath $path).LinkType) { throw "Linked input: $path" }
}
foreach ($app in $projectCases) {
    $ref = "$log-project-$($app.stem)"
    $dir = $app.dir
    Capture "$ref.txt" @($wang,'run',$dir)
    if ([IO.File]::ReadAllText("$ref.txt").Trim() -cne $app.expected) { throw "Bad host result: $dir" }
    Capture "$ref-link" @($wang,'build-bin',$dir,'--backend','native','--no-plugins','-o',"$prefix/$($app.stem)")
    Capture "$ref-native" @("$prefix/$($app.stem)/$($app.stem)$ext")
    EqualBytes "$ref.txt" "$ref-native"
    Capture "$ref-vm.c" @($wang,'run',$front,'--',$dir,'c','--stdlib',$stdlib)
    Capture "$ref.c" @($compiler,"$dir/wang.toml",'c','--stdlib',$stdlib)
    EqualBytes "$ref-vm.c" "$ref.c"
    $code = [IO.File]::ReadAllText("$ref.c")
    if ($code -notmatch 'map_add_key\(' -or $code -match 'now_ms\(') { throw "Wrong runtime selection: $dir" }
}
foreach ($test in $projectTests) {
    $ref = "$log-lib-$(Split-Path $test.lib -Leaf)-$(Split-Path $test.entry -Leaf)"
    Capture "$ref.txt" @($wang,'test',"$($test.lib)/$($test.entry)",'--strict','-q')
    if ([IO.File]::ReadAllText("$ref.txt").Trim() -cnotmatch '^result: ([1-9][0-9]*) passed, 0 skipped, 0 failed, \1 total$') {
        throw "Invalid reference: $ref"
    }
    Capture "$ref.c" @($compiler,$test.lib,'test-c','--entry',$test.entry,'--stdlib',$stdlib)
}

function Write-ProjectFailures([string]$sandbox) {
    Set-Content "$sandbox/$fixture/forbidden.wang" 'fn dead() { Json.Order.New(); } fn main() {}'
    Set-Content "$sandbox/$fixture/thread.wang" 'fn worker() {} fn unused() { Task.Launch(worker); } fn main() {}'
    Set-Content "$sandbox/$fixture/queue.wang" 'fn unused(ch: Channel<int>) { ch.Close(); } fn main() {}'
    Set-Content "$sandbox/$fixture/socket.wang" 'fn unused() { Net.TcpListen("127.0.0.1:0"); } fn main() {}'
    Set-Content "$sandbox/$fixture/service.wang" 'fn unused() { Sys.ServerBind("127.0.0.1:0"); } fn main() {}'
    Set-Content "$sandbox/$fixture/dead.wang" 'fn unused() { Time.NowMs(); } fn main() {}'
    Set-Content "$sandbox/duplicate.toml" "[package]`nname='x'`nname='y'"
    Set-Content "$sandbox/hook.toml" "[package]`nname='x'`n[build]`nbefore='task.wang'"
    Set-Content "$sandbox/git.toml" "[package]`nname='x'`nentry='git.wang'`n[dependencies]`nremote={git='unavailable'}"
    Set-Content "$sandbox/git.wang" 'import remote; fn main() {}'
    Set-Content "$sandbox/globals.toml" "[package]`nname='x'`nentry='globals.wang'`n[modules]`nallow=['Io']"
    Set-Content "$sandbox/globals.wang" 'fn main() { Assert(true); }'
    Set-Content "$sandbox/duplicate-dep.toml" "[package]`nname='x'`n[dependencies]`nlib={path='a',path='b'}"
    Set-Content "$sandbox/unterminated.toml" "[package]`nname='unclosed"
    Set-Content "$sandbox/invalid-lib.toml" "[package]`nname='x'`nentry='invalid-lib.wang'"
    Set-Content "$sandbox/invalid-lib.wang" 'fn dead() { let incompatible: bool = 0; }'
    foreach ($node in 'one','two') {
        $dep = if ($node -eq 'one') { 'two' } else { 'one' }
        [void][IO.Directory]::CreateDirectory("$sandbox/$node")
        $manifest = "[package]`nname='$node'`nentry='lib.wang'`n[dependencies]`n$dep={path='../$dep'}"
        Set-Content "$sandbox/$node/wang.toml" $manifest
        Set-Content "$sandbox/$node/lib.wang" "import $dep; pub fn x() {}"
        if ($node -eq 'one') {
            Set-Content "$sandbox/one/restricted.toml" "$manifest`n[modules]`nallow=['two']"
        }
    }
}

function Test-Projects([string]$stage) {
    foreach ($app in $projectCases) {
        $ref = "$log-project-$($app.stem)"
        Capture "$ref-stage.c" @($stage,$app.dir,'c','--stdlib',$stdlib) -Isolated
        EqualBytes "$ref.c" "$ref-stage.c"
        Link "$ref-stage.c"
        Capture "$ref-stage.txt" @("$prefix/app$ext") -Isolated
        EqualBytes "$ref.txt" "$ref-stage.txt"
        "PASS project $($app.stem) VM/native/stage 3: $($app.expected)"
    }
    Capture "$log-small.c" @($stage,$fixture,'c','--stdlib',$stdlib,'--profile','small') -Isolated
    EqualBytes "$log-project-scoped-app.c" "$log-small.c"
    $denials = [ordered]@{
        'E_MODULE_DENIED: Task' = @($fixture,'check','--entry','thread.wang')
        'E_MODULE_DENIED: Channel' = @($fixture,'check','--entry','queue.wang')
        'E_MODULE_DENIED: Net' = @($fixture,'check','--entry','socket.wang')
        'E_MODULE_DENIED: Sys' = @($fixture,'check','--entry','service.wang')
        'E_MODULE_DENIED: Json' = @($fixture,'check','--entry','forbidden.wang')
        'E_MODULE_DENIED: Io' = @($fixture,'check','--stdlib',$stdlib,'--profile','quiet')
        'E_MODULE_DENIED: local' = @($fixture,'check','--stdlib',$stdlib,'--profile','isolated')
        'E_MODULE_DENIED: Time' = @($fixture,'check','--entry','dead.wang','--profile','small')
        'E_MODULE_DENIED: Assert' = @('globals.toml','check')
        'unknown profile' = @($fixture,'check','--profile','absent')
        'expected a .wang entry' = @($fixture,'check','--entry','wang.toml')
        'duplicate key package.name' = @('duplicate.toml','check')
        'unsupported section build' = @('hook.toml','check')
        'offline compiler cannot fetch git dependency remote' = @('git.toml','check')
        'ambiguous package link left' = @($fixture,'check','--package','left','git.wang')
        'duplicate dependency key path' = @('duplicate-dep.toml','check')
        'invalid control character' = @('unterminated.toml','check')
        'expected bool' = @('invalid-lib.toml','check')
        'import cycle:' = @('one','check')
        'E_MODULE_DENIED: one' = @('one/restricted.toml','check')
    }
    foreach ($failure in $denials.GetEnumerator()) {
        Capture "$log-policy" (@($stage) + $failure.Value) $failure.Key -Isolated
    }
    "PASS project rejections: $($denials.Count)"
    foreach ($lib in ($projectTests.lib | Sort-Object -Unique)) {
        Capture "$log-check" @($stage,$lib,'check','--stdlib',$stdlib) -Isolated
        if ([IO.File]::ReadAllText("$log-check").Trim() -cne 'check ok') { throw "Bad check: $lib" }
    }
    foreach ($test in $projectTests) {
        $ref = "$log-lib-$(Split-Path $test.lib -Leaf)-$(Split-Path $test.entry -Leaf)"
        Capture "$ref-stage.c" @($stage,$test.lib,'test-c','--entry',$test.entry,'--stdlib',$stdlib) -Isolated
        EqualBytes "$ref.c" "$ref-stage.c"
        Link "$ref-stage.c"
        Capture "$ref-stage.txt" @("$prefix/app$ext") -Isolated
        $summary = [IO.File]::ReadAllText("$ref-stage.txt").Trim()
        if ($summary -cne [IO.File]::ReadAllText("$ref.txt").Trim()) { throw "External test mismatch: $ref" }
        "PASS external $($test.lib)/$($test.entry): $summary"
    }
}
