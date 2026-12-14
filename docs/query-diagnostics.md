# 工具查询诊断

`wang check <path> --json`、`wang layout <path> --json`、`wang symbols <path> --json`、`wang ir <path> --json` 不运行项目代码。成功和项目失败都在 stdout 返回一份带版本号的 JSON。项目失败仍退出 1；成功的 `diagnostics` 数组为空。

诊断保留 `file`、`line`、`column`、`end_line`、`end_column`、`severity`、`code`、`message` 和 `notes`，并增加 `span`。`span.start` 与 `span.end` 是相对于文件原始内容的 UTF-8 字节偏移，零起点、左闭右开。没有源文件或没有区间时，`span` 为 `null`。已有行和列从 1 开始，列按 Unicode 标量计数，并不是 LSP 的 UTF-16 列；用字节区间提取源码，再按客户端协议转换。

诊断按显示文件路径及区间排序（缺失值排前）。同一位置按严重等级（错误先于警告）、诊断码、消息、注释及已有诊断编码稳定排序。显示路径仍取决于调用的工作区，不保证改变工作区后输出逐字节相同。

当前查询版本标识不变。调用端应容许诊断对象新增字段。旧的 `--error-format json` 仍向 stderr 输出旧版 JSON Lines 诊断，不新增 `span`，也不使用这里的查询排序。

## 单次源码运行

`wang run <源码或包目录> --error-format json` 将项目发现、配置、类型检查、全局初始化和运行错误写为 stderr 上的既有 JSONL 诊断记录，不再附加纯文本的 `build failed` 或 `runtime error`。程序 stdout 与显式退出码不变；没有新增诊断格式。此约定不重新编码程序自己的 stderr，不适用于 `--watch` 或 `.wanglib`。
