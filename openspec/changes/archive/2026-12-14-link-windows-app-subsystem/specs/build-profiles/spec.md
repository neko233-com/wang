## MODIFIED Requirements

### Requirement: R1-modes — 三个打包模式与 CLI 入口 [implemented]

`wang build` MUST 接受 `--mode server|app|lib`；`wang build-bin` MUST 接受 `--mode server|app`，Windows x64 本机原生模式见 R2；`wang build-lib` MUST 继续作为 `.wanglib` 的专用入口。未知模式 MUST 报 `unknown build mode` 并以非 0 退出。

#### Scenario: R1-modes 场景
- **Given** `examples/hello.wang`，**When** `wang build examples/hello.wang --mode server -o build/server`，**Then** 生成 `build/server/hello.exe` 与 `build/server/wang.pack.json`。
- **Given** 同一文件，**When** `wang build examples/hello.wang --mode app -o build/app`，**Then** 生成 app 模式元数据，二进制可运行。
- **Given** `--mode nonsense`，**When** 构建，**Then** stderr 含 `unknown build mode`，退出码非 0。
- **Given** `--mode lib --target wasm`，**When** 构建，**Then** 报 `lib packaging writes a .wanglib; use --target native`。

**R1-modes 约束与验证依据**

- 依据：`main.rs` 的 `Command::Build` / `Command::BuildBin` / `Command::BuildLib`；`validate_binary_mode`
- 约束：模式名大小写不敏感，内部归一化为小写；`build --mode lib` 且 `--target` 非 `native` 时 MUST 报错，不得静默产出错误格式。
- 约束：`build-bin` 的默认模式是 `server`；`build-bin --mode lib` MUST 显式拒绝并提示 `build-lib`。

### Requirement: R2-native-flags — server / app 原生模式

`build`、`build --target native`、`build-bin` 和 `build-bin --backend native` MUST 直接使用 Cranelift，共享严格后端、模块策略及产物清单。Windows x64 MSVC 本机原生构建中，默认或 `server` MUST 链接控制台子系统，显式 `--mode app` MUST 直接链接 GUI 子系统。两者执行相同的 Wang `main`，不附加窗口宿主。其他平台、交叉构建、测试和 VM 包 MUST 保持原有链接行为。任何原生错误 MUST 非零退出且不得生成 VM 包。VM 必须由 `--backend vm` 或 `--vm` 显式选择；不可将两种参数合用。`--runtime` 只在显式 VM 模式可用。

#### Scenario: R2-native-flags 默认原生构建
- **WHEN** 执行 `wang build examples/hello.wang --mode app`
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

### Requirement: R5-boundaries — 模式边界与禁止事项 [implemented]

模式差异 MUST 只影响构建产物、编译选项与元数据，不得改变语言语义；同一源码在等价的 stdout 重定向下，server / app 的输出和退出码 MUST 一致。

- 依据：`main.rs` 的模式配置打包与链接；解释器路径不读取模式
- 约束：不得用模式隐式开启未实现语法或改变类型检查。
- 约束：app 模式 MUST 继续运行 Wang `main`；通过 GUI 子系统链接不等于提供窗口/GPU 宿主。
- 约束：新增模式前 MUST 先补本规格、docs 与验收命令。

#### Scenario: R5-boundaries 场景
- **Given** 同一 `examples/hello.wang`，**When** 分别以 server / app 构建并捕获 stdout 运行，**Then** 两者 stdout 均为 `hello wang, total = 10`，退出码 0。
