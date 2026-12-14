## MODIFIED Requirements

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
