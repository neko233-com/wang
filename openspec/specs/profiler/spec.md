# profiler — `wang pprof` 解释器函数性能分析

> 范围：`wang pprof` 的采样点、报告格式、文本/JSON 输出与边界。
> 不含：AOT 性能分析、内存分配采样、外部 `pprof` 格式导出。
> 实现：`crates/wang-core/src/profiler.rs`、`interp.rs::Vm::invoke`、`wang-cli/src/main.rs::cmd_pprof`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-instrumentation | 解释器函数级 inclusive 采样 | [implemented] |
| R2-cli | `wang pprof` 文本与 JSON 输出 | [implemented] |
| R3-boundaries | 采样语义与边界 | [implemented] |

---

### R1-instrumentation — 解释器函数级 inclusive 采样 [implemented]

`Vm` MUST 提供显式 `enable_profiler()`；启用后每次 `Vm::invoke` MUST 记录一次函数样本，包含函数全限定键、调用次数与 inclusive wall time。未启用时 MUST 不引入计时开销。

- 依据：`interp.rs::Vm::enable_profiler` / `invoke`；`profiler.rs::Profiler::record`
- 约束：递归函数按每次调用分别计数；调用者的 total 包含被调函数时间。
- 约束：函数键使用检查器 `FnDef.key`（如 `m0::main`），不得只记录短名导致跨模块同名冲突。
- 约束：采样值 MUST 使用 `std::time::Instant` 的单调时钟，不得用系统墙钟。

#### 场景
- **Given** `main` 调用 `add` 两次，**When** 启用 profiler 后运行，**Then** `m0::add` 的 `calls` 为 2，`m0::main` 为 1。

### R2-cli — `wang pprof` 文本与 JSON 输出 [implemented]

`wang pprof [PATH]` MUST 编译并解释执行程序，先输出程序自身 stdout，再输出 profiler 报告；`--top N` MUST 限制行数（`0` 表示全部）；`--json` MUST 输出 `wang-pprof/1` JSON。

- 依据：`main.rs::cmd_pprof`、`serde_json` 序列化
- 约束：文本表 MUST 含 `function`、`calls`、`total ms`、`avg us` 四列；JSON MUST 含 `format`、`elapsed_ms`、`samples`、`functions[]`。
- 约束：程序运行报错时 MUST 先打印诊断，再输出已采集报告，最终以非 0 退出。
- 约束：`--json` 输出到 stdout 时，程序自身 stdout 也在同一流中；需要纯 JSON 的调用方 MUST 使用不打印的脚本或后续版本的文件输出能力。

#### 场景
- **Given** `examples/hello.wang`，**When** `wang pprof examples/hello.wang --json`，**Then** stdout 含 `hello wang` 与 `"format": "wang-pprof/1"`，退出码 0。
- **Given** `examples/tour.wang`，**When** `wang pprof examples/tour.wang --top 3`，**Then** 表头后最多 3 行函数。

### R3-boundaries — 采样语义与边界 [implemented]

profiler MUST 是 opt-in 的解释器能力；普通 `wang run` MUST NOT 启用计时。报告 MUST 明确为 inclusive wall time，不得宣称 CPU time、分配采样或逐行归因。

- 依据：`Vm::new` 中 `profiler: None`；`cmd_run` 不调用 `enable_profiler`
- 约束：builtin 不单独成行，其耗时归入调用它的 Wang 函数。
- 约束：AOT / wasm 当前不提供 profiler；文档不得写成全后端可用。
- 约束：采样精度与平台时钟一致，不承诺微秒级以下差异。

#### 场景
- **Given** `wang run examples/hello.wang`，**When** 观察输出，**Then** 不出现 `profile:` 行。
- **Given** `wang pprof` 文档，**When** 描述输出，**Then** 使用 "inclusive wall time"，不写成 "CPU profile"。
