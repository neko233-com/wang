# distribution — 官网、下载、安装器、交叉编译与发布

## Purpose

> 范围：`site/` 静态站、`wang.neko233.com`、GitHub Releases 下载、GitHub / 镜像自动测速、版本回滚、`scripts/install.*`、五平台交叉编译矩阵、draft release 纪律。
> 不含：语言语义（见 `language-core` 等）、`.wanglib` 格式（见 `wanglib-packaging`）、包解析（见 `package-registry-git`）。
> 实现：`site/`、`scripts/install.ps1`、`scripts/install.sh`、`scripts/build-site.ps1`、`.github/workflows/release.yml`、`.cargo/config.toml`、`rust-toolchain.toml`、`tests/site_smoke.mjs`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-site-pages | 首页 / docs / playground 静态站 | [implemented]（线上验证） |
| R2-download-selector | 平台 / 架构 / 版本选择与 Release 资产解析 | [implemented] |
| R3-mirror-auto | GitHub 直连与镜像自动测速、手动切换 | [implemented] |
| R4-version-rollback | 旧版本选择、已安装版本切换与回滚 | [implemented] |
| R5-installers | Windows / macOS / Linux 安装器与 SHA256 | [implemented]（三平台 CI 实跑安装并运行） |
| R6-cross-matrix | Linux musl / Windows MSVC / macOS 双架构 | [implemented]（`v0.1.0` 五 job 全绿） |
| R7-draft-release | draft release、五平台齐全后才允许发布 | [implemented]（`v0.1.0` 已核对并发布） |
| R8-cf-deploy | Cloudflare Workers 静态资产 + `wang.neko233.com`，仅 cf CLI | [implemented]（线上 HTTPS / docs / playground / 404 通过） |

---

## Requirements

### Requirement: R1-site-pages — 静态站页面 [implemented]

站点 MUST 提供 `/`、`/docs/`、`/playground/`、`/404.html`，全部为无构建依赖的静态文件；playground MUST 由真实 `wang-wasm` 运行时驱动，能执行 `tour.wang` 并输出 7 行。

- 依据：`site/index.html`、`site/docs/index.html`、`site/playground/`（`scripts/build-site.ps1` 生成）、`site/404.html`
- 探测命令：`python -m http.server -d site 8787` 后访问三个路径；`node tests/site_smoke.mjs`
- 约束：不得用截图冒充 playground；playground 的 `wang_wasm.wasm` 必须由当前源码重建。

#### Scenario: R1-site-pages 场景
- **Given** `site/playground/`，**When** 启动静态 HTTP 服务并打开 `/playground/`，**Then** 页面能 Run 并输出 tour 的 7 行；`file://` 下明确提示需要 HTTP。

### Requirement: R2-download-selector — 下载选择器 [implemented]

首页下载区 MUST 读取 `https://api.github.com/repos/neko233-com/wang/releases`，按平台/架构匹配资产名 `wang-<version>-<target>.msi|tar.gz`；API 不可读时 MUST 回退到站点自带 `releases.json`（发布时同步），只有静态清单也不可用时才显示“待发布”，不得伪造下载链接。

- 依据：`site/app.js`（`TARGETS`、`releaseAssets`、`assetFor`、`releases.json` 回退）、`site/releases.json`
- 探测命令：浏览器打开首页，检查版本下拉、平台 tab、下载按钮 href；阻断 GitHub API 时仍应显示静态清单版本。
- 约束：资产匹配严格按 target；Windows arm64 无产物时回退 x64 并标注。

#### Scenario: R2-download-selector 场景
- **Given** 一个已发布 Release 含 `wang-0.1.0-x86_64-pc-windows-msvc.msi`，**When** 选择 Windows x64，**Then** 下载按钮 href 指向该资产。
- **Given** 仓库尚无 Release，**When** 打开首页，**Then** 显示“第一个公开版本正在走发布门禁”，按钮指向 `/releases`，控制台无异常。

### Requirement: R3-mirror-auto — 镜像自动测速 [implemented]

下载源 MUST 支持 `auto` / `github` / `ghfast` / `ghproxy`；`auto` 对同一资产发起 HEAD 探测并按延迟选择最快源，失败回退 GitHub；选择结果缓存到 localStorage。

- 依据：`site/app.js`（`Mirror-Urls` 对应逻辑、`scheduleProbe`、`probe`）
- 探测命令：浏览器 Network 面板观察 HEAD 请求；切换手动源后按钮 href 前缀变化。
- 约束：探测超时 3.6s；不得阻塞页面渲染；镜像 URL 只做前缀拼接，不改写资产路径。

#### Scenario: R3-mirror-auto 场景
- **Given** 三个源都可达，**When** 选择“自动测速”，**Then** 状态显示最快源与毫秒数，下载 href 使用该源。
- **Given** 镜像超时，**When** 自动模式结束，**Then** 回退 GitHub 直连并显示明确状态。

### Requirement: R4-version-rollback — 版本更新与回滚 [implemented]

页面 MUST 列出 Release 中所有非 draft 版本；安装器 MUST 保留 `versions/v<version>/` 并提供列表与切换命令，回滚不依赖网络。

- 依据：`site/app.js`（`versionSelect`、`hydrateVersions`）、`scripts/install.ps1`（`-List` / `-Use`）、`scripts/install.sh`（`--list` / `--use`）
- 探测命令：`install.ps1 -List`；`install.ps1 -Use v0.1.0`；`install.sh --list`；`install.sh --use v0.1.0`
- 约束：切换只改 `current` 指针，不复制、不删除旧版本。

#### Scenario: R4-version-rollback 场景
- **Given** 本机已安装 v0.1.0 与 v0.2.0，**When** 执行 `-Use v0.1.0`，**Then** `wang version` 输出 0.1.0，v0.2.0 目录仍在。
- **Given** Release 有多个版本，**When** 打开版本下拉，**Then** 每个版本可选，最新版标记 latest。

### Requirement: R5-installers — 安装器 [implemented]

安装器 MUST 按平台/架构选资产、下载、校验 `SHA256SUMS`、安装到版本目录并切换 current；校验失败 MUST 中止且不切换。Windows MUST 使用 MSI，安装器通过 `msiexec /a` 管理性解包，不要求管理员权限；MSI 直接安装时进入 `Program Files\Wang` 并追加系统 PATH。

- 依据：`scripts/install.ps1`、`scripts/install.sh`
- 探测命令：`.\scripts\install.ps1 -Version v0.1.0`；`sh scripts/install.sh --version v0.1.0`
- 约束：Windows 用 junction，Unix 用 symlink；不自动删除旧版本；不要求管理员权限。

- 本地证据（不代替完整安装）：[Windows x64 编译器 MSI 构建、只读解包与原生运行，4b341e1](../../../docs/validation/windows-x64-compiler-msi-4b341e1.md)。

#### Scenario: R5-installers 场景
- **Given** Release 含 `SHA256SUMS`，**When** 安装，**Then** 日志出现 `sha256 ok` 并输出 `wang <version>`。
- **Given** 校验和不匹配，**When** 安装，**Then** 进程非 0 退出，`current` 保持原版本。

### Requirement: Windows installer release checksum gate

Release-driven Windows installation and activation MUST require a readable SHA256SUMS with an unambiguous valid digest for the selected asset.

#### Scenario: Unavailable or invalid checksum information

- **WHEN** the selected release has no SHA256SUMS, the table cannot be downloaded or read, or the selected entry is missing, malformed or conflicting
- **THEN** the PowerShell installer stops before it extracts a package or changes the active version or PATH, even if the selected version already exists locally

#### Scenario: Verified new package or explicit local selection

- **WHEN** installing from the selected release requires downloading a package
- **THEN** the installer compares the downloaded bytes against that release's selected digest before extraction
- **AND** a mismatch leaves the active version unchanged
- **AND** an explicit local `-Use` of a previously installed version still follows the local path without fetching a release

The table checks artifact integrity relative to the chosen release; it
does not add an independent signature or revalidate cached executables.

### Requirement: Local Windows MSI payload preflight

The local Windows MSI builder MUST verify the requested architecture and image role of both required payloads before starting WiX.

#### Scenario: Reject wrong local build inputs

- **WHEN** the local Windows MSI builder selects `wang.exe` and `wang_host.dll` for x64 or ARM64
- **THEN** both PE32+ machine values match the selected target, with executable and DLL roles respectively
- **AND** a missing, truncated or mismatched input stops before creating installer output or starting WiX
- **AND** the default ARM64 source directory is the ARM64 target's release directory, not the default x64 directory

#### Scenario: Check candidate inputs without building

- **WHEN** `-PreflightOnly` receives an explicit local source directory and version
- **THEN** the shared gate returns one `wang-msi-inputs/1` receipt with file names, roles, target and SHA-256 calculated from the same open streams that supplied the PE headers
- **AND** it omits absolute paths and starts neither Cargo, WiX nor a payload
- **AND** the receipt does not attest a built MSI, runnable image, signature, installed state, or same-source build

### Requirement: Explicit offline Windows release input

The PowerShell installer MUST use only the explicitly selected local release inputs in offline mode.

#### Scenario: Select the exact local version and native package

- **WHEN** an operator specifies `-OfflineReleaseRoot` and an exact numeric `-Version X.Y.Z` for supported native Windows x64 or ARM64
- **THEN** the installer selects only `vX.Y.Z/SHA256SUMS` and the fixed matching Windows MSI from the local fixed disk directory
- **AND** it neither reads GitHub credentials nor calls a release API, mirror, download or fallback
- **AND** missing, linked, out-of-scope or conflicting inputs stop without activating any version

#### Scenario: Validate and stage before activation

- **WHEN** a new offline version is supplied
- **THEN** the installer reads the entire bounded checksum table, requires an exact selected asset digest, and checks the copied MSI bytes before extraction
- **AND** publication requires the two expected extracted files and never overwrites an existing version directory
- **AND** validation or extraction failure leaves the active selection and PATH unchanged
- **AND** an already installed version remains separately selectable by explicit `-Use` without fetching a release

A local checksum table is not proof of origin. This requirement does not provide a Windows-wide transaction if the OS rejects a later junction or PATH operation.

### Requirement: Compensating Windows version activation

The PowerShell installer MUST preserve the prior known activation state on a recoverable failure during a version switch.

#### Scenario: Stage and activate a known local version

- **WHEN** explicit local selection, cached release activation or a successfully staged new extraction requests a version switch
- **THEN** the installer serializes cooperating activation calls, validates the direct installed target and any existing junction, and stages a replacement before moving the old known junction to a private sibling
- **AND** the selected link and any required persisted user PATH update are verified before the switch is reported successful
- **AND** activation does not follow or remove an unknown current entry or overwrite a concurrently observed unrelated PATH value

#### Scenario: Compensate a recoverable error

- **WHEN** moving the replacement junction or committing the user PATH update fails
- **THEN** the installer attempts to restore its previous verified junction and previous raw user PATH value and type, including absence
- **AND** it reports the primary failure, reports any incomplete compensation, and preserves an unrecoverable old-link backup rather than removing it
- **AND** it does not delete either installed version directory to restore selection

This is compensation for synchronous recoverable failures among cooperating calls, not atomic visibility for observers, power-loss or crash recovery, or an OS-wide transaction. Shell notification is independent of the committed activation.

### Requirement: R6-cross-matrix — 交叉编译矩阵 [implemented]

Release MUST 产出六个 target：`x86_64-unknown-linux-musl`、`aarch64-unknown-linux-musl`、`x86_64-pc-windows-msvc`、`aarch64-pc-windows-msvc`、`aarch64-apple-darwin`、`x86_64-apple-darwin`；Windows 产物 MUST 为 MSI（x64 / ARM64 各一个），Linux 产物 MUST 静态链接；单二进制 MUST ≤ 8 MiB。

- 依据：`.github/workflows/release.yml`、`.cargo/config.toml`、`rust-toolchain.toml`
- 探测命令：CI job 的 `file` / size 步骤；本地 `cargo check -p wang-cli --target x86_64-unknown-linux-musl`
- 约束：任一平台失败即整体失败；不得用 glibc 产物替代 musl。

#### Scenario: R6-cross-matrix 场景
- **Given** 打 tag `v0.1.1`，**When** release workflow 完成，**Then** draft 中六个平台资产（Windows 为 MSI）、`SHA256SUMS`、两个安装脚本齐全。
- **Given** Linux 产物，**When** 执行 `file`，**Then** 输出包含 `statically linked` 或 `static-pie linked`。

### Requirement: R7-draft-release — 慢发布纪律 [implemented]

Tag MUST 只创建 draft release；在六平台构建、SHA256、安装器实跑、站点验证完成前，MUST NOT publish。已发布资产 MUST NOT 覆盖。

- 依据：`.github/workflows/release.yml`（`draft: true`）、`AGENTS.md` 发布流程、`PLAN.md` §10
- 探测命令：`gh release list` 显示 draft；人工 publish 后 `gh release view v0.1.0`
- 约束：发布失败不得用单平台产物补发；回滚通过旧版本或撤回 release。

#### Scenario: R7-draft-release 场景
- **Given** tag 构建成功，**When** 未完成人工核对，**Then** Release 仍为 draft，官网 API 不把它当作 latest。
- **Given** 六平台齐全且安装器通过，**When** 人工 publish，**Then** 官网下载区出现该版本。

### Requirement: R8-cf-deploy — Cloudflare Workers 静态资产部署 [implemented]

站点 MUST 以 assets-only Worker 部署到 Cloudflare 并绑定 `wang.neko233.com`；部署只允许 `cf` CLI（`cf deploy wang` / `.\scripts\deploy-site.ps1`），禁止 wrangler。cf 1.0 已移除 legacy Pages 的 `pages deploy`。

- 依据：`site/`、`deploy/cloudflare.config.ts`、Worker `wang`、自定义域 `wang.neko233.com`
- 探测命令：`.\scripts\deploy-site.ps1 -SkipBuild`；`curl -I https://wang.neko233.com`；浏览器检查首页/docs/playground/404。
- 约束：证书与 DNS 由 Cloudflare 管理；部署后必须验证 404、缓存头与下载链接。

#### Scenario: R8-cf-deploy 场景
- **Given** `cf auth whoami` 已登录，**When** 部署 `site/`，**Then** `https://wang.neko233.com` 返回 200 且页面为最新内容。

### Requirement: R9-readme-locales — 多语言入门与收录状态
根 README.md SHALL 保持英文，与 README-cn.md 和各本地化入口互相链接。各入口 MUST 区分源码版本和已发布版本，给出可运行示例、后端和热更限制、包依赖与测试方法。GitHub Linguist 申请准备 MUST 与实际提交、收录分开，不把生成语料、译文或用户邀请计为采用数量。

#### Scenario: 新读者从任意语言进入
- **WHEN** 读者从某个本地化 README 切换语言并按示例执行
- **THEN** 相对链接指向存在的文件，示例返回预期输出，实验性能力保留状态标记。

### Requirement: R10-pe-runtime-release — Windows x64 原生链接资产
Windows x64 发布构建 MUST 在当前源码预编译运行时对象后构建正式 CLI，使用这一份 CLI 在打包前强制 native 无插件编译并运行 hello。清单必须含自链运行时的保留与省略数据，不能依赖开发机缓存、VM 降级或额外安装的系统链接器完成用户程序链接。Windows 大小门禁测量实际分发的 wang.exe，不放宽六目标和体积约束。

#### Scenario: 缺少自链资产
- **WHEN** Windows x64 发布产物缺少当前运行时或只产出 VM 包、没有实际省略运行时节
- **THEN** 发布任务失败，不进入打包上传，不使用 Windows ARM64 的交叉编译结果替代。

### Requirement: Transactional MSI major upgrade removal

Windows MSI authoring MUST schedule existing-product removal after transaction initialization.

#### Scenario: Preserve the replacement policy

- **WHEN** the Windows MSI source declares replacement of an existing Wang product
- **THEN** it sets the WiX major-upgrade schedule to `afterInstallInitialize`
- **AND** the existing downgrade policy, installation scope, identifiers, payloads, embedded cabinet and PATH behavior remain unchanged

#### Scenario: Verify a recoverable guest rollback

- **WHEN** real rollback is verified for Windows release acceptance
- **THEN** an isolated Windows guest test confirms that a recoverable replacement failure after existing-product removal restores the old product registration, payload and machine PATH entry
- **AND** a source-only or package-table check does not count as observed installation or rollback
