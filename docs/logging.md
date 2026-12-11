# `log` 官方日志包

`log` 是零托管运行时依赖的结构化日志门面：层级过滤、`{}` 占位符、可选结构化字段、console / file / rolling-file appender、两种输出格式。所有格式化与滚动由运行时自身实现，不引入任何日志 crate。

> 状态：**解释器端 [implemented]**；**wang2cpp（C++ 运行时）** 与 **Cranelift native AOT** 均已镜像最小面：四级入口（debug/info/warn/error）、`{}` 占位符校验、pattern+json 双格式、固定时钟注入、条数/大小滚动与确定性命名、二进制写（纯 LF），文件 appender 下三端逐字节对齐（两格式各四文件 SHA256 全 match，见下）。
>
> 本轮收口：`max_bytes` 按**写入字节数**滚动，解释器 + native 实测通过（用例 `size_based_rotation_respects_byte_budget`，断言每个滚动文件 ≤ 上限字节、文件数 ≥ 2、无半行）；native console 镜像已接（`WriteFile` 二进制写，warn/error → stderr，其余 → stdout，UTF-8 无 BOM）。
>
> 仍未对齐项：
> - **结构化字段键序**：`info_fields`/`event` 未做插入序对齐。解释器 `serde_json::Map` 与 w2cpp `std::map` 都在解析期按键排序，插入序已丢失；不开全局 `preserve_order`。native 侧 `wang_log_record` 无 fields 句柄，`info_fields`/`event` 代码生成期报 unsupported。本轮已落地独立保序模型 `json_order`（见 `docs/json.md`），旧 `json.*` 与日志 fixture 未改，既有 8 文件哈希**无需重新基线**。
> - **报错 span**：运行期/日志错误文本未在三端统一拼入 `<相对路径>:<line>:<col>`；解释器诊断可在独立行渲染 `--> path:line:col`，w2cpp/native 失败路径不携带源码位置。
>
> 门禁实测（debug CLI）：解释器 `log.test.wang` 5/5；native `log.test.wang` 5/5。`log` 是 builtin 命名空间（同 `json` / `math`），无 `stdlib/log.wang` 门面：Wang 无变参函数，无法在 `.wang` 侧干净包装可变占位符参数。三端文件/console 哈希比对走 `scripts/log-parity.ps1`（幂等；不可用后端标 `SKIP`）。

## 层级与 API

| 函数 | 参数 | 说明 |
|---|---|---|
| `Log.Trace` | `template, ...args` | TRACE 级 |
| `Log.Debug` | `template, ...args` | DEBUG 级 |
| `Log.Info` | `template, ...args` | INFO 级 |
| `Log.Warn` | `template, ...args` | WARN 级 |
| `Log.Error` | `template, ...args` | ERROR 级 |
| `Log.InfoFields` | `message: string, fields: json` | 带结构化字段记录 |
| `Log.Event` | `level, message, fields: json` | 按指定级别记录 |
| `Log.Configure` | `path, level, max_bytes, max_files` | 配置文件路径、级别、单文件上限字节、保留份数 |
| `Log.SetLevel` | `level: string` | `trace`/`debug`/`info`/`warn`/`error`/`off` |
| `Log.SetFormat` | `format: string` | `pattern`（兼容旧名 `text`）/ `json` |
| `Log.SetAppender` | `kind: string` | `console` / `file` / `both`（默认 `both`） |
| `Log.SetLogger` | `name: string` | `%logger` 槽位取值，默认 `app` |
| `Log.SetMaxLines` | `n: int64` | 按条数滚动；`0` 关闭条数滚动（默认） |
| `Log.SetClock` | `ms: int64` | 固定时钟（epoch 毫秒）；负值恢复宿主时钟。仅测试用 |
| `Log.Level` | — | 当前级别名 |
| `Log.Flush` | — | 占位，空操作 |

默认配置等同 logback 惯例：console + rolling file，INFO 级，单文件 10 MB，保留 7 份。

## 占位符

`{}` 按出现顺序依次替换为后续参数的显示形态；**不在调用前拼字符串**，级别被过滤时不付格式化成本。占位符个数必须等于参数个数，否则运行期报错：

```
error: runtime error: log message has 2 placeholder(s) `{}` but 1 argument(s)
```

> Wang 字符串内 `{expr}` 是插值语法；要写字面占位符需转义为 `\{\}`：
>
> ```wang
> Log.Info("player \{} scored \{}", "Neko", 427);
> ```

## 两种输出格式

### pattern（默认）

布局：`%d %-5level [%logger] %msg%n`。支持槽位：`%d`（UTC ISO 时间戳）、`%level`、`%-5level`（左对齐宽 5）、`%logger`、`%msg`、`%n`。

实测样本（固定时钟 `1765372800000`）：

```text
2025-12-10T13:20:00.000Z INFO  [shop] player Neko scored 427
2025-12-10T13:20:00.000Z WARN  [shop] disk pressure 91%
```

### json

一行一个 JSON 对象，固定字段顺序：`timestamp` / `level` / `logger` / `message` / `fields` / `stack` / `code` / `span`。未采集到的 `fields`/`stack`/`code`/`span` 为 `null`。

实测样本（同一固定时钟）：

```json
{"timestamp":"2025-12-10T13:20:00.000Z","level":"INFO","logger":"shop","message":"player Neko scored 427","fields":null,"stack":null,"code":null,"span":null}
{"timestamp":"2025-12-10T13:20:00.000Z","level":"WARN","logger":"shop","message":"disk pressure 91%","fields":null,"stack":null,"code":null,"span":null}
```

## 滚动策略与确定性

- 触发：按大小（写入后超过 `max_bytes`）**或**按条数（已写行数达到 `max_lines`）。
- 命名固定序列：`app-YYYY-MM-DD.N.log`，日期取自注入时钟，序号从 1 递增，最旧份数超出 `max_files` 时删除。
- 测试通过 `Log.SetClock(<fixed ms>)` 钉住时钟；同一用例双跑，文件名序列与内容逐字节一致（SHA256 比对全部 match）。

条数滚动实测（`max_lines=2`，7 条记录，固定时钟）：

| 文件 | 体积 | 内容 |
|---|---|---|
| `app.log` | 0.01 MB（45 B） | `line 6` |
| `app-2025-12-10.1.log` | 0.01 MB（90 B） | `line 4`, `line 5` |
| `app-2025-12-10.2.log` | 0.01 MB（90 B） | `line 2`, `line 3` |
| `app-2025-12-10.3.log` | 0.01 MB（90 B） | `line 0`, `line 1` |

## 后端逐字节比对（固定时钟 `1765372800000`）

同一用例、同一时钟，解释器 / wang2cpp / Cranelift native 三端产出四文件 SHA256 全 match（三列哈希一致）。

**pattern**

| 文件 | 解释器 | wang2cpp | native |
|---|---|---|---|
| `app.log` | `C2AEC3F596D4249296043C25BDBDC9744DA542E071794C8E6B77C32CDADEFB60` | 同左 | 同左 |
| `app-2025-12-10.1.log` | `C2BACC272626E9DB04B15C6469DBBCB4217114E31A3B4FA5D9CAE347560D1BEF` | 同左 | 同左 |
| `app-2025-12-10.2.log` | `E73494E08CDF09397EADD8EAA302D52E927508C56C4ED804B3E3256F2DB6AA1C` | 同左 | 同左 |
| `app-2025-12-10.3.log` | `A6A70AC42E9F30A2D5484FCD0E1F0C9F4195D5DDB1E4CCB00EE6111A73CA6AAA` | 同左 | 同左 |

**json**

| 文件 | 解释器 | wang2cpp | native |
|---|---|---|---|
| `app.log` | `8EB4DBEFD286B774A616B5ACB333275E07D40F0D83721E34BC54A5D8ED0AD7A9` | 同左 | 同左 |
| `app-2025-12-10.1.log` | `DEBCEF443E2D6FF1DF148D41C024C3E1CC45B6BB3320072D6D714471DB549032` | 同左 | 同左 |
| `app-2025-12-10.2.log` | `5750DE780D5CBC616F988635B44DF65982A954DDBB7D11712770DA014683DFEA` | 同左 | 同左 |
| `app-2025-12-10.3.log` | `CF38F27557689B9EA1224A6D02AF851CDE731342CF34ED20D40FA35977FAD1D2` | 同左 | 同左 |

占位符个数不符反例（`Log.Info("a \{} \{}", 1)`）：三端均退出 1，错误正文一致 `log message has 2 placeholder(s) `{}` but 1 argument(s)`；前缀不同（解释器 `error: runtime error:`，wang2cpp / native `wang: runtime error:`），后端不输出源码 `file:line:col` span。

### console / 文件 appender 三端字节比对（固定时钟 `1765372800000`）

`scripts/log-parity.ps1` 跑同一最小样例（一条 INFO + 一条 WARN，`both` appender，pattern 布局），三端分别重定向 stdout/stderr 并收集 `app.log`，按 SHA256 + 字节数比对。本轮实测三端全 `MATCH`：

| 产物 | 字节数 | SHA256（前 16） | 解释器 | native | wang2cpp |
|---|---|---|---|---|---|
| `app.log` | 115 | `b421d2d86286f4fd` | MATCH | MATCH | MATCH |
| `stdout.txt` | 60 | `ba5918a5b1c7f1e8` | MATCH | MATCH | MATCH |
| `stderr.txt` | 56 | `544de4be65432736` | MATCH | MATCH | MATCH |

console 出口：解释器 warn/error → stderr，其余 → stdout；w2cpp 同口径；native C 端经 `GetStdHandle` + `WriteFile` 二进制写，同样 warn/error → stderr，其余 → stdout，UTF-8 无 BOM，字面 `\n` 不转 `\r\n`。

## 边界

- 时钟只在测试入口注入；生产路径仍读宿主时钟。
- 字段 `stack` / `code` / `span` 保留位，当前不采集，序列化为 `null`。
- 解释器以外后端的对齐清单见 `agent-rule/specs/logging/spec.md` 的端到端状态列。
