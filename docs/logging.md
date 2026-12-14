# `Log` 官方日志包

> 新增原生结构化字段对照（待集中验收）。示例见 [logging.wang](../examples/logging.wang)，固定时钟回归见 [structured-log.test.wang](../tests/structured-log.test.wang)。

`Log` 是零托管运行时依赖的结构化日志门面：层级过滤、`{}` 占位符、可选结构化字段、console / file / rolling-file appender、两种输出格式。所有格式化与滚动由运行时自身实现，不引入任何日志 crate。

> 状态：**解释器端 [implemented]**；**Cranelift native AOT** 已覆盖最小集合：四级入口（debug/info/warn/error）、`{}` 占位符校验、pattern+json 双格式、固定时钟注入、条数/大小滚动与确定性命名、二进制写（纯 LF），文件 appender 下的历史三端比对见下。当前 native Windows x64 还支持 Trace。
>
> 本轮收口：`max_bytes` 按**写入字节数**滚动，解释器 + native 实测通过（用例 `size_based_rotation_respects_byte_budget`，断言每个滚动文件 ≤ 上限字节、文件数 ≥ 2、无半行）；native console 镜像已接（`WriteFile` 二进制写，warn/error → stderr，其余 → stdout，UTF-8 无 BOM）。
>
> 已知边界：普通 JSON 对象按键排序，不承诺插入顺序；独立保序模型见 [json](json.md)。解释器会报告源码位置，原生运行时错误暂不携带源码 span。
>
> 门禁实测（debug CLI）：解释器 `log.test.wang` 5/5；native `log.test.wang` 5/5。`Log` 是 builtin 命名空间（同 `Json` / `Math`），无 `stdlib/log.wang` 门面：Wang 无变参函数，无法在 `.wang` 侧干净包装可变占位符参数。`scripts/log-parity.ps1` 仍含旧版小写调用，不作为本次验收依据。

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

## 结构化字段

`Log.InfoFields(message, fields)` 使用 INFO；`Log.Event(level, message, fields)` 接收动态级别。两者都把消息当作字面文本，`{}` 不触发占位符替换。参数先求值一次；低于阈值时跳过字段渲染与写入。

```wang
let fields = Json.Parse(r#"{"player":"Neko","level":42}"#);
Log.InfoFields("player joined", fields);
Log.Event("warning", "player left", fields);
```

pattern 在消息后追加 `level=42 player="Neko"`。空对象不留尾空格；数组或标量写成 `fields=<紧凑 JSON>`。JSON 布局的 `fields` 保留原始值类型，不把对象再编码成字符串。对象键按普通 JSON 的字典序输出，嵌套对象也排序。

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

## Linux x86_64 原生验收

2026-12-13，Kiri / Alpine musl 下运行 `pwsh -NoProfile -File scripts/verify-hosted-linux.ps1` 中的日志探针：固定时钟下，解释器和 Cranelift 的 stdout、stderr 分别逐字节相同。文件用例覆盖中文路径、嵌套目录、条数和字节轮换、长消息与过滤时的求值。两个平台共用渲染器，POSIX 用互斥锁串行化单条记录的渲染、轮换和写入，不保证多个进程共享同一文件。路径最多 1999 字节且不含 NUL，logger 最多 255 字节；结构化字段不在本次 native 验收内。

## Windows x64 原生验收

Cranelift 自研链接器使用嵌入的 `runtime-log-x64-windows.obj`。改动 `log_runtime.c` 后先用 `pwsh -NoProfile -File scripts/build-aot-runtime.ps1` 重建，再编译 CLI；不要把旧对象与新参数表 ABI 混用。

```powershell
$wang = (Resolve-Path target/debug/wang.exe).Path
$fixture = 'tests/native-log.test.wang'
& $wang test $fixture
& $wang test $fixture --native
& $wang test crates/wang-core/stdlib/tests/log.test.wang --native
& $wang run $fixture
& $wang build-bin $fixture --backend native --no-plugins -o build/native-log
& ./build/native-log/native-log_test.exe
```

新用例的 `@test` 用精确字符串断言固定时钟、文件滚动、级别过滤和参数求值顺序；`main` 用同一组记录测试 console。记录含 UTF-8、换行、引号、六个占位符以及 `uint64` 最大值。原始流按 `Process.StandardOutput.BaseStream` 与 `Process.StandardError.BaseStream` 分别读取，不合并输出，也不经 PowerShell 文本重编码。本机 Windows x64 实测：新用例解释器和 native 均为 3/3（含 6144 字节中文参数复用）；固定时钟 `1765372800000` 两端的原始流长度及 SHA256 一致：

| 流 | 字节 | SHA256 |
|---|---:|---|
| stdout（INFO、TRACE） | 243 | `7AE4E104836E4D815DD032B4FB14643B1F56D9397F04C1D084843E85705F6026` |
| stderr（WARN、ERROR） | 198 | `D15CB57C1CC09CEC27FE1F1AEE9F21677B5B317F06D4DE8D3F5146A9B592C6CF` |

native 占位符参数支持字符串、布尔、整数、浮点数；结构化 JSON 使用 `Log.InfoFields` / `Log.Event` 的独立参数，不当作占位符传入。参数表达式求值一次，通过级别检查后才按需转成字符串；不再限制四个参数或静默截断 4096 字节以上的记录。当前 Windows 文件输出使用 ANSI 路径 API，只接收无 NUL 的 ASCII 路径（最长 1999 字节），logger 名称最多 255 个 UTF-8 字节。超限或非法级别、格式、appender 显式失败。native 配置为进程级状态，未对齐解释器的线程局部配置；此处仅验证单线程日志。

## 历史三端逐字节比对（固定时钟 `1765372800000`）

以下为历史三端数据。旧后端已删除，当前 [日志对照脚本](../scripts/log-parity.ps1) 只比较解释器与 Cranelift。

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

`scripts/log-parity.ps1` 跑同一最小样例（一条 INFO + 一条 WARN，`both` appender，pattern 布局），三端分别重定向 stdout/stderr 并收集 `app.log`，按 SHA256 + 字节数比对。历史记录为三端全 `MATCH`：

| 产物 | 字节数 | SHA256（前 16） | 解释器 | native | wang2cpp |
|---|---|---|---|---|---|
| `app.log` | 115 | `b421d2d86286f4fd` | MATCH | MATCH | MATCH |
| `stdout.txt` | 60 | `ba5918a5b1c7f1e8` | MATCH | MATCH | MATCH |
| `stderr.txt` | 56 | `544de4be65432736` | MATCH | MATCH | MATCH |

console 出口：解释器 warn/error → stderr，其余 → stdout；w2cpp 同口径；native C 端经 `GetStdHandle` + `WriteFile` 二进制写，同样 warn/error → stderr，其余 → stdout，UTF-8 无 BOM，字面 `\n` 不转 `\r\n`。

## 边界

- 时钟只在测试入口注入；生产路径仍读宿主时钟。
- 字段 `stack` / `code` / `span` 保留位，当前不采集，序列化为 `null`。
- 解释器以外后端的对齐清单见 `openspec/specs/logging/spec.md` 的端到端状态列。
