# runtime-analysis — `wang analysis` 在线堆/栈/性能分析

## Purpose

> 范围：`wang analysis` 一次性报告、`--serve` NDJSON 端点、VM 分析快照与边界。
> 不含：AOT/wasm 分析、native 采样 profiler、远程鉴权与 TLS。
> 实现：`crates/wang-core/src/analysis.rs`、`interp.rs`、`value.rs`、`wang-cli/src/main.rs::cmd_analysis`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-sink | VM 栈/堆/调用计数快照 | [implemented] |
| R2-report | 一次性文本/JSON 报告 | [implemented] |
| R3-serve | TCP NDJSON 在线命令 | [implemented] |
| R4-errors | 错误定位与诊断文本 | [implemented] |
| R5-boundaries | 采样语义、安全与后端边界 | [implemented] |

---

## Requirements

### Requirement: R1-sink — VM 栈/堆/调用计数快照 [implemented]

`Vm::attach_analysis(sink)` MUST 启用函数 profiler 并把当前函数栈、堆存活槽位与调用计数发布到 `AnalysisSink`；`AnalysisSink` MUST 可跨线程读取。

- 依据：`analysis.rs::AnalysisSink::enter/exit/set_heap/finish`；`interp.rs::Vm::invoke`；`value.rs::heap_live_count`
- 约束：`enter` 在函数体执行前压栈，`exit` 在函数体结束或报错后弹栈；栈 MUST 以最外层函数在前。
- 约束：堆计数 MUST 用 `heap_live_count()` 的弱引用存活判定；运行时已无收集器，采样只读注册表、不清容器、不触发回收。
- 约束：采样锁不得跨越用户代码执行；不得在持锁时调用 VM。

#### Scenario: R1-sink 场景
- **Given** `main` 调用 `tick`，**When** 在 `tick` 内查询，**Then** stack 为 `["m0::main","m0::tick"]`。
- **Given** 程序结束，**When** 查询 snapshot，**Then** status 为 `exited` 或 `error`，stack 为空，profile 含 `m0::main`。

### Requirement: R2-report — 一次性文本/JSON 报告 [implemented]

`wang analysis [PATH]` MUST 用解释器执行程序并输出 `wang-analysis/1` 报告；`--json` MUST 输出单个 JSON 文档，程序 stdout MUST 收进 `stdout` 字段，不得污染 JSON 流。

- 依据：`main.rs::cmd_analysis` 的 report 分支；`BufferHost`
- 约束：JSON MUST 含 `format`、`status`、`calls`、`live_slots`、`stack`、`exit_code`、`error`、`error_detail`、`elapsed_ms`、`stdout`、`profile`。
- 约束：文本模式 MUST 先输出程序 stdout，再输出 `analysis:` 摘要与函数表。
- 约束：运行时错误 MUST 返回非 0；JSON 仍须完整输出报告。

#### Scenario: R2-report 场景
- **Given** `examples/hello.wang`，**When** `wang analysis examples/hello.wang --json`，**Then** stdout 可被 `serde_json` 解析，`status` 为 `exited`，`stdout` 含 `hello wang`。
- **Given** 数组越界程序，**When** `wang analysis bad.wang --json`，**Then** `status` 为 `error`，`error_detail` 含文件、行号与 caret，退出码非 0。

### Requirement: R3-serve — TCP NDJSON 在线命令 [implemented]

`wang analysis PATH --serve --addr HOST:PORT` MUST 在程序运行期间提供逐行 JSON 命令端点；支持 `snapshot`、`heap`、`stack`、`profile`、`status`、`quit`。

- 依据：`main.rs::serve_analysis` / `serve_analysis_client` / `analysis_command`
- 约束：每个请求一行 JSON，每个响应一行 JSON；未知命令 MUST 返回 `{"event":"error"}`，不得关闭连接。
- 约束：`quit` MUST 返回 `{"event":"bye"}` 后关闭服务；`--idle-timeout` 为程序退出后保留端点的秒数，`0` 立即关闭。
- 约束：服务端默认只绑定 `127.0.0.1`；不得宣称有鉴权/TLS。

#### Scenario: R3-serve 场景
- **Given** `--serve --addr 127.0.0.1:19998`，**When** 发送 `{"cmd":"heap"}`，**Then** 收到 `{"event":"heap","live_slots":...}`。
- **Given** 发送 `{"cmd":"nope"}`，**When** 服务处理，**Then** 收到 `{"event":"error","message":"unknown command ..."}`，连接仍可用。

### Requirement: R4-errors — 错误定位与诊断文本 [implemented]

分析快照 MUST 同时保存首条错误消息与完整渲染诊断；`error_detail` MUST 复用 `render_diagnostics`，含文件、行列、源码行、caret 与调用栈 note。

- 依据：`interp.rs::run` 包装层；`source.rs::render_diagnostics`
- 约束：不得另造错误文本格式；不得只保存 message 而丢掉位置。
- 约束：错误后 stack MUST 清空，避免把已回卷的帧当作在线栈。

#### Scenario: R4-errors 场景
- **Given** `xs[0]` 越界，**When** 读取 `error_detail`，**Then** 含 `array index 0 out of bounds` 与 `-->` 行。

### Requirement: R5-boundaries — 采样语义、安全与后端边界 [implemented]

分析接口 MUST 明确为“最近一致快照”，不得宣称 STW、逐字节堆分析或 CPU sample；AOT/wasm MUST 明确不支持。

- 依据：`AnalysisSink` 的 `Mutex<AnalysisState>`；`Vm` 仅解释器持有；`cmd_analysis` 仅走 `Vm`
- 约束：heap 是容器/对象槽位数，不是 RSS/字节数；profile 是 inclusive wall time。
- 约束：`AnalysisSink` 读取的 profile 与 `wang pprof` 共用进程级共享 sink，worker VM 帧已聚合；分 tag 计数见 profiler R4。
- 约束：TCP 无鉴权、无 TLS；文档 MUST 提示只绑定 loopback 或可信网络。
- 约束：不得把 `wang analysis` 当作 AOT 产物的线上诊断；AOT 需要单独的调试信息与采样方案。

#### Scenario: R5-boundaries 场景
- **Given** AOT 二进制，**When** 运行，**Then** 不出现 `wang analysis` 端点。
- **Given** `wang analysis` 文档，**When** 描述堆指标，**Then** 使用“存活槽位”，不写成“堆字节数”。
