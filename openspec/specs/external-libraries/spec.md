# external-libraries

## Purpose
约束独立官方库与内置标准库的交付边界，定义完整目录清单、测试发现、解释器与 Cranelift 原生后端的验收口径，区分离线编解码、真实服务互通、未检出工作树和已经发布的版本。

## Requirements

### Requirement: Independent service and utility packages
官方外部库 MUST 在独立仓库维护，不能内置 Redis、MySQL 或 Kafka 协议。目录测试采用 *.test.wang 和严格模式；未检出库和无测试不能作为通过。分别记录 VM、Cranelift 原生程序及真实服务互通证据。缺少源码的库继续阻塞全量发布，不能用可用子集冒充全量。

#### Scenario: 本地工作树与发布版本
- **WHEN** 子仓库工作树已修改但未发布
- **THEN** 本地通过不等于远端 tag 已包含变更；SQL 生成不等于数据库连接，未检出仓库仍报告缺失。

### Requirement: RESP2 byte framing
Redis 文本客户端 MUST 以字节计数，在完整帧边界解码 UTF-8。支持跨 TCP 接收、连续回复、嵌套数组、空值和 null；拒绝截断、错误分隔符、非法长度及过深嵌套。离线解析只接受单个完整回复。

#### Scenario: 分片及复用
- **WHEN** 多字节字符横跨读取边界，或一个读取含多条回复
- **THEN** 每条命令只消费所属回复，保留后续字节；客户端与独立 Redis 实例往返时保留原始文本。

### Requirement: Local utility fidelity
缓存 MUST 区分不存在与空字符串，覆盖 TTL 后删除过期状态；SQL 构建和工具类的严格测试必须使用当前语言接口。

#### Scenario: 空值与过期
- **WHEN** 空串存入、带限时的键被永久值覆盖，或访问过期键
- **THEN** 存在性区分空值与未命中，过期读不计为命中，永久值不受旧过期时间影响。

### Requirement: Complete library gate
主仓库的外部库门禁 MUST 读取 libraries.json 中的完整清单；按库报告缺失、失败和通过，单项失败不能跳过后续项目。AOT 冒烟必须在独立输出目录构建并运行当前产物，严格比较 VM 与生成程序的标准输出。仅按名验证部分库不能算完整门禁。

#### Scenario: 缺少一个列出的独立库
- **WHEN** 完整门禁在当前工作树找不到其中一个库
- **THEN** 仍验证其余可用库，明确打印缺失库名，最终退出非零。

### Requirement: Bounded cache and Redis iteration
有容量限制的缓存 MUST 先回收过期条目，再按最近使用顺序淘汰。写入和成功 get 更新顺序，has 与 peek 不影响顺序或命中率，默认无容量上限。Redis SCAN 单次调用保留字符串游标，不能将无符号游标收窄成有符号整数。

#### Scenario: 观察不改变淘汰顺序
- **WHEN** 容量为二，依次写入 a 和 b，get(a) 后 peek(b)，再加入 c
- **THEN** 淘汰 b，保留 a、c，命中仅计一次，淘汰计一次。

### Requirement: MySQL protocol and parameter binding
独立 wang-mysql MUST 通过真实 TCP 读写 MySQL 协议 10 数据包，不将数据库实现加入语言核心。检查包长度、序号、协商能力、状态、列和行边界。支持常用认证插件的挑战响应和插件切换；没有安全通道时拒绝要求完整口令的请求。支持文本查询和服务端参数绑定，保留 NULL、空值与任意二进制列的区别，服务端错误可读取且不能令下一条查询错位。禁止响应 LOCAL INFILE 请求。

#### Scenario: 独立数据库
- **WHEN** 在隔离测试实例中连接、写入、查询、回滚、绑定含引号及控制字符的参数并主动关闭
- **THEN** VM 与原生产物在实际服务上得到等价结果，原始字节保真；失败返回可诊断状态或拒绝，不打印认证信息。

#### Scenario: 畸形数据
- **WHEN** 包被拆分、长度越界、序号不符、插件未知或请求不支持的认证流程
- **THEN** 有效分片按准确长度读满，其他情形显式拒绝，不能静默回退到明文口令或拼接 SQL。
