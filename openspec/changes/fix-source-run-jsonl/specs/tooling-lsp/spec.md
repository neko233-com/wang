## ADDED Requirements

### Requirement: R12-source-run-jsonl — 单次源码运行的 JSONL 诊断

非监视的源码文件或包在显式指定 `wang run --error-format json` 时，CLI MUST 用既有 JSONL 诊断记录渲染发现、配置、检查、全局初始化及执行错误，不附加纯文本失败尾行。MUST 保持程序输出与显式返回的退出码。此契约不覆盖归档运行、监视事件或程序自身的 stderr。

#### Scenario: 下游只需逐行解析诊断

- **WHEN** Windows 上单次源码运行遇到类型错误、初始化除零、函数调用中的运行错误或未知 profile
- **THEN** CLI 以退出码 1 结束，在 stderr 返回可独立解析的诊断行，并保留已有源码位置及调用栈信息
- **AND** 正常程序的 stdout 和显式非零退出码保持原样
