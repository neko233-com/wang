# profiler — `wang pprof` 解释器函数性能分析

## Purpose

> 范围：`wang pprof` 的采样点、报告格式、文本/JSON 输出与边界。
> 不含：AOT 性能分析、内存分配采样、外部 `pprof` 格式导出。
> 实现：`crates/wang-core/src/profiler.rs`、`interp.rs::Vm::invoke`、`wang-cli/src/main.rs::cmd_pprof`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-instrumentation | 解释器函数级 inclusive 采样 | [implemented] |
| R2-cli | `wang pprof` 文本与 JSON 输出 | [implemented] |
| R3-boundaries | 采样语义与边界 | [implemented] |
| R4-worker-aggregation | 跨 worker 共享 sink 聚合 | [implemented] |
| R5-otel-bridge | OTel 事件接口与 OTLP/JSON 序列化 | [partial] |

---

## Requirements

### Requirement: R1-instrumentation — 解释器函数级 inclusive 采样 [implemented]

`Vm` MUST 提供显式 `enable_profiler()`；启用后每次 `Vm::invoke` MUST 记录一次函数样本，包含函数全限定键、调用次数与 inclusive wall time。未启用时 MUST 不引入计时开销。

- 依据：`interp.rs::Vm::enable_profiler` / `invoke`；`profiler.rs::Profiler::record`
- 约束：递归函数按每次调用分别计数；调用者的 total 包含被调函数时间。
- 约束：函数键使用检查器 `FnDef.key`（如 `m0::main`），不得只记录短名导致跨模块同名冲突。
- 约束：采样值 MUST 使用 `std::time::Instant` 的单调时钟，不得用系统墙钟。

#### Scenario: R1-instrumentation 场景
- **Given** `main` 调用 `add` 两次，**When** 启用 profiler 后运行，**Then** `m0::add` 的 `calls` 为 2，`m0::main` 为 1。

### Requirement: R2-cli — `wang pprof` 文本与 JSON 输出 [implemented]

`wang pprof [PATH]` MUST 编译并解释执行程序，先输出程序自身 stdout，再输出 profiler 报告；`--top N` MUST 限制行数（`0` 表示全部）；`--json` MUST 输出 `wang-pprof/1` JSON。

- 依据：`main.rs::cmd_pprof`、`serde_json` 序列化
- 约束：文本表 MUST 含 `function`、`calls`、`total ms`、`avg us` 四列；JSON MUST 含 `format`、`elapsed_ms`、`samples`、`functions[]`。
- 约束：程序运行报错时 MUST 先打印诊断，再输出已采集报告，最终以非 0 退出。
- 约束：`--json` 输出到 stdout 时，程序自身 stdout 也在同一流中；需要纯 JSON 的调用方 MUST 使用不打印的脚本或后续版本的文件输出能力。

#### Scenario: R2-cli 场景
- **Given** `examples/hello.wang`，**When** `wang pprof examples/hello.wang --json`，**Then** stdout 含 `hello wang` 与 `"format": "wang-pprof/1"`，退出码 0。
- **Given** `examples/tour.wang`，**When** `wang pprof examples/tour.wang --top 3`，**Then** 表头后最多 3 行函数。

### Requirement: R3-boundaries — 采样语义与边界 [implemented]

profiler MUST 是 opt-in 的解释器能力；普通 `wang run` MUST NOT 启用计时。报告 MUST 明确为 inclusive wall time，不得宣称 CPU time、分配采样或逐行归因。

- 依据：`Vm::new` 中 `profiler: None`；`cmd_run` 不调用 `enable_profiler`
- 约束：builtin 不单独成行，其耗时归入调用它的 Wang 函数。
- 约束：AOT / wasm 当前不提供 profiler；文档不得写成全后端可用。
- 约束：采样精度与平台时钟一致，不承诺微秒级以下差异。

#### Scenario: R3-boundaries 场景
- **Given** `wang run examples/hello.wang`，**When** 观察输出，**Then** 不出现 `profile:` 行。
- **Given** `wang pprof` 文档，**When** 描述输出，**Then** 使用 "inclusive wall time"，不写成 "CPU profile"。

### Requirement: R4-worker-aggregation — 跨 worker 共享 sink 聚合 [implemented]

profiler MUST 使用进程级共享 sink：入口 VM 启用 profiler 时安装共享状态，调度器 worker VM 将样本写入同一聚合状态，并按 `main` / `worker-<index>` 打标。报告中的调用计数与 inclusive 时间 MUST 合并所有 tag。

#### Scenario: R4-worker-aggregation 场景
- **Given** 4 个 `wang func worker(...)` 任务各调一次 `compute`，**When** `wang pprof --json`，**Then** `m0::worker` 与 `m0::compute` 的 `calls` 均为 4，`m0::main` 为 1，`samples = 9`。

**R4-worker-aggregation 约束与验证依据**

- 依据：`profiler.rs::activate_global/global/Profiler::attach/record_shared`；`interp.rs` invoke 挂钩的 global 回退分支；`scheduler.rs::worker_loop` 的 `set_profiler_tag`
- 约束：非 worker VM 在未启用 profiler 时 MUST NOT 回退写入全局 sink（避免测试/嵌入场景跨 VM 串数据）。
- 约束：JSON 必须保持 `wang-pprof/1` 既有字段；core 侧 `workers()` / `worker_samples()` 暴露分 tag 计数，CLI JSON 顶层 `workers` 字段由 CLI 车道补齐。
- 约束：每个 `enable_profiler()` 安装新的共享 inner；旧 VM 持有的 `Arc` 保活，保证同进程多次运行隔离。

### Requirement: R5-otel-bridge — OTel 事件接口与 OTLP/JSON 序列化 [partial]

core MUST 提供默认关闭的轻量事件 sink：span start/end、counter、histogram；禁用时 MUST 只做 relaxed atomic 判断、不分配。sink MUST 能序列化为与 `wang-otel::otlp_json` 同构的 OTLP-ish JSON（`resource` / `metrics[]` / `spans[]`）。

#### Scenario: R5-otel-bridge 场景
- **Given** 启用 sink 后写入一个 counter 与一个 span，**When** `export_json()`，**Then** 文档含 `resource.service.name = "wang"`、counter 条目与 span 条目，且可被 `serde_json` 解析。

**R5-otel-bridge 约束与验证依据**

- 依据：`profiler.rs::OtelSink`、`otel_global/otel_enabled`；`interp.rs` invoke 的 `wang.invocations` counter 挂钩
- 约束：网络导出（collector 连接、批量、重试、TLS）MUST 标 `[planned]`/`[partial]`，core 侧只做序列化，不得打开 socket。
- 约束：Wang 语言侧 meter/tracer 对象由 `wang-otel` 库承接；core 不新增 `otel.*` 内置命名空间（内置命名空间改动走 builtins 车道）。
- 约束：AOT 产物当前无 OTel 插桩；接入点设计记录在车道报告，代码实现归 AOT 车道。
