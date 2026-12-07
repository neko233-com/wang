# 安装、升级与回滚

> 官网：`https://wang.neko233.com`。Release：`https://github.com/neko233-com/wang/releases`。
> 脚本：`scripts/install.ps1`、`scripts/install.sh`；站点根目录同文件由 `scripts/build-site.ps1` 复制。

## 1. Windows：一行命令安装（绕过 ExecutionPolicy）

Windows 默认 PowerShell 执行策略（`Restricted`）会在脚本加载前拦截 `.ps1`，
报错形如：

```text
File ...\install.ps1 cannot be loaded because running scripts is disabled on this system
```

这个拦截发生在脚本任何一行执行之前，脚本内部无法解除。**不要**改全局执行策略，
用一次性 Bypass 即可，作用域仅限当前进程。

### 方式 A：一行命令（推荐，无需下载脚本）

在 PowerShell 里粘贴执行：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://wang.neko233.com/install.ps1 -OutFile install.ps1; .\install.ps1"
```

### 方式 B：随仓库 / 发布包附带的 `install.cmd`

`install.cmd` 是双击或 CMD 入口，内部固定以
`powershell -NoProfile -ExecutionPolicy Bypass -File install.ps1` 启动：

```cmd
install.cmd
install.cmd -List
install.cmd -Use v1.0.0
```

### 方式 C：先下载再用 Bypass 执行

```powershell
irm https://wang.neko233.com/install.ps1 -OutFile install.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File .\install.ps1
```

> 说明：`install.ps1` 顶部有策略自检；若当前 shell 策略为 `Restricted` /
> `AllSigned` 且脚本被放行加载过，会直接打印上面可复制的 Bypass 命令。
> 注意：策略在加载阶段就拦截时，自检代码本身不会执行，这种情况请用方式 A/B。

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

### 便携工具链（不装系统 SDK，2026-12-07 实测通过）

本机没有 .NET SDK / 运行时，已装的 WiX 7.0.1 安装损坏（`wix.exe.config` 是 .NET FW 4.7.2，bin 内为 v7 托管程序集，`wix build` 全部参数报 `WIX0118`）。可用纯便携方式出包：

1. 取 WiX 5 工具包（NuGet，框架依赖 net6.0）：
   `https://www.nuget.org/api/v2/package/wix/5.0.2`，解压 `.nupkg`，
   得到 `tools\net6.0\any\wix.exe` + `WixToolset.*.dll`。
2. 取便携 .NET 8 运行时 zip（x64），解压到 `<repo>\tools\dotnet8\`（含 `dotnet.exe`）。
   脚本探测到 `<repo>\tools\dotnet*` 时会自动把 `DOTNET_ROOT` 指过去；
   便携运行时不在仓库内时，手动 `$env:DOTNET_ROOT="<runtime 目录>"`。
3. 指定 wix 路径后出包：

```powershell
$env:WANG_WIX = "<wix5>\tools\net6.0\any\wix.exe"
$env:DOTNET_ROOT = "<dotnet8 运行时目录>"   # 便携运行时不在仓库内时需要
.\scripts\build-msi.ps1 -Arch x64 -SourceDir target\release
```

### 出包状态（2026-12-07 本机实测）

- **x64 MSI：`[implemented]`（本机便携工具链出包并解包验证通过；1.0.0 干净 release 重建后需复核体积与版本串）**。
  - 命名：`dist\wang-1.0.0-x86_64-pc-windows-msvc.msi`。2026-12-07 在 0.1.0 快照上实测产物 **4.57 MB**（4,788,224 字节）。
  - `msiexec /a <msi> TARGETDIR=<临时目录> /qn` 管理性解包退出码 0；解出
    `Languages\wang\wang.exe`、`wang_host.dll`，与 `target\release` 哈希一致。
  - 解出的 `wang.exe --version` 打印工作区版本；`wang.exe run examples\hello.wang`
    → `hello wang, total = 10`，退出码 0。
- **ARM64 MSI：`[blocked]`**，本机缺整条 Windows ARM64 工具链：
  - Rust target `aarch64-pc-windows-msvc` 未安装（`rustup target list --installed` 无此项）；
  - VS2022 Community 的 MSVC 仅带 `Hostx64\x64`、`Hostx64\x86`，无 `Hostx64\arm64` 链接器，
    MSVC `lib` 与 Windows SDK `Lib` 下也没有 arm64 目录；
  - PATH 上无 `clang` / `clang-cl` / `lld-link`；
  - `target\` 下无 `aarch64-pc-windows-msvc` 的 `wang.exe` / `wang_host.dll`。
  - 解除步骤：VS Installer 加装“ARM64 生成工具” MSVC 组件与 Windows SDK arm64 库；
    `rustup target add aarch64-pc-windows-msvc`；构建 CLI 到该目标；再跑
    `build-msi.ps1 -Arch arm64`。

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
