# Wang Windows x64 编译器 MSI：本地只读验收

2026-12-14，Windows x64 MSVC，源码提交 `4b341e1bccac205846e00034a3321882f3e52a8a`。这是 [distribution](../../openspec/specs/distribution/spec.md) R5/R10 的一项本地证据，不替代安装或发布门禁。使用由当前源码构建的 debug CLI 和宿主，不使用已安装的 Wang。

## 实测

- 工具：官方 [NuGet WiX 5.0.2](https://www.nuget.org/packages/wix/5.0.2)，实际版本 `5.0.2+aa65968c419420d32e3e1b647aea0082f5ca5b78`。`dotnet nuget verify --all` 验证了带时间戳的 WiX Toolset (.NET Foundation) 作者签名及 NuGet.org Repository by Microsoft 副署。包声明 `MS-RL`，`requireLicenseAcceptance=false`；未调用全局 WiX。
- 构建：`deploy/wang.msi.wxs` → `wang-1.0.0-x86_64-pc-windows-msvc.msi`，SHA-256 `184A297E82D57AF5EDC9FF5D9D8E405ADBDB4B7932E1551328689B83C13794C5`。只读查询 `File`、`Component`、`Directory` 和 `Media` 等 MSI 表，确认两个文件均属于 `Languages\wang`，唯一内嵌 CAB 为 `#cab1.cab`，`ProductVersion=1.0.0`。解包及查询前后 MSI 哈希不变。
- `wix msi decompile -x` 从 CAB 提取了下面两个文件，均与本次构建输入的 SHA-256 和大小一致；独立读取 PE 头确认是原生 AMD64 EXE 和 DLL。

| 文件 | 字节 | SHA-256 |
| --- | ---: | --- |
| `wang.exe` | 30,627,840 | `4A4E2338415956CD2B865464A4FEF1E4907197F330DEF047AB151002AA64D033` |
| `wang_host.dll` | 10,724,864 | `D6A8E3D82F60F4350EC31E5F5D2F782DC893DA0228CA668D47681184606E79E6` |

- 以绝对路径运行解出的 CLI，子进程 PATH 仅含解包目录、`System32` 和 Windows 目录，`WANG_HOME` 指向本次临时目录。`version` 输出 `wang 1.0.0`；解释执行和 `build-bin --backend native --no-plugins` 生成的独立 PE 均退出 0，输出一致：`hello wang, total = 10`。这不是 DLL 宿主加载测试。
- 未调用 `msiexec`，未签名或发布，也未修改机器 PATH 或注册表。未验证完整安装、升级、卸载、体积门禁、ARM64 或 BlackEngine MSI。上述产物哈希只标识本次运行，不要求重建得到同一哈希。

## 复验核心命令

在独立检出的准确候选根目录打开一次性 VS 开发者 pwsh 7，使用已配置的 MSVC Rust 和 .NET SDK。下面各外部命令必须退出 0（PowerShell 7.5+ 可启用 `$PSNativeCommandUseErrorActionPreference`）。本次用已有的 .NET 11.0.0 运行框架依赖型 WiX，不在系统上另装工具。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$d = Join-Path (Get-Location).Path ".wang-tmp/msi-check-$([Guid]::NewGuid().ToString('N'))"
$null = [IO.Directory]::CreateDirectory($d)
$env:DOTNET_CLI_HOME = Join-Path $d 'dotnet-home'
$env:NUGET_PACKAGES = Join-Path $d 'nuget-packages'
$env:NUGET_HTTP_CACHE_PATH = Join-Path $d 'nuget-http'
$env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
$env:TEMP = $env:TMP = (New-Item -ItemType Directory -Path (Join-Path $d 'tmp')).FullName
$pkg = Join-Path $d 'wix.5.0.2.nupkg'
Invoke-WebRequest -Uri 'https://api.nuget.org/v3-flatcontainer/wix/5.0.2/wix.5.0.2.nupkg' -OutFile $pkg -MaximumRedirection 0
if ((Get-FileHash -LiteralPath $pkg).Hash -cne 'F30EF0C74E2A986126539C5780BE93AC24E8136EAF723B1937B26272703AE173') {
    throw 'Wrong WiX package SHA-256'
}
dotnet nuget verify $pkg --all --verbosity detailed
```

签名验证失败、证书链或吊销状态不明时停止，不执行包内程序。验证后在同一 shell 继续：

```powershell
$wixHome = Join-Path $d 'wix-5.0.2'
[IO.Compression.ZipFile]::ExtractToDirectory($pkg, $wixHome)
$wixDll = Join-Path $wixHome 'tools/net6.0/any/wix.dll'
dotnet --roll-forward Major $wixDll --version
pwsh -NoProfile -File ./scripts/build-aot-runtime.ps1
$env:CARGO_PROFILE_DEV_DEBUG = '0'
cargo build --locked --offline -p wang-cli -p wang-host
$src = (Resolve-Path ./target/debug).Path
$version = (((cargo metadata --locked --offline --no-deps --format-version 1) | ConvertFrom-Json).packages | Where-Object name -ceq 'wang-cli').version
$msi = Join-Path $d "wang-$version-x86_64-pc-windows-msvc.msi"
dotnet --roll-forward Major $wixDll build -arch x64 -d "Version=$version" -d "SourceDir=$src" ./deploy/wang.msi.wxs -o $msi
$hash = (Get-FileHash -LiteralPath $msi).Hash
$payload = Join-Path $d 'payload'
dotnet --roll-forward Major $wixDll msi decompile -x $payload -o (Join-Path $d 'wang.decompiled.wxs') $msi
```

检查反编译的 WXS：目录为 `Languages/wang`，两项文件记录和内嵌 CAB 与上表相符。独立数据库复核使用 `MsiOpenDatabaseW(msi, IntPtr.Zero, ...)`（只读）：按 `File.Component_ → Component.Directory_ → Directory.Directory_Parent` 确认目标目录，读取 `Media.Cabinet` 和 `Property.ProductVersion`。实际 payload 位于 `payload/File/`，按文件 ID 还原文件名再验证运行：

```powershell
$layout = (New-Item -ItemType Directory -Path (Join-Path $d 'unpacked/Languages/wang') -Force).FullName
$files = [ordered]@{ WangExeFile = 'wang.exe'; WangHostFile = 'wang_host.dll' }
foreach ($id in $files.Keys) {
    $file = Join-Path $layout $files[$id]
    [IO.File]::Copy((Join-Path $payload "File/$id"), $file, $false)
    if ((Get-FileHash $file).Hash -cne (Get-FileHash (Join-Path $src $files[$id])).Hash) {
        throw "Wrong payload: $id"
    }
}
if ((Get-FileHash -LiteralPath $msi).Hash -cne $hash) { throw 'MSI changed during inspection' }
$example = Join-Path $d 'hello.wang'
[IO.File]::Copy((Resolve-Path ./examples/hello.wang).Path, $example, $false)
Set-Location -LiteralPath $d
$env:PATH = "$layout;$env:SystemRoot\System32;$env:SystemRoot"
$env:WANG_HOME = Join-Path $d 'wang-home'
$env:WANG_HOST_RUNTIME = $env:WANG_AOT_CC = $env:WANG_AOT_TIMING = $null
$cli = Join-Path $layout 'wang.exe'
if ((& $cli version) -cne "wang $version") { throw 'Version mismatch' }
$expected = 'hello wang, total = 10'
if ((& $cli run $example) -cne $expected) { throw 'Unexpected VM output' }
& $cli build-bin $example --backend native --no-plugins -o (Join-Path $d 'native')
if ((& (Join-Path $d 'native/hello.exe')) -cne $expected) { throw 'Unexpected native output' }
```
