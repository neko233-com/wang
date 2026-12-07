# 官方日志 `log`

Wang 把日志作为语言标准库的一等能力，而不是第三方包。API 参考 SLF4J 的级别/门面思路与 Go `slog` 的结构化字段：

- 一个进程内单例 logger，默认级别 `info`。
- 五个级别：`trace` / `debug` / `info` / `warn` / `error`。
- 一条消息 + 可选结构化字段（`json` 对象）。
- 文本或 JSON Lines 两种格式，便于直接接入 Filebeat / Vector / Fluent Bit。
- 文件 sink 按大小滚动，保留固定份数；滚动文件命名为 `<name>.1`、`<name>.2`……
- `warn` / `error` 同时写 stderr 与文件；其余级别写 stdout 与文件。
- WebAssembly 只保留 console sink；配置文件路径会显式报错，不静默丢日志。

## API

| 函数 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `log.configure` | `path: string`, `level: string`, `max_bytes: int64`, `max_files: int64` | `void` | 初始化文件 sink。`path` 为空表示仅 console；`max_bytes <= 0` 用 10 MiB；`max_files <= 0` 用 5 |
| `log.set_level` | `level: string` | `void` | 动态调整级别 |
| `log.level` | — | `string` | 当前级别名（`INFO` 等） |
| `log.set_format` | `format: string` | `void` | `text` 或 `json` |
| `log.trace` / `log.debug` / `log.info` / `log.warn` / `log.error` | `message: string` | `void` | 普通文本日志 |
| `log.info_fields` | `message: string`, `fields: json` | `void` | 结构化 info 日志 |
| `log.event` | `level: string`, `message: string`, `fields: json` | `void` | 任意级别的结构化日志 |
| `log.flush` | — | `void` | 当前实现每次写入即落盘；保留给后续缓冲实现 |

`level` 接受 `trace` / `debug` / `info` / `warn`（或 `warning`） / `error` / `off`；大小写不敏感。未知级别是运行期错误。

## 示例

```wang
fn main() {
    log.configure("logs/server.log", "debug", 10 * 1024 * 1024, 7);
    log.info("server started");
    log.info_fields("player joined", json.parse(r#"{"player":"Neko","level":42}"#));
    log.warn("low memory");
}
```

文本输出：

```text
2026-12-06T15:47:49.743Z INFO  server started
2026-12-06T15:47:49.745Z INFO  player joined level=42 player="Neko"
2026-12-06T15:47:49.755Z WARN  low memory
```

JSON Lines：

```wang
log.set_format("json");
log.info_fields("player joined", json.parse(r#"{"player":"Neko","level":42}"#));
```

```json
{"fields":{"level":42,"player":"Neko"},"level":"INFO","message":"player joined","time":"2026-12-06T15:48:25.549Z"}
```

## 滚动规则

写入前检查当前文件长度；`当前长度 + 新行长度 > max_bytes` 时滚动：

1. 删除 `<path>.<max_files>`（最旧）。
2. `<path>.<n>` 依次改名为 `<path>.<n+1>`，从 `max_files-1` 递减到 `1`。
3. 当前 `<path>` 改名为 `<path>.1`。
4. 新建 `<path>` 写入新行。

实测：`max_bytes=512`、`max_files=3`，写 40 行后目录为 `roll.log`（320 B）、`roll.log.1`、`roll.log.2`、`roll.log.3`（各 480 B）。

## 平台边界

- native 解释器：console + file 全可用。
- wasm：console 可用；`log.configure` 传非空路径会报 `log file sink is not available in the WebAssembly runtime`。
- wang2cpp AOT：`log.*` 已实现 console + file sink + 滚动 + JSON Lines；`examples/logging.wang` 的 AOT 产物与解释器输出一致。
- wang2cpp AOT 的文件写入使用进程内互斥；与解释器一样不提供跨进程日志轮转协调。

## 与 SLF4J / slog 的对应

| 需求 | Wang |
|---|---|
| 门面 + 实现分离 | `log` 命名空间是稳定门面；文件/console sink 内置于运行时 |
| 级别过滤 | `configure` / `set_level` |
| 参数化消息 | 结构化字段 `log.event` / `log.info_fields`，避免字符串拼接 |
| 结构化输出 | JSON Lines 或 `key=value` 文本 |
| 滚动与保留 | `max_bytes` + `max_files` |
| 多后端 | native 文件/console；wasm console；wang2cpp 文件/console |
