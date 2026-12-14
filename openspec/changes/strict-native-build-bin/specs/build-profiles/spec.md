## MODIFIED Requirements

### Requirement: R2-native-flags — server / app 原生模式

`build`、`build --target native`、`build-bin` 和 `build-bin --backend native` MUST 直接使用 Cranelift，共享严格后端、模块策略及产物清单。server 和 app 仅区分元数据，不注入窗口宿主。任何原生错误 MUST 非零退出且不得生成 VM 包。VM 必须由 `--backend vm` 或 `--vm` 显式选择；不可将两种参数合用。`--runtime` 只在显式 VM 模式可用。

#### Scenario: R2-native-flags 默认原生构建
- **WHEN** 执行 `wang build examples/hello.wang --mode app`
- **THEN** 清单包含 `bin-aot` 和 `app`，程序输出 `hello wang, total = 10`。

#### Scenario: 原生构建失败不生成 VM 包
- **WHEN** 默认或显式原生构建遇到不支持的程序或工具链故障
- **THEN** 以非零退出并解释原因；不生成 VM 包。

#### Scenario: 旧路径与矛盾选项显式拒绝
- **WHEN** 指定 `--backend auto`、原生模式的 `--runtime`、同时指定 `--backend native` 和 `--vm`，或调用已废弃的 `build-cpp`
- **THEN** 命令失败；不会生成构建产物。
