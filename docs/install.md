# 安装、升级与回滚 [implemented]

> 官网：`https://wang.neko233.com`。Release：`https://github.com/neko233-com/wang/releases`。
> 脚本：`scripts/install.ps1`、`scripts/install.sh`；站点根目录同文件由 `scripts/build-site.ps1` 复制。

## 1. 直接下载

Release 资产命名：

- `wang-<version>-x86_64-pc-windows-msvc.msi`
- `wang-<version>-aarch64-pc-windows-msvc.msi`
- `wang-<version>-x86_64-apple-darwin.tar.gz`
- `wang-<version>-aarch64-apple-darwin.tar.gz`
- `wang-<version>-x86_64-unknown-linux-musl.tar.gz`
- `wang-<version>-aarch64-unknown-linux-musl.tar.gz`

解压后得到单个 `wang` / `wang.exe`，无需安装运行时。Linux 为静态 musl。

## 2. 安装器

Windows：

```powershell
irm https://wang.neko233.com/install.ps1 -OutFile install.ps1
.\install.ps1
```

也可以直接运行 Release 里的 Windows MSI（x64 / ARM64）：

```powershell
msiexec /i .\wang-0.1.0-x86_64-pc-windows-msvc.msi
```

MSI 安装到 `C:\Languages\wang` 并追加系统 PATH；`install.ps1` 使用同一默认路径，按版本目录 + `current` junction 管理，支持多版本回滚。写入 `C:\Languages` 需要管理员权限，或安装时用 `-Prefix` 指定其他目录。

macOS / Linux：

```sh
curl -fsSL https://wang.neko233.com/install.sh | sh
```

安装器默认根目录：

- Windows：`C:\Languages\wang`
- macOS / Linux：`~/.local/share/wang`

每次安装进入 `versions/v<version>/`，`current` 指向当前版本；Unix 另在 `~/.local/bin/wang` 建软链。

## 3. 升级

重复执行安装命令即升级到 latest。安装器按 GitHub Release 的 `tag_name` 选资产，已安装同版本时直接切换，不重复下载。

## 4. 回滚

```powershell
.\install.ps1 -List
.\install.ps1 -Use v0.1.0
```

```sh
curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --list
curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --use v0.1.0
```

回滚不删除新版本，随时可以再切回。旧版本目录是唯一事实来源，不依赖网络。

## 5. 指定版本与镜像

```powershell
.\install.ps1 -Version v0.1.0 -Mirror ghfast
```

```sh
curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --version v0.1.0 --mirror ghfast
```

镜像值：`auto`（默认，依次尝试 GitHub / ghfast.top / gh-proxy.com）、`github`、`ghfast`、`ghproxy`。

GitHub API 对匿名请求有每小时限额；CI 或共享出口可设置 `GITHUB_TOKEN`（只读即可），安装器会自动附带认证头。下载资产本身仍按所选镜像走。

## 6. 校验

Release 附带 `SHA256SUMS`。安装器下载后校验，不匹配即中止，不切换 `current`。手工校验：

```sh
sha256sum -c SHA256SUMS --ignore-missing
```
