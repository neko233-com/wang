## ADDED Requirements

### Requirement: R13-archive-run-jsonl — 单次归档运行的 JSONL 诊断

非监视的 `wang run app.wanglib --error-format json` MUST 保留常规归档验证、程序参数、输出与显式退出码，并以既有 JSONL 诊断代替 CLI 的安装提示和文本错误尾行。

#### Scenario: 归档尚未成功打开

- **WHEN** 显式请求 JSON 诊断且归档打开或验证失败
- **THEN** CLI 退出 1，将现有打开错误作为一条无定位的 JSON 诊断输出，不附加安装提示或文本尾行

#### Scenario: 成功打开后初始化或执行失败

- **WHEN** VM 在全局初始化或入口执行期间返回诊断
- **THEN** CLI 退出 1，在 stderr 上逐条保留其原有的归档内文件名、起止行列和调用栈注释
- **AND** 此前程序写出的 stdout 保持原样

#### Scenario: 正常返回有别于运行错误

- **WHEN** 普通归档返回用户选择的退出码，包括非零状态
- **THEN** CLI 保留该退出码，不为此合成错误记录
- **AND** 该选项不转换程序自己的 stderr，也不更改文本模式、监视事件或嵌入式执行入口
