#requires -Version 7.5
# Run from the configured musl cross-build environment. No repository mounts.
[CmdletBinding()]
param([switch]$Full, [string]$Libraries = '', [switch]$Conformance)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$root = Split-Path -Parent $PSScriptRoot
if ($Conformance -and !$Full) { throw '-Conformance requires -Full' }
if ($Libraries -and !$Full) { throw '-Libraries requires -Full' }
$name = 'wang-hosted-' + [guid]::NewGuid().ToString('N')
$id = $null
function Kiri { docker --context kiri @args }
function RunLinux { Kiri exec $id @args }
function Expect([string]$actual, [string]$expected) {
    if ($actual -cne $expected) { throw "Expected [$expected], got [$actual]" }
}
function Assert-StaticElf([string]$exe) {
    $kind = RunLinux file $exe
    if ($kind -cnotmatch 'ELF 64-bit LSB.+x86-64.+(statically|static-pie) linked') {
        throw "Expected a static Linux x86_64 ELF at ${exe}: $kind"
    }
}
function Read-ModuleReport([string]$outDir, [string]$stem, [string[]]$packages = @()) {
    $exe = "$outDir/$stem"
    Assert-StaticElf $exe
    $pack = (RunLinux cat "$outDir/wang.pack.json" | Out-String) | ConvertFrom-Json -AsHashtable
    $report = $pack.retention
    Expect $pack.format 'wang-pack/1'
    Expect $pack.target 'bin-aot'
    Expect $report.format 'wang-retention/1'
    Expect $report.granularity 'module'
    Expect $report.triple 'x86_64-unknown-linux-musl'
    Expect $report.image.file $stem
    $size = [long](RunLinux stat -c '%s' $exe)
    if ($size -le 0 -or $size -ne $report.image.bytes -or $report.image.appended_bytes -ne 0) {
        throw "Image size or appended host mismatch: $exe"
    }
    $ids = @{}
    foreach ($row in $report.modules) {
        if ($null -eq $row.id -or $ids.ContainsKey($row.id) -or !$row.file -or
            $row.state -cnotin 'included','excluded' -or $row.excluded -isnot [bool] -or
            $row.excluded -ne ($row.state -ceq 'excluded')) {
            throw "Invalid module decision in $exe"
        }
        $ids[$row.id] = $row
    }
    $entry = $ids[$pack.entry_module]
    if ($entry.file -cne "$stem.wang" -or $entry.state -cne 'included') {
        throw "Missing or excluded entry module: $exe"
    }
    foreach ($package in $packages) {
        $included = @($report.modules | Where-Object { $_.file -ceq "$package.wang" -and $_.state -ceq 'included' })
        if (!$included.Count) { throw "Missing required Wang module $package in $exe" }
    }
    return $report
}
function Get-HostedDomains([string]$exe) {
    # Aggregate visible ABI families. Never require one particular member,
    # function count, call path or the optional detailed retention tables.
    $names = @(RunLinux nm --defined-only --extern-only --format=posix $exe)
    if (!($names -cmatch '^wang_')) {
        throw "Cannot observe runtime domains in $exe (missing or stripped symbol table)"
    }
    $domains = foreach ($line in $names) {
        switch -CaseSensitive -Regex ($line) {
            '^wang_posix_(net|recv|send|socket)' { 'network' }
            '^wang_posix_server'                 { 'rpc' }
            '^wang_posix_fs'                     { 'files' }
            '^wang_posix_os'                     { 'os' }
            '^wang_posix_sync'                   { 'sync' }
            '^wang_linux_exec'                   { 'process' }
            '^wang_frame_'                       { 'frame' }
            '^wang_log_'                         { 'log' }
            '^wang_(ownership|arena_)'           { 'ownership' }
            '^wang_ptr_'                         { 'pointer' }
            '^wang_ffi_'                         { 'ffi' }
            '^wang_(win_|sys_dispatch)'          { 'unscoped' }
        }
    }
    $domains | Sort-Object -Unique
}
Push-Location $root
try {
    Kiri version --format '{{.Server.Version}}'
    Expect (Kiri run --rm --pull never --platform linux/amd64 alpine:3.20 uname -sm) 'Linux x86_64'
    cargo build --locked -p wang-cli --target x86_64-unknown-linux-musl --target-dir target/kiri-check
    $bin = (Resolve-Path './target/kiri-check/x86_64-unknown-linux-musl/debug/wang').Path
    $id = Kiri run -d --rm --pull never --platform linux/amd64 --name $name -w /tmp/suite alpine:3.20 sleep ($Conformance ? 1800 : 900)
    if ($id -notmatch '^[a-f0-9]{64}$') { throw 'Missing container ID' }
    Kiri cp $bin "${id}:/tmp/wang"
    RunLinux chmod 755 /tmp/wang
    $packages = @('gcc','musl-dev','binutils','file')
    if ($Full) { $packages += 'g++' }
    RunLinux apk --timeout 60 add --no-cache @packages
    Assert-StaticElf /tmp/wang
    $dir = Join-Path ([IO.Path]::GetTempPath()) $name
    $stage = New-Item -ItemType Directory -Path $dir
    # Do not decode/re-encode console output: compare each original stream.
    function CaptureLog([string[]]$Command) {
        $p = [Diagnostics.Process]::new()
        $p.StartInfo.FileName = (Get-Command docker -CommandType Application | Select-Object -First 1).Source
        $p.StartInfo.UseShellExecute = $false
        $p.StartInfo.CreateNoWindow = $true
        $p.StartInfo.RedirectStandardOutput = $p.StartInfo.RedirectStandardError = $true
        foreach ($arg in (@('--context','kiri','exec',$id,'timeout','10') + $Command)) {
            $p.StartInfo.ArgumentList.Add($arg)
        }
        $stdout = [IO.MemoryStream]::new()
        $stderr = [IO.MemoryStream]::new()
        try {
            [void]$p.Start()
            $readOut = $p.StandardOutput.BaseStream.CopyToAsync($stdout)
            $readErr = $p.StandardError.BaseStream.CopyToAsync($stderr)
            $p.WaitForExit()
            [Threading.Tasks.Task]::WaitAll(@($readOut, $readErr))
            if ($p.ExitCode -or !$stdout.Length -or !$stderr.Length) {
                throw "Log probe failed ($($p.ExitCode)): $([Text.Encoding]::UTF8.GetString($stderr.ToArray()))"
            }
            foreach ($stream in $stdout, $stderr) {
                [Convert]::ToBase64String($stream.ToArray())
            }
        } finally {
            $stdout.Dispose()
            $stderr.Dispose()
            $p.Dispose()
        }
    }
    $errors = [ordered]@{
        null_ptr = @('Ptr.LoadI32(Ptr.Null());', 'null pointer dereference')
        short_ptr = @('let p = Ptr.Alloc(2); Ptr.LoadI32(Ptr.Add(p, 1));', 'access out of bounds')
        double_free = @('let p = Ptr.Alloc(8); Ptr.Free(p); Ptr.Free(p);', 'pointer not owned by the allocator')
        offset_free = @('let p = Ptr.Alloc(8); Ptr.Free(Ptr.Add(p, 1));', 'pointer not owned by the allocator')
        missing_lib = @('Ptr.Resolve("wang-missing-probe.so", "no_symbol");', 'cannot open library "wang-missing-probe.so"')
        expired = @('let a = Arena.Begin(); let r: arenaref<int> = a.Alloc(42); a.End(); r.Get();', 'arena reference released', 'arena: frame has ended')
        log_args = @('Log.SetLevel("info"); Log.Info("no placeholder", 1);', 'placeholder(s)')
        stale = @('let a = Net.UdpBind("127.0.0.1:0"); Net.Close(a); let b = Net.UdpBind("127.0.0.1:0"); Net.Close(a);', 'unknown network handle')
        wrong = @('let a = Net.UdpBind("127.0.0.1:0"); Net.TcpSend(a, "x");', 'is not a TCP stream')
        listener = @('let a = Net.TcpListen("127.0.0.1:0"); Net.SetTimeout(a, 1);', 'does not support timeouts')
        timeout = @('let a = Net.UdpBind("127.0.0.1:0"); Net.SetTimeout(a, 30); Net.UdpRecv(a, 8);', 'udp recv on handle')
        window = @('let a = Net.UdpBind("127.0.0.1:0"); Net.UdpRecvInto(a, Bytes.New(2), 1, 2);', 'recv_into range 1..3 out of bounds (buffer length 2)')
        overflow = @('let a = Net.UdpBind("127.0.0.1:0"); Net.UdpRecvInto(a, Bytes.New(2), 9223372036854775807, 2);', 'recv_into range 9223372036854775807..9223372036854775809 out of bounds')
    }
    $src = [ordered]@{
        pointer = 'fn main() { let p = Ptr.Alloc(8); AssertEq(Ptr.LoadI64(p), 0); Ptr.Free(p); }'
        owners = 'fn main() { let a: rc<int> = Rc.New(42); AssertEq(a.Clone().Get(), 42); }'
        logger = 'fn main() { Log.SetClock(0); Log.SetAppender("console"); Log.Info("check"); }'
        clock = 'import os; fn main() { Assert(os.now_ms() > 0); Assert(os.monotonic_ms() >= 0); }'
        atom = 'import sync; fn main() { let a = sync.atomic_i64(7); AssertEq(a.add(3, "seq_cst"), 7); }'
        files = 'import fs; fn main() { fs.write_text_atomic("probe", "hi"); AssertEq(fs.read_text("probe"), "hi"); }'
        frame = 'import server; fn main() { let p = server.pack_i64(-42, 1); AssertEq(server.unpack_i64(p), -42); AssertEq(server.frame_len(server.frame(p)), 16); }'
        sysframe = 'fn main() { let p = Sys.ServerPackI64(-42, 1); AssertEq(Sys.ServerUnpackI64(p), -42); AssertEq(Sys.ServerFrameLen(Sys.ServerFrame(p)), 16); }'
        buffer = 'fn main() { let b = Bytes.New(3); b[1] = 35; AssertEq(b[1], 35); }'
        datagram = 'fn main() { let s = Net.UdpBind("127.0.0.1:0"); Net.UdpSendBytes(s, Net.LocalAddr(s), b"abc"); AssertEq(Net.UdpRecvInto(s, Bytes.New(3), 0, 3), 3); Net.Close(s); }'
        rpc = 'import server; fn main() { let s = server.bind("127.0.0.1:0"); let addr = server.addr(s); server.start(s, "echo"); let c = server.rpc_client(addr); AssertEq(c.call(b"echo"), b"echo"); server.shutdown(s, 0); AssertEq(server.count(s), 0); c.close(); Net.Close(Net.TcpListen(addr)); }'
    }
    foreach ($key in $errors.Keys) {
        $src[$key] = "fn main() { $($errors[$key][0]) }"
    }
    $marker = 'WANG_PRUNE_PROBE_' + [guid]::NewGuid().ToString('N')
    $src.extra = 'var flag: string = "' + $marker + '"; pub fn show() { Io.Println(flag); }'
    $src.kept = 'import "extra.wang" as extra; fn main() { Io.Println("kept"); }'
    $src.blocked = 'import "extra.wang" as extra; fn main() { extra.show(); }'
    foreach ($key in $src.Keys) {
        Set-Content -LiteralPath (Join-Path $dir "$key.wang") -Value $src[$key] -Encoding utf8NoBOM
    }
    foreach ($file in 'examples/Hello.wang', 'examples/ArgsSmoke.wang', 'tests/hosted-posix.test.wang', 'tests/sync-notify.test.wang', 'tests/native-network.test.wang', 'tests/native-log.test.wang') {
        Copy-Item -LiteralPath $file -Destination $dir
    }
    Kiri cp "$dir/." "${id}:/tmp/probes"
    Expect (RunLinux /tmp/wang run /tmp/probes/Hello.wang) 'hello wang, total = 10'
    # Compare linked ELF bytes, not the loaded-module count reported by the CLI.
    foreach ($variant in 'plain','trimmed') {
        $options = @('--backend','native')
        if ($variant -eq 'trimmed') { $options += '--prune=ExTra,json' }
        RunLinux /tmp/wang build-bin /tmp/probes/kept.wang --no-plugins -o "/tmp/$variant" @options
        $exe = "/tmp/$variant/kept"
        $report = Read-ModuleReport "/tmp/$variant" 'kept'
        $extra = @($report.modules | Where-Object { $_.file -ceq 'extra.wang' })
        $entry = $report.modules | Where-Object { $_.file -ceq 'kept.wang' }
        if ($extra.Count -ne 1 -or $extra[0].id -notin $entry.imports) {
            throw "Missing extra module dependency in $variant"
        }
        $expectedState = if ($variant -eq 'trimmed') { 'excluded' } else { 'included' }
        Expect $extra[0].state $expectedState
        Expect (RunLinux timeout 10 $exe) 'kept'
        $local = Join-Path $dir "$variant.elf"
        Kiri cp "${id}:$exe" $local
        $bytes = [IO.File]::ReadAllBytes($local)
        if ([BitConverter]::ToString($bytes,0,4) -cne '7F-45-4C-46' -or
            [Text.Encoding]::Latin1.GetString($bytes).Contains($marker) -ne ($variant -eq 'plain')) {
            throw "Unexpected ELF or module data in $variant"
        }
        "$variant extra=$expectedState bytes=$($bytes.Length)"
    }
    foreach ($module in 'extra','io') {
        $entry = if ($module -eq 'extra') { 'blocked' } else { 'kept' }
        try {
            $PSNativeCommandUseErrorActionPreference = $false
            $failure = RunLinux timeout 10 /tmp/wang build-bin "/tmp/probes/$entry.wang" --no-plugins "--prune=$module" -o /tmp/refused 2>&1 | Out-String
            $code = $LASTEXITCODE
        } finally {
            $PSNativeCommandUseErrorActionPreference = $true
        }
        if ($code -ne 1 -or !$failure.Contains(('`{0}` is pruned' -f $module))) { throw "Expected rejection of $module, got $code $failure" }
        RunLinux test ! -e "/tmp/refused/$entry"
    }
    'PASS native pruning: ELF marker removed, stdout unchanged, reachable module and builtin rejected'
    # Allowed domains are an upper bound. Successful behavior is required
    # below even if the linker inlines every entry of an allowed family.
    $domains = [ordered]@{
        pointer=@('pointer'); owners=@('ownership'); logger=@('log')
        clock=@('os'); atom=@('sync'); files=@('files')
        frame=@('frame'); sysframe=@('frame'); args_smoke=@('os'); hello=@(); buffer=@()
        datagram=@('network'); rpc=@('network','rpc','frame')
    }
    $requiredPackages = @{
        clock=@('os'); args_smoke=@('os'); files=@('fs'); atom=@('sync')
        frame=@('server','framing','binary'); rpc=@('server')
    }
    foreach ($key in $domains.Keys) {
        $outDir = "/tmp/hosted-$key"
        $stem = if ($key -ceq 'args_smoke') { 'ArgsSmoke' } elseif ($key -ceq 'hello') { 'Hello' } else { $key }
        RunLinux /tmp/wang build-bin "/tmp/probes/$stem.wang" --backend native --no-plugins -o $outDir
        $exe = "$outDir/$stem"
        $report = Read-ModuleReport $outDir $stem $requiredPackages[$key]
        $observed = @(Get-HostedDomains $exe)
        $unexpected = @($observed | Where-Object { $_ -cnotin $domains[$key] })
        if ($unexpected.Count) { throw "Unexpected runtime domains for ${key}: $unexpected" }
        if ($key -eq 'args_smoke') {
            $lines = RunLinux timeout 10 $exe plain 'a b' '' '中文'
            Expect ($lines -join '|') 'argc=4|argv[0]=plain|argv[1]=a b|argv[2]=|argv[3]=中文'
        } elseif ($key -eq 'hello') {
            Expect (RunLinux timeout 10 $exe) 'hello wang, total = 10'
        } else {
            RunLinux timeout 10 $exe
        }
        "PASS $key (static x86_64) bytes=$($report.image.bytes) observed=[$($observed -join ',')]"
    }
    $logFile = '/tmp/probes/native-log.test.wang'
    RunLinux /tmp/wang build-bin $logFile --backend native --no-plugins -o /tmp/output
    Assert-StaticElf /tmp/output/native-log_test
    $vm = CaptureLog @('/tmp/wang','run',$logFile)
    $native = CaptureLog @('/tmp/output/native-log_test')
    Expect $native[0] $vm[0]
    Expect $native[1] $vm[1]
    "PASS log console stdout/stderr byte parity"
    foreach ($key in $errors.Keys) {
        $file = "/tmp/probes/$key.wang"
        RunLinux /tmp/wang build-bin $file --backend native --no-plugins -o /tmp/output
        Assert-StaticElf "/tmp/output/$key"
        foreach ($mode in 'vm','native') {
            [string[]]$command = if ($mode -eq 'vm') { '/tmp/wang','run',$file } else { "/tmp/output/$key" }
            try {
                $PSNativeCommandUseErrorActionPreference = $false
                $diagnostic = RunLinux timeout 5 @command 2>&1 | Out-String
                $code = $LASTEXITCODE
            } finally {
                $PSNativeCommandUseErrorActionPreference = $true
            }
            $expected = if ($mode -eq 'native' -and $errors[$key].Count -gt 2) { $errors[$key][2] } else { $errors[$key][1] }
            if ($code -ne 1 -or !$diagnostic.Contains($expected)) {
                throw "$key ($mode) exit=$code $diagnostic"
            }
            "PASS $key ($mode) rejected: $expected"
        }
    }
    foreach ($file in 'hosted-posix', 'sync-notify', 'native-network', 'native-log') {
        RunLinux timeout 30 /tmp/wang test "/tmp/probes/$file.test.wang" --strict -q
        RunLinux timeout 30 /tmp/wang test "/tmp/probes/$file.test.wang" --strict --native -q
    }
    if ($Full) {
        $suite = Join-Path $dir 'suite'
        foreach ($tree in 'examples','tests','crates/wang-core/stdlib','selfhost') {
            foreach ($item in Get-ChildItem $tree -File -Recurse -Filter '*.wang') {
                $path = Join-Path $suite ([IO.Path]::GetRelativePath($root, $item.FullName))
                [void][IO.Directory]::CreateDirectory((Split-Path $path))
                Copy-Item -LiteralPath $item.FullName -Destination $path
            }
        }
        foreach ($project in 'project','gates/fixtures/project','gates/fixtures/project/inner',
                              'gates/fixtures/project/left','gates/fixtures/project/top','gates/fixtures/official') {
            $manifest = Get-Item -LiteralPath "$root/selfhost/$project/wang.toml"
            if ($manifest.LinkType) { throw "Linked manifest: $manifest" }
            $dest = Join-Path $suite "selfhost/$project/wang.toml"
            [void][IO.Directory]::CreateDirectory((Split-Path $dest))
            Copy-Item -LiteralPath $manifest.FullName -Destination $dest
        }
        # External worktrees are independent. Only stage explicitly selected
        # source and test files from catalogued paths, never credentials or .git.
        if ($Libraries) {
            $catalog = (Get-Content libraries/libraries.json -Raw | ConvertFrom-Json).libraries
            foreach ($lib in ($Libraries.Split(',') | Sort-Object -Unique)) {
                if ($lib -cnotmatch '^wang-[a-z0-9-]+$' -or "libraries/$lib" -cnotin $catalog.path) {
                    throw "Unknown library: $lib"
                }
                $src = Get-Item -LiteralPath "libraries/$lib"
                if ($src.LinkType) { throw "Linked checkout: $lib" }
                $manifest = Get-Item -LiteralPath "$($src.FullName)/wang.toml"
                $files = @($manifest)
                foreach ($part in 'src','tests') {
                    $folder = Get-Item -LiteralPath "$($src.FullName)/$part"
                    if ($folder.LinkType) { throw "Linked folder: $folder" }
                    $files += Get-ChildItem -LiteralPath $folder.FullName -File -Recurse -Filter '*.wang'
                }
                if (!($files.Name -like '*.test.wang')) { throw "No tests for $lib" }
                foreach ($item in $files) {
                    if ($item.LinkType) { throw "Linked source: $item" }
                    $dest = Join-Path $suite ([IO.Path]::GetRelativePath($root, $item.FullName))
                    [void][IO.Directory]::CreateDirectory((Split-Path $dest))
                    Copy-Item -LiteralPath $item.FullName -Destination $dest
                }
                "Staged $lib"
            }
        }
        Kiri cp "$suite/." "${id}:/tmp/suite"
        # Run discovery before the compiler gate creates isolated copies of
        # *.test.wang. Otherwise those tests would be counted a second time.
        RunLinux timeout 180 /tmp/wang test . --strict -q -j 8
        RunLinux timeout 360 /tmp/wang test . --strict --native -q -j 8
        $selected = $Libraries.Split(',')
        $withLibraries = 'wang-cache' -in $selected -and 'wang-guava' -in $selected
        $protocols = 'wang-mysql' -in $selected -and 'wang-redis' -in $selected
        & "$root/selfhost/gates/compile.ps1" -KiriId $id -WithLibraries:$withLibraries -WithProtocolLibraries:$protocols -Conformance:$Conformance
    }
} finally {
    Pop-Location
    try {
        if ($id -match '^[a-f0-9]{64}$' -and (Kiri inspect --format '{{.Name}}' $id) -ceq "/$name") {
            Kiri stop -t 1 $id | Out-Null
        }
    } finally {
        if ($stage -and (Resolve-Path -LiteralPath $stage.FullName).Path -ceq [IO.Path]::GetFullPath($dir) -and
            $stage.Name -ceq $name -and !$stage.LinkType) {
            Remove-Item -LiteralPath $stage.FullName -Recurse -Force
        }
    }
}
