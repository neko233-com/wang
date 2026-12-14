#requires -Version 7.4
# Run from an interactive Windows terminal. Authentication belongs to OpenSSH.
param(
    [string]$ZigPath, [string]$KnownHosts, [string]$Fingerprint,
    [string]$MacPowerShellArchive, [switch]$PackageOnly
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows) { throw 'Run this launcher on Windows' }
Set-Location (Split-Path $PSScriptRoot)
$id = 'wang-' + [guid]::NewGuid().ToString('N')
$work = [IO.Directory]::CreateDirectory("$PWD/build/$id").FullName
"Windows report: $work"
$opts = @('-T','-o','StrictHostKeyChecking=yes','-o','PreferredAuthentications=password,publickey','-o','ConnectTimeout=10','-o','ServerAliveInterval=30')
# One connection only; never write the user's SSH settings.
$opts += @('-l','solarisneko')
if ($KnownHosts) {
    $keyFile = (Resolve-Path -LiteralPath $KnownHosts).Path
    $fp = @(ssh-keygen -lf $keyFile)
    if (!$Fingerprint -or $fp.Count -ne 1 -or $fp[0].Split(' ')[1] -cne $Fingerprint) { throw 'Untrusted host key' }
    $opts += @('-o',"UserKnownHostsFile=$keyFile",'-o','HostKeyAlgorithms=ssh-ed25519')
}
if ($ZigPath) {
    $env:WANG_ZIG=(Resolve-Path -LiteralPath $ZigPath).Path
    $env:WANG_ZIG_TARGET='x86_64-linux-musl'
    $env:CC_x86_64_unknown_linux_musl="$work/zig-cc.exe"
    $env:AR_x86_64_unknown_linux_musl="$work/zig-ar.exe"
    rustc scripts/zig-tool.rs -o $env:CC_x86_64_unknown_linux_musl
    Copy-Item $env:CC_x86_64_unknown_linux_musl $env:AR_x86_64_unknown_linux_musl
    $env:CFLAGS_x86_64_unknown_linux_musl='-fPIC'
    $env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER='rust-lld'
    $env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS='-C target-feature=+crt-static -C relocation-model=static'
}
$env:CARGO_PROFILE_DEV_DEBUG='0'
cargo build --locked -p wang-cli --target x86_64-unknown-linux-musl --target-dir target/kiri-check *> "$work/cargo.log"
$bin='target/kiri-check/x86_64-unknown-linux-musl/debug/wang'
$paths = @(git -c core.quotepath=false ls-files -co --exclude-standard -- crates examples tests selfhost tools/retention |
    Where-Object { $_ -cmatch '\.(rs|wang|toml|wasm|inc|c|h|hpp|asm|txt|json|wangformatignore)$' })
$paths += @('Cargo.toml','Cargo.lock','.cargo/config.toml','libraries/libraries.json',
    'examples/order_report/orders.yaml','examples/order_report/orders.csv',
    'scripts/mac-platform.ps1','scripts/script-smoke.ps1','scripts/verify-conformance.ps1',
    'scripts/generate-builtin-tests.ps1',
    'scripts/generate-conformance.ps1','scripts/verify-aot.ps1','scripts/json-field.script.wang',
    'scripts/wang-source-report.script.wang','benchmarks/script/run.ps1',
    'benchmarks/script/chart.ps1','benchmarks/script/task.ts','benchmarks/script/task.go',
    'benchmarks/script/task.rs',$bin)
foreach ($p in $paths) {
    $item = Get-Item -LiteralPath $p -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $p -match '[\r\n]|(^|/)\.\.(/|$)') { throw "Unsafe input: $p" }
}
$paths | Set-Content -LiteralPath "$work/files.txt" -Encoding utf8
$archive="$work/source.tar.gz"
tar -czf $archive -T "$work/files.txt"
$hash = (Get-FileHash $archive -Algorithm SHA256).Hash
"Package $hash ($($paths.Count) files)"
$portable = [bool]$MacPowerShellArchive
$runtimeDigest='3f52dfa9246041c054f5014f43662e0823c25ad4a0e61401c878ad15b7863e27'
if ($portable) {
    # Official PowerShell v7.7.1 osx-arm64 archive. Verify before sending or running.
    Copy-Item -LiteralPath $MacPowerShellArchive -Destination "$work/pwsh.tgz"
    if ((Get-FileHash "$work/pwsh.tgz").Hash -ne $runtimeDigest) { throw 'PowerShell archive SHA256 mismatch' }
    $archive="$work/transfer.tar"
    tar -cf $archive -C $work source.tar.gz pwsh.tgz
    'Verified temporary PowerShell 7.7.1 for macOS ARM64.'
}
if ($PackageOnly) { return }
$bootstrap=@'
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
if (!$IsMacOS -or (uname -sm) -cne 'Darwin arm64') { throw 'Expected Darwin arm64' }
$parent="$HOME/Desktop/C测试代码"
if (!(Test-Path -LiteralPath $parent -PathType Container)) { throw "Missing $parent" }
foreach ($dir in @("$HOME/Desktop",$parent)) {
    if ((Get-Item -LiteralPath $dir).LinkType) { throw 'Refusing linked parent' }
}
$name='__NAME__'
$target="$parent/$name"
if ($name -cnotmatch '^wang-[a-f0-9]{32}$') { throw 'Unsafe path' }
$portable = '__PORTABLE__' -eq 'True'
if ($portable) {
    if ($PSHOME -cne "$target/runtime" -or (Get-Item -LiteralPath $target).LinkType) { throw 'Unexpected runtime path' }
    $env:PATH = $PSHOME + ':' + $env:PATH
} else {
    $null = New-Item -Path $target -ItemType Directory
}
$owner = stat -f '%u:%i' $target
Write-Output "Authenticated Darwin arm64; staging $name"
try {
    Set-Location -LiteralPath $target
    if (!$portable) {
        $stream=[IO.File]::OpenWrite("$target/source.tar.gz")
        try { [Console]::OpenStandardInput().CopyTo($stream) } finally { $stream.Dispose() }
    }
    if ((Get-FileHash ./source.tar.gz).Hash -cne '__HASH__') { throw 'Upload checksum failed' }
    tar -xzf source.tar.gz
    & ./scripts/mac-platform.ps1 *>&1
} finally {
    Set-Location -LiteralPath $HOME
    $item=Get-Item -LiteralPath $target -Force
    if (!$item.LinkType -and $item.FullName -ceq $target -and (stat -f '%u:%i' $target) -ceq $owner -and $owner.Split(':')[0] -ceq (id -u)) {
        Remove-Item -LiteralPath $target -Recurse -Force
        Write-Output "Cleaned $name"
    } else { throw "Refusing cleanup of changed directory: $target" }
}
'@
$bootstrap=$bootstrap.Replace('__PORTABLE__',$portable.ToString())
$encoded=[Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($bootstrap.Replace('__NAME__',$id).Replace('__HASH__',$hash)))
$cmd="env PATH=/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin pwsh -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $encoded"
if ($portable) {
    # Only bootstrap pwsh with macOS system utilities. All verification and cleanup run in pwsh.
    $steps = @(
        'test "$(/usr/bin/uname -sm)" = "Darwin arm64"'
        'test ! -L "$HOME/Desktop"'
        'test ! -L "$HOME/Desktop/C测试代码"'
        'cd "$HOME/Desktop/C测试代码"'
        "/bin/mkdir -m 700 $id"
        "cd $id"
        '/usr/bin/tar -xf - source.tar.gz pwsh.tgz'
        "echo '$runtimeDigest  pwsh.tgz' | /usr/bin/shasum -a 256 -c -"
        '/bin/mkdir runtime'
        '/usr/bin/tar -xzf pwsh.tgz -C runtime'
        '/bin/chmod u+x runtime/pwsh'
        "exec /usr/bin/env PATH=/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin ./runtime/pwsh -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $encoded"
    )
    $cmd=$steps -join ' && '
}
$p=[Diagnostics.Process]::new()
$p.StartInfo.FileName=(Get-Command ssh.exe).Source
$p.StartInfo.UseShellExecute=$false
$p.StartInfo.RedirectStandardInput=$true
$p.StartInfo.RedirectStandardOutput=$true
foreach($arg in ($opts + @('wang-mac',$cmd))) { $p.StartInfo.ArgumentList.Add($arg) }
Write-Host 'Use the OpenSSH password prompt in this window. Input is hidden.'
$p.StartInfo.StandardOutputEncoding=[Text.UTF8Encoding]::new($false)
$log=[IO.StreamWriter]::new("$work/platform.log",$false,[Text.UTF8Encoding]::new($false))
$log.AutoFlush=$true
try {
    [void]$p.Start()
    $reader=$p.StandardOutput
    $src=[IO.File]::OpenRead($archive)
    try {
        $src.CopyTo($p.StandardInput.BaseStream)
    } catch [IO.IOException] {
        Write-Warning 'SSH closed during upload. Check the OpenSSH prompt, remote pwsh and host permissions.'
    } finally {
        $src.Dispose()
        $p.StandardInput.Close()
    }
    while ($null -ne ($line=$reader.ReadLine())) {
        $log.WriteLine($line)
        if ($line -match '^(BEGIN |PASS |FAIL |Authenticated |Cleaned |result:|native:|Darwin arm64|Linux x86_64)') { Write-Host $line }
    }
    $p.WaitForExit()
    $status=$p.ExitCode
    "SSH exit: $status" | Set-Content "$work/status.txt"
} finally { $log.Dispose(); $p.Dispose() }
$prefix='BENCHMARK_JSON '
$bench = @(Get-Content "$work/platform.log" | Where-Object { $_.StartsWith($prefix) })
if ($bench.Count -eq 1) {
    $bench[0].Substring($prefix.Length) | Set-Content "$work/samples.json" -Encoding utf8
    pwsh -NoProfile -File ./benchmarks/script/chart.ps1 -Samples "$work/samples.json"
}
Get-Content "$work/platform.log" -Tail 18 | Where-Object { !$_.StartsWith($prefix) }
if ($status -or $bench.Count -ne 1 -or !(Select-String -Quiet -SimpleMatch "Cleaned $id" "$work/platform.log") -or
    !(Select-String -Quiet -SimpleMatch 'PASS Kiri Linux x86_64' "$work/platform.log") -or
    !(Select-String -Quiet -SimpleMatch 'PASS Darwin native suite' "$work/platform.log")) {
    throw "Mac validation failed: $work"
}
'Darwin and Kiri gates passed.'
