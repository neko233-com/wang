## Why
Kiri Linux 运行全套测试时，唯一失败来自尝试打开 kernel32.dll 的 Windows FFI 用例。

## What Changes
使用现有注解语法为单个测试声明目标系统，避免条件提前返回导致虚假通过。

## Capabilities

### Modified Capabilities
- testing-runner: 跨平台的测试发现与严格执行。

## Impact
VM、native 和一个 FFI 用例；不改变 FFI 行为和语言语法。
