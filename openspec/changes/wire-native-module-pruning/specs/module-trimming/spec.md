## ADDED Requirements

### Requirement: T7-hosted-linux — Linux hosted 运行时按节裁剪
Linux hosted AOT MUST 仅链接使用的运行时函数与数据节，musl 目标使用静态链接；不允许为未实现接口生成成功桩。编译选项变更必须使旧运行时对象缓存失效。

#### Scenario: Linux 整数程序
- **WHEN** 在配置 musl C 工具链的 Linux 上构建无插件的整数程序
- **THEN** 产物静态链接，未引用的 Windows 平台函数不导致链接失败，运行输出与解释器一致。
