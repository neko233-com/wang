# logging 规格

## Purpose

记录解释器与各编译后端的实现差异、验收条件和不在本轮支持范围内的功能。

统一结构化日志、级别过滤与输出目标在各后端的行为。

## Requirements

### Requirement: logging 约束

日志实现 MUST 遵守以下分级过滤、格式与输出约束，并明确各后端的支持范围。

#### Scenario: 为日志设置最低级别

- **WHEN** 为日志设置最低级别
- **THEN** 低于阈值的消息不会输出。

**logging 约束与验证依据**

**状态（截至本轮实测）**

| 能力 | 解释器 | wang2cpp | Cranelift native |
|---|---|---|---|
| 层级 trace/debug/info/warn/error | [implemented] | [implemented] 五级别入口 + 级别门控 | [implemented] debug/info/warn/error 入口 + 级别门控（trace 码透传） |
| `{}` 占位符 + 个数校验 | [implemented] | [implemented] 个数不符运行期报错（正文一致，前缀不同；无源码 span） | [implemented] 个数不符 `wang_fail` 退出 1，正文一致；无源码 span |
| pattern / json 双格式 | [implemented] | [implemented] 固定布局 + 8 字段有序 JSON，两格式四文件与解释器逐字节 match | [implemented] 同左，两格式四文件三端 SHA256 全 match |
| console / file / rolling-file appender | [implemented] | [implemented] file 条数/大小滚动已对齐；console 已镜像 | [implemented] file 条数/大小滚动已对齐；console 已镜像（WriteFile 二进制写，warn/error 走 stderr，其余 stdout）；`max_bytes` 按写入字节滚动，解释器 + native 实测通过 |
| 固定时钟注入 + 确定性双跑字节一致 | [implemented] | [implemented] 固定时钟注入，条数滚动序列/命名/内容与解释器一致 | [implemented] 固定时钟注入；civil-from-days 自算，无 CRT |
| `info_fields` / `event` 结构化字段、`stack`/`code`/`span` 采集 | [partial] 字段透传；**键序未保序**：底层 `serde_json::Map` 默认 BTreeMap，解析期已丢插入序；保留位不采集 | [partial] 字段经 `w_json_write` 渲染；对象存 `std::map`，同样按键排序；未保序 | [planned] 未接线：`wang_log_record` 无 fields 对象句柄，代码生成期 `info_fields`/`event` 报 unsupported |

**接口**

```
Log.Trace(template, ...args)
Log.Debug(template, ...args)
Log.Info(template, ...args)
Log.Warn(template, ...args)
Log.Error(template, ...args)
Log.InfoFields(message: string, fields: json)
Log.Event(level: string, message: string, fields: json)
Log.Configure(path, level, max_bytes, max_files)
Log.SetLevel(level)
Log.SetFormat("pattern" | "json")
Log.SetAppender("console" | "file" | "both")
Log.SetLogger(name)
Log.SetMaxLines(n: int64)
Log.SetClock(ms: int64)   // <0 恢复宿主时钟
Log.Level() -> string
Log.Flush()
```

**MUST**

1. 级别顺序 `trace < debug < info < warn < error < off`；低于阈值的记录不做格式化、不写 sink。
2. 占位符 `{}` 个数必须等于后续参数个数；不匹配时运行期报错，错误信息同时给出占位符数与参数数。
3. 级别被过滤时不得先在调用侧拼接消息字符串。
4. pattern 默认布局 `%d %-5level [%logger] %msg%n`；json 一行一对象，字段固定为
   `timestamp` / `level` / `logger` / `message` / `fields` / `stack` / `code` / `span`，
   字段顺序固定；未采集字段为 `null`。
5. 滚动按大小或条数触发；文件名 `app-YYYY-MM-DD.N.log`，序号从 1 递增，超出 `max_files` 删除最旧。
6. 时间戳来自可注入时钟；测试固定时钟后，同一用例双跑的日志文件名序列与内容逐字节一致。
7. 默认配置：console + rolling file，INFO，单文件 10 MB，保留 7 份。
8. 运行时不引入任何外部日志 crate；格式化、滚动、命名均由运行时自身实现。

**边界 / 不做**

- `stack` / `code` / `span` 为保留字段，当前不采集。
- 固定时钟仅测试入口可用；生产读宿主时钟。
- 跨后端字节一致以解释器为基准；最小面（四级 + 占位符 + 固定时钟 + 双格式 + 条数/大小滚动 + 二进制写）三端已对齐；其余未对齐项不得写成已支持。
- **结构化字段键序（未做）**：要求按插入序输出，但解释器 `serde_json::Map` 与 w2cpp `std::map` 都在解析期按键排序，插入序已丢失；不允许为日志单独开全局 `preserve_order`。要做到插入序，需先把 Wang json 对象换成保序数据模型（独立切片），在此之前 `info_fields`/`event` 不得声称键序对齐。
- **native 字段绑定（未做）**：Cranelift native 的 `wang_log_record` 只收字符串槽位，缺少 runtime 值→JSON 序列化器与 fields 句柄传参；`info_fields`/`event` 在 native 代码生成期显式报 unsupported。
- **报错 span（未做）**：运行期/日志错误文本尚未在三端统一拼入 `<相对路径>:<line>:<col>`；解释器诊断已能在独立行渲染 `--> path:line:col`，w2cpp/native 失败路径不携带源码位置。栈帧展开属独立切片。

### Requirement: Hosted Linux 日志
Linux hosted native MUST 支持级别过滤、占位符、固定时钟、pattern 与 JSON、UTF-8 文件路径、按条数和字节轮换。过滤前求值但不过早格式化。记录写入与轮换须互斥，stdout 和 stderr 的原始字节必须与固定时钟下的解释器输出一致。

#### Scenario: 双流与滚动
- **WHEN** 使用固定时钟分别输出 INFO、WARN、ERROR 并让文件超出条数或字节限制
- **THEN** WARN 和 ERROR 只走标准错误流，其余可见级别走标准输出；滚动文件按日期编号，内容不拆行。
