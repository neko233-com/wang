## ADDED Requirements

### Requirement: R9-script-cli — 脚本与逐行管道
wang script MUST 在内存执行 -e/--eval 短代码、文件路径或 - 读入的源码，支持 -- 参数、--check、--error-format json 和 --profile；文件相对导入以入口所在目录为准，其他来源以当前目录为准。解析、策略和执行失败 MUST 非零退出。不得写临时源码、拼接 shell 或绕过项目模块策略。*.script.wang 的格式化 SHALL 使用脚本语法校验。

#### Scenario: 检查不执行
- **WHEN** 传入 --check
- **THEN** 检查入口及依赖但不初始化 VM、不运行用户语句。

#### Scenario: 逐行处理
- **WHEN** -e 或文件与 --each 配合
- **THEN** 编译一次，每行以 line 和从 1 开始的 lineNo 调用隐式入口，保留空行；非零返回立即停止。拒绝同一 stdin 既作源码又作数据，拒绝 --each 混用显式 main。
