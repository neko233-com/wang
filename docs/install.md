# 安装、升级与回滚

> 官网：`https://wang.neko233.com`。Release：`https://github.com/neko233-com/wang/releases`。
> 脚本：`scripts/install.ps1`、`scripts/install.sh`；站点根目录同文件由 `scripts/build-site.ps1` 复制。

## 1. Windows：三种安装方式（绕过 ExecutionPolicy）

Windows 默认 PowerShell 执行策略（`Restricted`）会在脚本加载前拦截直接运行的
`.ps1`，报错形如：

```text
File ...\install.ps1 cannot be loaded because running scripts is disabled on this system
```

这个拦截发生在脚本任何一行执行之前，脚本内部无法解除。**不要**改全局执行策略，
用一次性 Bypass 即可，作用域仅限当前进程。

> 注意：直接双击 `install.ps1` 会被 ExecutionPolicy 拦住；请用下面的 ① 或 ②，
> ③ 是 MSI 图形/静默安装，不经过 PowerShell 脚本。

### 方式 ①：`install.cmd`（双击或 CMD 入口）

随仓库 / 发布包附带的 `install.cmd`，内部固定以
`powershell -NoProfile -ExecutionPolicy Bypass -File install.ps1` 启动：

```cmd
install.cmd
install.cmd -List
install.cmd -Use v1.0.0
```

### 方式 ②：一行 Bypass 命令（无需先下载脚本）

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://wang.neko233.com/install.ps1 -OutFile install.ps1; .\install.ps1"
```

已下载脚本也可用一次性 Bypass 执行：

```powershell
irm https://wang.neko233.com/install.ps1 -OutFile install.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
```

### 方式 ③：MSI 安装包

从 Release 下载对应架构的 MSI 直接安装：

- `wang-1.0.0-x86_64-pc-windows-msvc.msi`（x64）
- `wang-1.0.0-aarch64-pc-windows-msvc.msi`（ARM64，出包状态见第 3 节）

> 说明：`install.ps1` 顶部有策略自检；若当前 shell 策略为 `Restricted` /
> `AllSigned` 且脚本被放行加载过，会直接打印上面可复制的 Bypass 命令。
> 注意：策略在加载阶段就拦截时，自检代码本身不会执行，这种情况请用方式 ①/②。

## 2. Release 资产命名

- `wang-<version>-x86_64-pc-windows-msvc.msi`
- `wang-<version>-aarch64-pc-windows-msvc.msi`（ARM64，见第 5 节状态）
- `wang-<version>-x86_64-apple-darwin.tar.gz`
- `wang-<version>-aarch64-apple-darwin.tar.gz`
- `wang-<version>-x86_64-unknown-linux-musl.tar.gz`
- `wang-<version>-aarch64-unknown-linux-musl.tar.gz`

解压后得到单个 `wang` / `wang.exe`，无需安装运行时。Linux 为静态 musl。

## 3. MSI 本地出包

不依赖 GitHub Actions。先构建对应架构的 CLI（`wang.exe` + `wang_host.dll`），再执行：

```powershell
.\scripts\build-msi.ps1 -Arch x64
.\scripts\build-msi.ps1 -Arch arm64 -SourceDir target\aarch64-pc-windows-msvc\release
```

脚本输出 `dist\wang-<version>-<target>.msi`，与 `install.ps1` 的命名一致。

### WiX 解析顺序

`build-msi.ps1` 按以下顺序找 `wix.exe`：

1. `-WixPath` 参数；
2. `WANG_WIX` 环境变量；
3. PATH 上的 `wix.exe`；
4. `%USERPROFILE%\.dotnet\tools\wix.exe`（dotnet 全局工具）；
5. `C:\Program Files\WiX Toolset v7.0\bin`、v3.14；
6. 仓库内便携目录 `<repo>\tools\wix*\tools\net*\any\wix.exe`。

找不到时脚本直接报出上述可执行方案，不会静默回退。

### 本机 WiX 7 失败根因（2026-12-08 实测记录）

`C:\Program Files\WiX Toolset v7.0\bin\wix.exe`（7.0.1+642f1a0）：

1. 不带 EULA 参数直接 `wix build` 报：
   `error WIX7015: You must accept the Open Source Maintenance Fee (OSMF) EULA to use WiX Toolset v7.`
2. 加 `--acceptEula` 后报：
   `error WIX0118: Additional argument '-arch' was unexpected. Remove the argument and add the '-?' switch for more information.`
   该安装为混合状态：`wix.exe.config` 指向 .NET Framework 4.7.2，bin 内是 v7 托管程序集，
   v4/v5 的 `-arch` CLI 不被识别。可复现命令见下；本机未修复 v7，改用便携 WiX 5。

### 便携工具链（不装系统 SDK）

本机没有 .NET SDK / 运行时。可用纯便携方式出包：

1. 取 WiX 5 工具包（NuGet，框架依赖 net6.0）：
   `https://www.nuget.org/api/v2/package/wix/5.0.2`，解压 `.nupkg`，
   得到 `tools\net6.0\any\wix.exe` + `WixToolset.*.dll`。
2. 取便携 .NET 8 运行时 zip（x64，本机实测 8.0.34），解压到目录（含 `dotnet.exe`）。
   脚本探测到 `<repo>\tools\dotnet*` 时会自动把 `DOTNET_ROOT` 指过去；
   便携运行时不在仓库内时，手动 `$env:DOTNET_ROOT="<runtime 目录>"`。
3. 指定 wix 路径后出包：

```powershell
$env:WANG_WIX = "<wix5>\tools\net6.0\any\wix.exe"
$env:DOTNET_ROOT = "<dotnet8 运行时目录>"   # 便携运行时不在仓库内时需要
.\scripts\build-msi.ps1 -Arch x64 -SourceDir target\release
```

### 出包状态（2026-12-08 本机实测）

- **x64 MSI：`[implemented]`**。
  - 产物：`dist\wang-1.0.0-x86_64-pc-windows-msvc.msi`，**4.84 MB**（5,070,848 字节）。
  - SHA256：`4A620BE7FEFAFA18A7A5B0A9E9FD88523415FF23DB112C160030F3ED1E4A58A1`。
  - `msiexec /a <msi> TARGETDIR=<临时目录> /qn` 管理性解包退出码 0；解出
    `Languages\wang\wang.exe`、`wang_host.dll`，`wang.exe` 哈希与 `target\release` 一致。
  - 干净 PATH（仅 `C:\Windows\System32`）下解出的 `wang.exe --version` → `wang 1.0.0`，
    `wang.exe run examples\hello.wang` → `hello wang, total = 10`，退出码 0。
- **ARM64 MSI：`[built · 结构校验通过；本机未执行]`**。本机是 x64 主机，跑不了 ARM64
  二进制，因此只做 PE 结构与解包校验，未跑 `--version` / `hello.wang`。
  - 工具链（免提权便携路径）：
    - `rustup target add aarch64-pc-windows-msvc`：**成功**。
    - MSVC ARM64 组件已在位：`VC\Tools\MSVC\14.51.36231\bin\Hostx64\arm64\cl.exe`、
      `link.exe`；`lib\arm64` 与 SDK `10.0.26100.0\um\arm64`、`ucrt\arm64` 库存在。
    - Clang 走官方便携包，未用 VS Installer（前者曾因缺提权退出 5007）：
      `clang+llvm-19.1.7-x86_64-pc-windows-msvc.tar.xz`（845,236,708 字节）解压到
      工作区 `toolchains\`，`clang` / `clang-cl` / `lld-link` 均为 **19.1.7** 并放入 PATH。
    - 在 `vcvarsamd64_arm64.bat` 环境下 `cargo build --release --target aarch64-pc-windows-msvc`
      成功（8m42s）。`ring` 直接在 PATH 上找到 `clang` 即通过，**无需**
      `CC_` / `AR_` / `CFLAGS_` 覆盖。
  - 产物：`target\aarch64-pc-windows-msvc\release\wang.exe`（8,540,672 字节）、
    `wang_host.dll`（3,247,616 字节）。
  - MSI：`dist\wang-1.0.0-aarch64-pc-windows-msvc.msi`，**4.46 MB**（4,673,536 字节）。
    SHA256：`19B3E5B4061D4601DFB03B1100BB621118C8C37AEBA8C02013B8D355F8E5F295`。
  - 结构校验：`msiexec /a` 解包退出码 0；解出 `wang.exe` 哈希与 release 一致
    （`9A239FAD60235E0A33B68E01147435755A682C0B5C5C865D794A7B21878EAED0`）；
    PE 头 `Machine = 0xAA64`（ARM64），`Subsystem = 3`（Windows Console），
    导入表含 `kernel32.dll`、`ntdll.dll`、`VCRUNTIME140.dll`、`api-ms-win-crt-*`、
    `bcrypt.dll`、`ws2_32.dll`、`advapi32.dll` 等。
  - 历史卡点（已绕过）：`ring 0.17.14` 在 Windows/aarch64 强制切 clang；此前本机无
    `clang`/`clang-cl`，报错 `failed to find tool "clang"`。VS Installer 加装
    `Microsoft.VisualStudio.Component.VC.Llvm.Clang` / `...VC.Llvm.ClangToolset`
    需提权，非管理员 `--quiet` 修改退出 5007；便携 LLVM 为免提权替代方案。

MSI 安装到 `C:\Languages\wang` 并追加系统 PATH；`install.ps1` 使用同一默认路径，
按版本目录 + `current` junction 管理，支持多版本回滚。写入 `C:\Languages` 需要
管理员权限，或安装时用 `-Prefix` 指定其他目录。

## 4. 升级与回滚

重复执行安装命令即升级到 latest。安装器按 GitHub Release 的 `tag_name` 选资产，
已安装同版本时直接切换，不重复下载。

回滚不删除新版本，随时可以再切回。旧版本目录是唯一事实来源，不依赖网络。

```powershell
# Windows（install.cmd 与 install.ps1 参数一致）
.\install.ps1 -List
.\install.ps1 -Use v1.0.0
```

```sh
# macOS / Linux
curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --list
curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --use v1.0.0
```

## 5. 指定版本与镜像

```powershell
.\install.ps1 -Version v1.0.0 -Mirror ghfast
```

```sh
curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --version v1.0.0 --mirror ghfast
```

镜像值：`auto`（默认，依次尝试 GitHub / ghfast.top / gh-proxy.com）、`github`、`ghfast`、`ghproxy`。

GitHub API 对匿名请求有每小时限额；CI 或共享出口可设置 `GITHUB_TOKEN`（只读即可），
安装器会自动附带认证头。下载资产本身仍按所选镜像走。

## 6. macOS / Linux

```sh
curl -fsSL https://wang.neko233.com/install.sh | sh
```

安装器默认根目录：

- Windows：`C:\Languages\wang`
- macOS / Linux：`~/.local/share/wang`

每次安装进入 `versions/v<version>/`，`current` 指向当前版本；Unix 另在
`~/.local/bin/wang` 建软链。

## 7. 校验

Release 附带 `SHA256SUMS`。安装器下载后校验，不匹配即中止，不切换 `current`。
手工校验：

```sh
sha256sum -c SHA256SUMS --ignore-missing
```
