# 第三方库路线图（后端优先）

> 回答"接下来做哪些官方库、按什么顺序、哪些现在做不了"。
> 目录事实以 `libraries/libraries.json` 与 `docs/libraries.md` 为准；本文只排优先级与范围。
> 状态标签：`[implemented]` / `[partial]` / `[planned]` / `[blocked]`。
> 基线：2026-12-07，外部库 14 个（12 个既有 + `wang-bytemsg233` / `wang-qcp` 两个子集库）。
>
> **2026-12-08 回写**：离线可测的通用工具库已铺到 13 个（url / base64 /
> semver / retry / pool / ringbuffer / bloom / validation / log / otel /
> timeutil / uuid / http），外部库合计 27 个；单测 169 全绿，抽样 AOT
> 与解释器逐字节一致。`wang-otel` 落地最小 metrics + span 模型与 OTLP-ish
> JSON 序列化，OTLP 网络导出仍为 `[partial]`；`wang-http` 只做构建/路由，
> 不开 socket。下方 §6 原 `wang-otel [planned]` 按此口径改为 `[partial]`。
>
> **2026-12-07 回写**：B1（`net.tcp_send_hex` / `net.tcp_recv_hex`）、B2
> （`reflect.new` / `reflect.field_set`）与 `crypto.sha1` 已落地，解释器与 AOT
> 双端一致。`wang-pg`、`wang-orm` 代码在本地目录，但远端 404，目前为
> local-only，无已发布 tag。
> `wang-mysql v0.1.0-alpha.1` 已有 wire client（native password 与
> caching_sha2 fast auth；full auth 需 TLS/RSA，显式拒绝）。
> `wang-dborm` 已改名升级为 `wang-orm`：元数据 DSL、DDL、
> 只增迁移、CRUD SQL、pg/mysql 会话与原生 SQL。本文下方 `[planned]` 段落中，
> 3.1 / 3.2 / 3.3 按此口径阅读，其余仍未开工。

## 1. 口径

每个库都是**独立 Git 仓库**（非 submodule），父仓库只留目录。完成定义（DoD）：

1. 自己的 `wang.toml`（`entry = "src/lib.wang"`）、`tests/`、README、`vX.Y.Z` tag。
2. 解释器与 AOT 冒烟输出一致；冒烟打印 hex / 数字，不打印裸 CRLF 或 JSON 字符串值。
3. README 与 `libraries.json` 如实标 `implemented` / `partial`，不把 codec 写成 client。
4. 新增库同步 `libraries.json`、`libraries/README.md`、`docs/libraries.md`、`wang.tasks.toml`。

排序只看两条：**能不能真连**、**游戏后端用不用得上**。

## 2. 硬前置：三个核心能力（不是库）

这三个不做，下面的库只能停在"离线编解码"。

| 编号 | 能力 | 为什么卡 | 量级 | 建议 |
|---|---|---|---|---|
| B1 | `net.tcp_send_hex` / `net.tcp_recv_hex` | `net.tcp_send/recv` 传 UTF-8 String，BSON、AMQP、Kafka record batch 会被替换字符破坏。AOT 字符串本身是字节串，只有解释器坏，属陷阱 | 2–3 天 | **先做**。纯新增内置，不动类型系统；spec + docs + 双后端测试三处同步 |
| B2 | `reflect.new(type_name)` + `reflect.field_set(obj, name, value)` | 现在只有 `reflect.field_get`，没有动态构造和写字段。ORM 无法把结果行水合（hydrate）成实体实例；Wang 又没有函数值，传不了 per-entity 工厂 | 1–2 天 | **做 wang-orm 前必须做**。同属反射补齐，AOT 侧要一起实现 |
| B3 | TLS（`https://` / `wss://`） | AOT 与 stdlib 目前显式拒绝。S3、Mongo Atlas、云 Kafka、ES Cloud 全卡这里 | 大 | 远期，不在本路线图内承诺 |

B1 的替代方案是语言级 `bytes` 值；改动面大（值类型、GC、三后端、序列化），不建议为了库去动。先用 hex 承载，库内部统一 `Writer`/`Reader` 处理 hex，等 `bytes` 立项再换底层。

### 2.1 已落地的离线工具库（2026-12-08）

下列库不依赖活服务、不发网络，单测与 AOT 冒烟均已通过；状态以
`libraries/libraries.json` 为准。

| 库 | 状态 | 范围 |
|---|---|---|
| `wang-url` | `[implemented]` | URL 解析/构建、百分号转义、query 编解码 |
| `wang-base64` | `[implemented]` | 标准 / URL-safe Base64 编解码与形态校验 |
| `wang-semver` | `[implemented]` | 语义版本解析、比较、合法性校验 |
| `wang-retry` | `[implemented]` | 指数/线性退避策略规划，可选 jitter；不 sleep |
| `wang-pool` | `[implemented]` | 通用空闲/借出对象池，FIFO 发放与计数 |
| `wang-ringbuffer` | `[implemented]` | 定容量覆盖式环形缓冲，FIFO pop/peek |
| `wang-bloom` | `[implemented]` | 布隆过滤器，容量与误报率可配 |
| `wang-validation` | `[implemented]` | 邮箱/URL/手机号/数值/区间等校验器与结果记录 |
| `wang-log` | `[implemented]` | 内存结构化日志，级别、派生字段、记录格式化 |
| `wang-otel` | `[partial]` | metrics + span 模型与 OTLP-ish JSON；网络导出 blocked |
| `wang-timeutil` | `[implemented]` | 时长解析/格式化、闰年、月天数 |
| `wang-uuid` | `[implemented]` | UUID 形态校验、版本/变体判断、生成器封装 |
| `wang-http` | `[partial]` | 请求/响应构建、分段路由、描述符；不开 socket |

候选清单中本轮**未落地**的项（`[planned]`，未建空壳仓库）：

- `wang-lru`、`wang-skiplist`：通用缓存淘汰与有序跳表，待排期。
- `wang-toml`、`wang-yaml`：配置解析；内置已有 `yaml` 命名空间，独立库待评估是否重复。
- `wang-metrics`：指标面由 `wang-otel` 的 counter/gauge/histogram 覆盖，不单列。
- 雪花 ID：由既有 `wang-id` 覆盖，不另建 `wang-snowflake`。

## 3. 第一批：数据访问（最高优先）

### 3.1 `wang-pg` v0.1 — Postgres 驱动 `[planned，3–5 天]`

**为什么先于 MySQL**：Postgres 的 simple query 协议全程文本（启动包、查询、RowDescription、DataRow 都是纯文本或长度前缀的文本），今天的 `net.tcp_*` 就能跑；认证用 SCRAM-SHA-256，`crypto.sha256` / `hmac_sha256` / `pbkdf2_sha256` 都已具备，不用加核心内置。

MySQL 反过来：`mysql_native_password` 要 SHA1（crypto 没有），`caching_sha2_password` 首次 full auth 要 RSA 公钥加密或 TLS。所以 MySQL wire **现在做不了**，见 3.3。

范围：

- `connect(host, port, user, password, database)`，StartupMessage，SCRAM-SHA-256（无 channel binding）
- `query(sql) -> json`（行数组，列名→值），`exec(sql) -> {tag, rows_affected}`
- `error` 字段解析（SQLSTATE / message），不抛裸 panic
- 参数化：首版只做客户端转义 + `simple query`，服务端 prepared statement（扩展协议）放 0.2

非目标：连接池（复用 `wang-dborm` 的池）、COPY、LISTEN/NOTIFY、TLS、二进制结果格式。

验收：本机 Postgres 容器回环（建表/插入/查询/事务/错误码），解释器与 AOT 同一套断言；无服务时跳过并标 `skipped`。

### 3.2 `wang-orm` v0.1 — Hibernate 风格收敛版 `[planned，7–10 天]`

先说结论：**做不出 Hibernate 的全套**，能做出"注解实体 + 自动建表 + CRUD + 链式查询 + 原生 SQL"。差别在懒加载代理、脏检查自动 flush、二级缓存、级联图——这些依赖运行时代理和会话生命周期钩子，Wang 没有，硬做会把库做成魔法。

分层（不重复造）：

- `wang-dborm` 保持底层：连接池、Session 骨架、SQL 拼装、方言接口
- `wang-orm` 在其上做：实体元数据、DDL 生成、水合、Repository、迁移文本

实体与注解（`reflect.fields` / `field_type` / `field_annotations` 已可用）：

```wang
@table("game_player")
pub class Player {
    @id
    @generated
    id: int64;

    @column("nickname")
    @unique
    name: string;

    @nullable
    guild_id: int64;

    @transient
    cache_hits: int64;
}
```

能力面：

| 能力 | v0.1 | 说明 |
|---|---|---|
| 元数据 | 是 | 注解 → 表名/列名/主键/可空/唯一/默认值/忽略字段 |
| DDL | 是 | `schema.create(entities)` 生成 `CREATE TABLE`；`schema.sync` 只补表/列/索引，**不删列不改类型** |
| 迁移 | 是（文本） | `schema.diff` 输出 `ALTER TABLE` 脚本，人工确认后执行；不做版本表 |
| CRUD | 是 | `session.save` / `find` / `delete` / `update`；`save` 走 `INSERT ... ON CONFLICT` 或先查后插由方言决定 |
| 查询 | 是 | 链式 `where/order/limit/offset`；条件仍是字符串（和 dborm 一致），不造 HQL |
| 原生 SQL | 是 | `session.raw(sql, params) -> [json]`，结果按列名映射到实体字段 |
| 水合 | 是 | `reflect.new` + `field_set`（依赖 B2）；列名→字段名按注解映射，未知列进 `extras` |
| 关联 | 最小 | 只有 `@many_to_one` 外键字段，不自动 join、不懒加载；集合用显式查询 |
| 事务 | 是（薄） | `session.begin/commit/rollback`，底层驱动有才启用 |
| 池 | 复用 | 直接用 `wang-dborm` 的 `ConnectionPool` |

非目标（写进 README，别让人误会）：懒加载代理、identity map 之外的缓存、脏检查自动 flush、级联保存/删除、复合主键、继承映射、HQL/JPQL、自动迁移执行。

方言：`Dialect` 接口（标识符引用、`LIMIT/OFFSET`、upsert 语法、类型映射、自增列）。v0.1 只出 Postgres，MySQL 方言等 3.3。

验收：纯 SQL 快照测试（不连库）+ 本机 Postgres 回环（建表→插入→查询→更新→删除→原生 SQL）；解释器与 AOT 一致。

### 3.3 `wang-mysql` v0.3 — wire client `[blocked]`

卡点写清楚，避免无效投入：

- `mysql_native_password` 需要 SHA1，`crypto` 只有 SHA-256/512、HMAC、PBKDF2。要么加 `crypto.sha1`（协议要求，不是安全推荐），要么放弃该认证方式。
- `caching_sha2_password` 快速认证要缓存，首次 full auth 要 RSA-OAEP 加密密码或 TLS；两者都没有。

解锁条件（任一）：核心加 SHA1 内置、或 TLS 落地、或只支持"服务端已缓存 + 非首次"的窄路径。在此之前 `wang-mysql` 保持 `partial`：只做 SQL builder。

### 3.4 `wang-mongodb` v0.1 — BSON + OP_MSG `[planned，5–7 天，依赖 B1]`

- BSON 编解码（double/string/doc/array/binary/objectid/bool/date/int32/int64/null/regex），全程 hex 承载
- OP_MSG（opcode 2013）请求/响应、`find` / `insert` / `update` / `delete` / `aggregate` 构造器
- `ObjectId` 生成（时间戳 + 随机 + 计数器），`cursor` 分页（getMore/killCursors）
- 非目标：连接池、事务、change stream、Atlas/TLS、压缩（OP_COMPRESSED）

验收：无 Mongo 时用捕获的响应字节做离线向量；有 Mongo 时本机回环 CRUD。

## 4. 第二批：消息与流

| 库 | 状态 | 依赖 | 范围 | 量级 |
|---|---|---|---|---|
| `wang-kafka` v0.2（真 client） | `[planned]` | B1 | Metadata/Produce/Fetch、consumer group（JoinGroup/SyncGroup/Heartbeat/OffsetCommit/OffsetFetch）、错误重试、PLAINTEXT；SASL/TLS 不做 | 7–10 天 |
| `wang-nats` v0.1 | `[planned]` | 无（文本协议） | `CONNECT`/`PUB`/`SUB`/`UNSUB`/`MSG`、request-reply、queue group、重连；JetStream 不做 | 2–3 天 |
| `wang-rabbitmq` v0.1 | `[planned]` | B1 | AMQP 0-9-1 帧（method/header/body/heartbeat）、publish/consume/ack/qos、channel；exchange 全类型只做 direct/fanout | 5–7 天 |
| `wang-mqtt` v0.1 | `[optional]` | 无（剩余长度 varint + 文本 topic） | 3.1.1 CONNECT/PUBLISH/SUBSCRIBE/PING；QoS 0/1 | 3 天 |

优先级：NATS > Kafka > RabbitMQ > MQTT。游戏网关用 NATS 最划算，Kafka 是数据管道刚需。

## 5. 第三批：检索与分析（纯文本，快速铺开）

| 库 | 依赖 | 范围 | 量级 |
|---|---|---|---|
| `wang-elasticsearch` v0.1 | 无（HTTP + JSON） | index/get/delete/search/bulk、基本 query DSL 透传 | 2–3 天 |
| `wang-clickhouse` v0.1 | 无（HTTP，JSONEachRow / TSV） | query/insert、类型映射 | 2 天 |

两者都只依赖 `http://`；HTTPS 集群要等 B3，README 必须写明。

## 6. 第四批：基础设施

| 库 | 状态 | 卡点 / 范围 | 量级 |
|---|---|---|---|
| `wang-protobuf` v0.1 | `[planned]`，依赖 B1 | wire format 编解码（varint/zigzag/length-delimited）；首版用手写 descriptor，不解析 `.proto` | 4–5 天 |
| `wang-password` v0.1 | `[planned]` | 封装 `crypto.pbkdf2_sha256`（已有）+ 盐 + 常量时间比较；bcrypt 要 Blowfish、argon2 要 BLAKE2b，均无，明确不做 | 1–2 天 |
| `wang-otel` v0.1 | `[partial]` | 已落地 counter/gauge/histogram、span start/end、OTLP-ish JSON 序列化；W3C `traceparent` 上下文、OTLP/HTTP 网络导出、自动埋点仍未做 | 已落地最小面，导出后续补 |
| `wang-s3` v0.1 | `[blocked]` | SigV4 用现有 HMAC-SHA256 可算，但 S3 只走 HTTPS；等 B3 | 3–4 天（TLS 后） |

## 7. 明确不做 / 暂缓

- **SQLite 绑定**：需要 C 库 FFI，Wang 没有通用 FFI；`extern` 只按宿主注册表提供。
- **Hibernate 高级特性**：懒加载代理、脏检查自动 flush、二级缓存、级联图、继承映射。
- **gRPC**：依赖 HTTP/2 + protobuf + streaming，远期；先有 `wang-protobuf` 和数据面即可。
- **GraphQL server**：等 HTTP 路由与 streaming。
- **Kafka SASL/TLS、Mongo Atlas、云托管 ES**：全部等 B3。
- **Kubernetes client**：与游戏后端无关。
- **自建包 registry**：分发走 Git tag。

## 8. 排期建议（单人）

| 周 | 内容 |
|---|---|
| W1 | B1 hex 传输（核心，2–3d）→ `wang-pg` v0.1（3–5d） |
| W2 | B2 reflect.new/field_set（1–2d）→ `wang-orm` 元数据 + DDL + 快照测试 |
| W3 | `wang-orm` CRUD + 原生 SQL + Postgres 回环；发 v0.1 |
| W4 | `wang-kafka` v0.2 真 client（produce/fetch） |
| W5 | Kafka consumer group + `wang-mongodb` BSON/OP_MSG |
| W6 | `wang-nats`、`wang-elasticsearch`、`wang-clickhouse`（三个轻量库铺开） |
| W7 | `wang-rabbitmq`、`wang-protobuf` |
| W8 | `wang-password`、`wang-otel`、文档与目录收口 |

合计 8 周左右。缓冲一周处理 AOT 对齐与协议坑。

## 9. 验收清单（每库复用）

```powershell
wang test libraries\<lib>\tests\test_<x>.wang -j 4
wang run libraries\<lib>\tests\smoke.wang
wang build-cpp libraries\<lib>\tests\smoke.wang -o build\aot-<lib>
build\aot-<lib>\smoke.exe
```

已知三个后端坑（2026-12-07 实测，绕开方式见 `docs/libraries.md`）：AOT stdout CRLF 转换、JSON 字符串打印带不带引号、`substr` 字符/字节差异。冒烟输出统一用 hex 或数字。

二进制协议的库必须准备**离线字节向量**（抓包或规范样例）做单测，不能只靠连服务器。

## 10. 待拍板

1. `wang-orm` 新建仓库，还是把 `wang-dborm` 升格改名？建议新建，dborm 保持底层。
2. 数据库优先 Postgres（可行）还是硬啃 MySQL（要先加 SHA1 或 TLS）？建议 Postgres。
3. 是否批准 B1 / B2 两个核心小改动？它们是 Kafka、Mongo、ORM 的前置，不做就只能停在 codec。

## 11. 第三方 Go / 多语言仓库结论（2026-12-07 审计）

`neko233-com/bytemsg233` 与 `neko233-com/qcp` 都**没有 `wang.toml`，不是 Wang 库**，不能直接 `import`；下文不得写成“已接入官方仓库”。

| 上游仓库 | 语言/形态 | Wang 侧落地 | 状态 |
|---|---|---|---|
| `bytemsg233` | Go：`.bmsg.json` DSL + 代码生成 + `pkg/binary` 编解码 | `libraries/wang-bytemsg233`：varint/zigzag/field header/length-delimited/fixed32/64 子集 + 往返测试 | `partial`：运行时编解码子集；无 schema 编译、无 codegen |
| `qcp` | 多语言 submodule 仓库；参考实现 `qcp-lib-go`，核心 `qcp-core` 未在探针中初始化 | `libraries/wang-qcp`：Packet 帧头 + CRC32 IEEE 编解码，对齐 Go 参考 `Marshal/Unmarshal` | `partial`：仅帧编解码；UDP 传输、ARQ/Fast NACK、0-RTT resume、防重放、连接迁移、多路径、控制帧全部 `blocked`，解锁计划见库 README |

阻塞共性：QCP 是 UDP 可靠协议，解释器侧尚无二进制安全的 UDP 收发原语；在 `bytes` 值或 UDP hex 传输落地前，客户端状态机不立项。bytemsg233 的块负载（packed/delta/bitset/string-list）与 DSL 解析列为后续可选子集。
