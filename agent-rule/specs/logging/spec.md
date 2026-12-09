# logging — 官方结构化日志与滚动文件

> 范围：`log` 命名空间的级别、结构化字段、文本/JSON Lines 格式、按大小滚动、平台可用面。
> 实现：`crates/wang-core/src/logging.rs`、`crates/wang-core/src/builtins.rs`、`crates/wang-core/src/checker.rs`；示例 `examples/logging.wang`；文档 [`../../../docs/logging.md`](../../../docs/logging.md)。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-api | `log` 门面与级别 API | [implemented] |
| R2-structured | 结构化字段与 JSON Lines | [implemented] |
| R3-rolling | 按大小滚动 + 保留份数 | [implemented] |
| R4-platform | native / wasm / AOT 可用面 | [implemented]（native/AOT 文件，wasm console） |
| R5-concurrency | 协程/多线程下的写入安全 | [implemented]（配置互斥 + 文件锁串行） |

### R1-api — `log` 门面与级别 API [implemented]

`log` 是官方标准库命名空间，MUST 提供 `configure` / `set_level` / `level` / `set_format` / `trace` / `debug` / `info` / `warn` / `error` / `info_fields` / `event` / `flush`。级别为 `trace < debug < info < warn < error < off`，默认 `info`。

- 依据：`builtins.rs` `"log.*"` 分派；`checker.rs` 签名；`logging.rs::Level`
- 约束：未知级别 MUST 返回 `unknown log level \`...\``，不得静默回退。
- 约束：`configure` 的 `max_bytes <= 0` 用 10 MiB，`max_files <= 0` 用 5。
- 约束：`log.set_format` 只接受 `text` / `json`，其他值报错。

#### 场景
- **Given** 默认配置，**When** `log.debug("x")`，**Then** 因默认 `info` 级别被过滤，不写文件/console。
- **Given** `log.set_level("debug")` 后，**When** `log.debug("x")`，**Then** 写入一条 DEBUG 记录。

### R2-structured — 结构化字段与 JSON Lines [implemented]

`log.info_fields(message, fields)` 与 `log.event(level, message, fields)` MUST 接受 `json` 对象作为字段；文本格式输出 `key=value`，JSON 格式输出单行 JSON 对象，字段值保留 JSON 类型。字段名排序按 `serde_json::Map` 的字典序。

- 依据：`logging.rs::record` / `fields_text` / `value_to_json`
- 约束：JSON 模式 MUST 每行一个对象（JSON Lines），便于 sidecar 采集。
- 约束：JSON 模式下消息与字段由 `serde_json` 转义，裸换行不会破坏行结构；文本模式不转义消息中的换行，调用方应避免在单条消息中输出裸换行。

#### 场景
- **Given** `log.set_format("json"); log.info_fields("player joined", json.parse(r#"{"player":"Neko","level":42}"#));`，**When** 运行，**Then** 文件出现一行 `{"fields":{"level":42,"player":"Neko"},"level":"INFO",...}`。
- **Given** 文本模式，**When** 写入同样字段，**Then** 输出 `player joined level=42 player="Neko"`。

### R3-rolling — 按大小滚动 + 保留份数 [implemented]

写入前 MUST 检查当前文件长度；`当前长度 + 新行长度 > max_bytes` 时滚动：删除 `<path>.<max_files>`，将 `<path>.<n>` 改名为 `<path>.<n+1>`，把当前文件改名为 `<path>.1`，再新建当前文件。

- 依据：`logging.rs::append_rolling` / `rotate` / `numbered`
- 约束：滚动 MUST 先删最旧、再从大到小改名，避免覆盖。
- 约束：`max_files` 至少为 1；0/负数按 5 处理。
- 约束：目录不存在时 MUST 自动创建。
- 实测：`max_bytes=512`、`max_files=3` 写 40 行，得到 `roll.log`、`roll.log.1`、`roll.log.2`、`roll.log.3`，各归档 480 B。

#### 场景
- **Given** 当前文件 480 B、新行 40 B、`max_bytes=512`，**When** 写入，**Then** 触发滚动，新行进入新 `roll.log`。
- **Given** 已有 `.1`、`.2`，**When** 再次滚动，**Then** `.2`→`.3`，`.1`→`.2`，当前→`.1`。

### R4-platform — native / wasm / AOT 可用面 [implemented]

- native 解释器：console + file 全可用。
- wasm：console 可用；非空文件路径 MUST 报 `log file sink is not available in the WebAssembly runtime`。
- wang2cpp AOT：console + file + 按大小滚动 + JSON Lines 全可用；`examples/logging.wang` 的 AOT 产物与解释器输出一致。

- 依据：`logging.rs` 的 `cfg(target_arch = "wasm32")` 分支；`wang2cpp_runtime.hpp::w_builtin` 的 `log.*` 分支与 `WLoggerState`
- 约束：平台不支持时必须显式错误，不能静默丢弃日志。

#### 场景
- **Given** wasm 运行时，**When** `log.configure("logs/app.log", "info", 0, 0)`，**Then** 返回 wasm 文件 sink 不可用诊断。
- **Given** AOT 产物，**When** 调用 `log.info_fields`，**Then** 输出与解释器同格式的 `key=value` 记录并写入同一路径。

### R5-concurrency — 协程/多线程下的写入安全 [implemented]

logger 配置由 `Mutex<LoggerState>` 保护；`append_rolling` 全程持有独立文件锁 `FILE_LOCK`，把“长度判断 → 滚动改名 → 追加写入”串行化；`go` 协程共享同一进程 logger。

- 依据：`logging.rs::state`、`FILE_LOCK`、`append_rolling`
- 约束：滚动判断与追加写入 MUST 在同一文件锁内完成，避免两个线程同时判断需要滚动而互相覆盖。
- 约束：日志器不得在热路径每帧写大量结构化字段；游戏关键帧应使用级别过滤。
- 约束：跨进程并发写同一日志文件不在保证范围内；多进程应各写独立文件或交给采集器聚合。

#### 场景
- **Given** 两个 `go` 协程同时 `log.info`，**When** 运行，**Then** 文件行不互相截断（单行小于 PIPE_BUF 时）。
- **Given** 高频滚动，**When** 并发写入，**Then** 不 panic；极端竞争下允许出现一次额外滚动文件。
