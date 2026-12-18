# build-profiles — server / app / lib 打包模式

## Purpose

> 范围：`wang build --mode`、`wang build-bin --mode`、`wang build-lib` 的产物形态、编译选项与 `wang.pack.json` 元数据。
> 不含：交叉编译目标矩阵（见 [`../distribution/spec.md`](../distribution/spec.md)）、`.wanglib` 装载语义（见 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md)）。
> 实现：`crates/wang-cli/src/main.rs::cmd_build` / `cmd_build_bin` / `cmd_build_lib`、`validate_binary_mode`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-modes | 三个打包模式与 CLI 入口 | [implemented] |
| R2-native-flags | server / app 的编译与链接选项 | [implemented]；app 窗口宿主 [planned] |
| R3-lib-archive | lib 模式写入 `.wanglib` | [implemented] |
| R4-manifest | `wang.pack.json` 元数据 | [implemented] |
| R5-boundaries | 模式边界与禁止事项 | [implemented] |

---

## Requirements

### Requirement: R1-modes — 三个打包模式与 CLI 入口 [implemented]

`wang build` MUST 接受 `--mode server|app|lib`；`wang build-bin` MUST 接受 `--mode server|app`，Windows x64 本机原生模式见 R2；`wang build-lib` MUST 继续作为 `.wanglib` 的专用入口。未知模式 MUST 报 `unknown build mode` 并以非 0 退出。

#### Scenario: R1-modes 场景
- **Given** `examples/Hello.wang`，**When** `wang build examples/Hello.wang --mode server -o build/server`，**Then** 生成 `build/server/hello.exe` 与 `build/server/wang.pack.json`。
- **Given** 同一文件，**When** `wang build examples/Hello.wang --mode app -o build/app`，**Then** 生成 app 模式元数据，二进制可运行。
- **Given** `--mode nonsense`，**When** 构建，**Then** stderr 含 `unknown build mode`，退出码非 0。
- **Given** `--mode lib --target wasm`，**When** 构建，**Then** 报 `lib packaging writes a .wanglib; use --target native`。

**R1-modes 约束与验证依据**

- 依据：`main.rs` 的 `Command::Build` / `Command::BuildBin` / `Command::BuildLib`；`validate_binary_mode`
- 约束：模式名大小写不敏感，内部归一化为小写；`build --mode lib` 且 `--target` 非 `native` 时 MUST 报错，不得静默产出错误格式。
- 约束：`build-bin` 的默认模式是 `server`；`build-bin --mode lib` MUST 显式拒绝并提示 `build-lib`。

### Requirement: R2-native-flags — server / app 原生模式

`build`、`build --target native`、`build-bin` 和 `build-bin --backend native` MUST 直接使用 Cranelift，共享严格后端、模块策略及产物清单。Windows x64 MSVC 本机原生构建中，默认或 `server` MUST 链接控制台子系统，显式 `--mode app` MUST 直接链接 GUI 子系统。两者执行相同的 Wang `main`，不附加窗口宿主。其他平台、交叉构建、测试和 VM 包 MUST 保持原有链接行为。任何原生错误 MUST 非零退出且不得生成 VM 包。VM 必须由 `--backend vm` 或 `--vm` 显式选择；不可将两种参数合用。`--runtime` 只在显式 VM 模式可用。

#### Scenario: R2-native-flags 默认原生构建
- **WHEN** 执行 `wang build examples/Hello.wang --mode app`
- **THEN** 清单包含 `bin-aot` 和 `app`，程序输出 `hello wang, total = 10`。

#### Scenario: 原生构建失败不生成 VM 包
- **WHEN** 默认或显式原生构建遇到不支持的程序或工具链故障
- **THEN** 以非零退出并解释原因；不生成 VM 包。

#### Scenario: 旧路径与矛盾选项显式拒绝
- **WHEN** 指定 `--backend auto`、原生模式的 `--runtime`、同时指定 `--backend native` 和 `--vm`，或调用已废弃的 `build-cpp`
- **THEN** 命令失败；不会生成构建产物。

#### Scenario: Windows x64 GUI 子系统
- **WHEN** 使用默认 Win64 自链接器或显式 MSVC 托管链接器进行本机原生 app 构建
- **THEN** 新 PE32+ 的 Subsystem 为 2，能无控制台运行，且无需事后修改 PE；同一源码的默认及 server 构建仍为 3。

### Requirement: R3-lib-archive — lib 模式写入 `.wanglib` [implemented]

`lib` 模式 MUST 产出 `.wanglib` 源码归档，并 MUST 复用 `wanglib::pack_for` 的 target 校验（`server` / `android` / `ios`）。归档 MUST 可被 `wang run <file>.wanglib` 装载执行。

- 依据：`main.rs::cmd_build_lib`、`wanglib::pack_for`
- 约束：lib 模式不是原生静态库，不隐藏源码；不得在文档中写成 `.a` / `.so`。
- 约束：`.wanglib` 的 target 元数据不阻止服务端解释器执行，但移动端宿主桥接仍为 `[partial]`（见 mobile-hot-update）。

#### Scenario: R3-lib-archive 场景
- **Given** `examples/hotpatch`，**When** `wang build --mode lib -o build/hotpatch.wanglib`，**Then** 生成归档与 `hotpatch.pack.json`，`wang run` 输出 `server room-42 generation=1`。

### Requirement: R4-manifest — `wang.pack.json` 元数据 [implemented]

`main.rs::write_pack_manifest` MUST 用 `serde_json` 写入 UTF-8 清单，含 `format = "wang-pack/1"`、`package`、`mode`、`target`、`source_files`、`entry_module`。清单只用于构建追溯，不得作为运行时授权或安全边界。

- `build`、wasm、`build-bin` MUST 在输出目录写 `wang.pack.json`。target 分别为 `bin-aot`、`wasm`、`bin`（VM）或 `bin-aot`（Cranelift）。
- `.wanglib` 构建 MUST 在归档旁写 `<stem>.pack.json`，target 为 `wanglib-<target>`。

#### Scenario: R4-manifest 场景
- **Given** 一次 server native 构建，**When** 读取 `wang.pack.json`，**Then** `"mode": "server"`、`"target": "bin-aot"`。
- **Given** 一次 `--target android` 的 lib 构建，**When** 读取 `<stem>.pack.json`，**Then** `"target": "wanglib-android"`。

#### Scenario: 原生保留证据
- **WHEN** Cranelift 成功构建或在同一目录随后改用 VM 成功构建
- **THEN** 仅前者 MUST 包含 `retention.format = "wang-retention/1"`，其他产物不得沿用旧报告。此增量已写待验。

### Requirement: R5-boundaries — 模式边界与禁止事项 [implemented]

模式差异 MUST 只影响构建产物、编译选项与元数据，不得改变语言语义；同一源码在等价的 stdout 重定向下，server / app 的输出和退出码 MUST 一致。

- 依据：`main.rs` 的模式配置打包与链接；解释器路径不读取模式
- 约束：不得用模式隐式开启未实现语法或改变类型检查。
- 约束：app 模式 MUST 继续运行 Wang `main`；通过 GUI 子系统链接不等于提供窗口/GPU 宿主。
- 约束：新增模式前 MUST 先补本规格、docs 与验收命令。

#### Scenario: R5-boundaries 场景
- **Given** 同一 `examples/Hello.wang`，**When** 分别以 server / app 构建并捕获 stdout 运行，**Then** 两者 stdout 均为 `hello wang, total = 10`，退出码 0。

### Requirement: Native target discovery shares the AOT configuration [implemented]

The CLI and Cranelift MUST share native aliases for Windows, macOS, Linux, iOS, and Android. Console is reserved without an SDK or alias; Wasm remains separate. Read-only `wang targets --json` MUST report `wang-targets/1` and configuration, not run or validate tools or disclose environment values.

#### Scenario: Inspect native scope

- **WHEN** a developer reads the native target catalog
- **THEN** console is reserved and neither console nor Wasm appears in the native table

### Requirement: Native tooling uses a single compiler selector [implemented]

Cross linking MUST select nonempty `TARGET_CC`, then nonempty `CC_<canonical_triple>`, otherwise `cc`. A local Windows x64 MSVC build MUST default to in-tree PE unless the explicit hosted override is set. Discovery MUST report the same selection without running it.

#### Scenario: Describe a configured cross tool without executing it

- **WHEN** a Windows host has dummy nonempty values for global and target-specific cross compiler settings and runs `wang targets --json`
- **THEN** the Android row reports only the winning variable name `TARGET_CC`, lists the NDK as an SDK expectation, and neither runs nor prints the dummy compiler
- **AND** a default local x64 MSVC host shows the in-tree PE path; the native catalog contains no console or Wasm row

### Requirement: Library builds preserve the selected module profile

`wang build --mode lib --profile NAME` MUST check the project with the selected profile and publish only its effective policy in the archive. It MUST NOT compile under the default policy after validating a profile name. Without a selected profile, ordinary library builds and `wang build-lib` retain the default policy.

#### Scenario: Selected profile denies a reference allowed by default
- **WHEN** the selected profile denies a module used in the entry and the default policy allows the reference
- **THEN** both checking and library packaging reject the reference with E_MODULE_DENIED
- **AND** neither a new archive nor its pack manifest is published

#### Scenario: Selected profile grants a reference denied by default
- **WHEN** the selected profile grants a referenced module omitted from the default allow list
- **THEN** library packaging succeeds and the archive retains only the effective profile permissions, including base and selected denials

#### Scenario: Unknown profile or no profile
- **WHEN** an unknown profile is requested
- **THEN** library packaging fails without publishing either output
- **AND** omitting the profile still selects the same default permissions as the dedicated library command

### Requirement: Validate the Windows x64 runtime pair for the hex decoder
The Windows x64 AOT build MUST check the FS and types entries actually selected for embedding, using the linker's first-prefix rule on the canonical-first, deterministic manifest. A selected FS object MUST own the external `wang_hex_encode` function and not `wang_hex_decode`; types MUST own `wang_hex_decode` and not `wang_hex_encode`. A reference is not a definition.

#### Scenario: A tracked object and a generated object straddle the symbol move
- **WHEN** the selected objects have the old ownership, a missing definition, a duplicate owner, or are not AMD64 COFF relocatables
- **THEN** the build MUST reject them before emitting the object table with a diagnostic naming the object and the runtime regeneration script
- **AND** it MUST NOT silently substitute a backup or execute a native image

#### Scenario: Only the tracked object is present
- **WHEN** a checkout has a valid new FS and no types companion
- **THEN** a partial build MAY proceed with the explicit missing-object warning, without claiming a complete native toolchain or falling back to a VM

### Requirement: Bind selected Windows x64 types to its local sources

When a Windows x64 types asset is selected, the build MUST require exactly one matching external function definition for its input marker. The ordered manifest covers the freestanding types C file and its checked-in Windows includes. The marker MUST NOT be a public runtime operation, a PE export or a new runtime dependency.

#### Scenario: An input changed without changing the exported runtime functions

- **WHEN** the selected types object has no marker, has a stale or duplicate marker, or merely refers to the expected name
- **THEN** the build MUST refuse to embed it and point to the types-only refresh command
- **AND** it MUST NOT reinterpret a missing types companion as a validated native toolchain

#### Scenario: A developer refreshes only the types lane

- **WHEN** `scripts/build-aot-runtime.ps1 -TypesOnly` is used on a Windows x64 development checkout
- **THEN** the script MUST compile only that lane, preserve FS, sync and log, and publish to the canonical types path only after a successful compile and equal pre/post input fingerprints
- **AND** a failed compile or occupied staging slot MUST NOT replace the existing object

#### Scenario: Source-identical checkouts

- **WHEN** relative input names, ordering and file bytes are identical in different directories
- **THEN** their input markers MUST agree irrespective of absolute paths or timestamps
