# stdlib-server — 线程化 TCP 服务 + 二进制 RPC

## Purpose

> 范围：`server` 内置包的生命周期、并发模型、帧 RPC、超时/取消、优雅关闭，以及集群三原语的接口冻结。
> 不含：集群组网实现（发现 / 心跳 / 成员变更协议）、就绪多路复用、真异步调度器。
> 实现：`crates/wang-core/src/server.rs`、`crates/wang-core/src/builtins.rs`（`sys.server_*` / `sys.cluster_*` 分派）、`crates/wang-core/stdlib/server.wang`；检查器签名见 `checker.rs`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| S1-lifecycle | `bind` / `start` / `shutdown` / `count` / `addr` 句柄模型 | [implemented] 解释器 |
| S2-concurrency | acceptor OS 线程 + 每连接 worker OS 线程 | [implemented] 解释器；事件循环 [planned] |
| S3-frame-rpc | 长度前缀二进制帧，`echo` / `add` 方法，byte[] 直出直读 | [implemented] 解释器；native AOT [blocked] |
| S4-shutdown | 停止接受 → 排空（带超时）→ 强关，返回关闭耗时 µs | [implemented] |
| S5-timeout-cancel | 读超时沿用 `Net.SetTimeout`；worker 随连接退出 | [implemented] 解释器；请求粒度取消 [planned] |
| S6-async | 语言无调度器；`async fn` / `await` 同步求值 | 现状冻结，不得假装真调度器 |
| S7-cluster | `cluster.discover` / `heartbeat` / `membership` 接口冻结 | **[planned]**，调用显式报错 |
| S8-wasm-aot | wasm32 不可用；native AOT 受 `byte[]` lowering 缺口阻塞 | [implemented] 边界 |

---

## Requirements

### Requirement: S1-lifecycle — 服务句柄模型 [implemented] 解释器

服务句柄 MUST 以 `i64` 暴露；底层 `ServerRegistry` 用 `HashMap<i64, Arc<Mutex<ServerInner>>>` 保管，编号从 1 递增。

#### Scenario: S1-lifecycle 场景
- **Given** 解释器执行 `let srv = server.bind("127.0.0.1:0")`，**When** 求值，**Then** `srv` 为正整数句柄，`server.addr(srv)` 返回 `127.0.0.1:port`。
- **Given** 对未知句柄调用 `server.count(9999)`，**When** 求值，**Then** 返回错误信封，不含崩溃栈。

**S1-lifecycle 约束与验证依据**

| 函数 | 参数 | 返回 |
|---|---|---|
| `server.bind` | `addr: string` | 服务端句柄 `int64` |
| `server.start` | `handle: int64, mode: string` | `void` |
| `server.shutdown` | `handle: int64, drain_ms: int64` | 关闭耗时 µs `int64` |
| `server.count` | `handle: int64` | 在途连接数 `int64` |
| `server.addr` | `handle: int64` | 绑定本地地址 `string` |
| `server.failures` | `handle: int64` | OS 拒绝派生 worker 线程次数 `int64` |

- 依据：`server.rs::ServerRegistry`、`builtins.rs::sys.server_*` 分派臂、`checker.rs` 签名。
- 约束 1：未知句柄、重复 `start`、绑定失败 MUST 转成 `sys_err_value` 信封（`kind` / `message` / `path`），不 panic。
- 约束 2：`mode` 当前仅识别 `echo`（默认）与 `add`；未识别模式按 `echo` 回显处理（向后兼容），不报错。

### Requirement: S2-concurrency — 线程模型 [implemented]；事件循环 [planned]

当前服务端 MUST 由接收线程分派连接，每条连接由独立工作线程处理。

#### Scenario: 接受新连接

- **WHEN** 接受新连接
- **THEN** 由独立 worker 处理。

**S2-concurrency 约束与验证依据**

- 依据：`server.rs` acceptor 线程 + `thread::spawn` 每连接 worker。
- 约束 1：`start` 起一个 acceptor 线程 `accept`；每成功接受一条连接，登记到 `ServerInner.conns` 并为该连接起独立 worker 线程（`thread::Builder::spawn`，OS 拒绝派生时计入 `failures` 并移除该连接，不 panic）。
- 约束 2：worker 线程数随连接数线性增长；**epoll / IOCP / kqueue 就绪多路复用为 `[planned]`**，当前不是事件循环，也不是池化线程池。超大 fan-out 是已知边界。
- 约束 3：解释器 worker Vm 各自持有独立 `NetRegistry`，socket 句柄不能跨 Vm 共享；并发服务循环因此落在 Rust 后端，Wang 代码层不自行 fan-out 连接。
- 实测（debug 构建，本机回环，`docs/server.md` 压测小节）：2000 连接 / 30 s 0 丢失、峰值 RSS 82.25 MB（约 2009 线程）；10000 连接 / 60 s 0 丢失、0 错误、峰值 RSS 350.07 MB。万级线程为当前模型上限边界。

### Requirement: S3-frame-rpc — 二进制帧 RPC [implemented] 解释器；native AOT [blocked]

二进制 RPC 帧 MUST 使用四字节小端长度前缀，随后直接传输有效载荷。

#### Scenario: S3-frame-rpc 场景
- **Given** `echo` 服务，客户端 `call(b"hello-wang")`，**When** 收到回包，**Then** 长度 10，逐字节一致。
- **Given** `add` 服务，`pack_i64(40, 2)` 后调用，**When** 解包回包，**Then** 结果为 42。

**S3-frame-rpc 约束与验证依据**

线格式：`frame = u32 LE payload_len | payload`；禁止 JSON 中转。

| 函数 | 参数 | 返回 |
|---|---|---|
| `server.frame` | `payload: byte[]` | 帧 `byte[]` |
| `server.frame_len` | `header: byte[]` | 长度 `int64`（短头 `-1`） |
| `server.pack_i64` | `a: int64, b: int64` | 16 字节 i64 LE 对 `byte[]` |
| `server.unpack_i64` | `reply: byte[]` | i64 LE `int64`（短缓冲 `0`） |

内置方法（`mode`）：

- `echo`：回包 = 请求 payload 原样。
- `add`：入参 16 字节（两 i64 LE），回包 8 字节（和的 i64 LE）。

- 约束 1（零拷贝）：帧收发复用 `Net.TcpSendBytes` / `Net.TcpRecvInto`；通路内 MUST NOT 产生中间 `String`。`frame`/`pack_i64` 产出的 `byte[]` 是后端打包缓冲，不属于字符串中转。
- 约束 2（帧完整性）：worker 内 `read_exact` 收满 4 字节头再收满 payload；EOF / 重置 / 写失败即断开该连接，不向其它连接传播错误。
- 约束 3（AOT 边界）：native AOT（Cranelift `build-bin` native）与 wang2cpp **[blocked]**，根因是 `byte[]`/`memview` 尚未 AOT lowering；使用本包的程序 MUST 不能被静默编译成 native 产物。文档 MUST NOT 把解释器通过写成 native 可用。

回归证据：

- Wang 用例：`crates/wang-core/stdlib/tests/server.test.wang`（echo 回显、add 参数调用 40+2=42）。
- 示例：`examples/server_echo.wang`、`examples/server_rpc.wang`。

### Requirement: S4-shutdown — 优雅关闭 [implemented]

`shutdown(handle, drain_ms)` 顺序 MUST 为：

1. 置 `stopping`，关闭监听，停止接受新连接；
2. 轮询等待在途连接排空（上限 `drain_ms`，1 ms 粒度）；
3. 超时后清空连接表、强关剩余连接；
4. 返回经过墙钟时间（µs）。

- 约束 1：`drain_ms <= 0` 表示不等待，直接强关。
- 约束 2：`ServerRegistry` `Drop` 置 `stopping` 并清空残留连接；进程退出时未显式关闭的服务由析构 + OS 回收。
- 约束 3：关闭耗时以 µs 返回；空闲排空为亚毫秒量级，实测数字记入 `docs/server.md`。

#### Scenario: 请求关闭服务器

- **WHEN** 请求关闭服务器
- **THEN** 先停止接收新连接。

### Requirement: S5-timeout-cancel — 超时与取消 [implemented]；请求粒度取消 [planned]

本项 MUST 遵守以下行为与支持边界：

- 约束 1：读超时沿用 `Net.SetTimeout(handle, ms)`；server 连接句柄在后端持有，worker 阻塞读受同一超时约束。
- 约束 2：既有 `Task.Cancel` / `token.cancel` 在 sleep / 通道阻塞点自杀式退出；server worker 没有独立可取消句柄，**按请求粒度的在线取消为 `[planned]`**。
- 约束 3：连接关闭即 worker 退出；不提供服务端主动踢除单连接的 API。

#### Scenario: 设置连接超时

- **WHEN** 设置连接超时
- **THEN** 阻塞读受同一超时约束。

### Requirement: S6-async — 异步语义现状冻结

- 约束：语言当前**无异步调度器**；`async fn` / `await` 同步求值，无协程就绪队列、无线程切换。本包不引入调度器。文档 MUST 写明"当前无异步调度器"，MUST NOT 把线程模型描述成协程调度。

#### Scenario: 执行 await

- **WHEN** 执行 await
- **THEN** 同步求值，不启动调度器。

### Requirement: S7-cluster — 集群原语接口冻结 [planned]

| 名字 | 状态 |
|---|---|
| `cluster.discover` | `[planned]` 节点发现 |
| `cluster.heartbeat` | `[planned]` 心跳 / 超时判定 |
| `cluster.membership` | `[planned]` 成员变更 / 视图版本 |

- 约束 1：三个名字仅做接口冻结；当前调用 MUST 显式返回 `[planned]: ... not implemented` 错误信封，MUST NOT 静默成功。
- 约束 2：发现协议、心跳间隔、成员一致性模型、视图持久化均未落地；本包不含任何组网代码。

#### Scenario: 列出当前服务能力

- **WHEN** 列出当前服务能力
- **THEN** 不把规划中的集群接口列为已实现。

### Requirement: S8-wasm-aot — 目标边界 [implemented]

本项 MUST 遵守以下行为与支持边界：

- wasm32：`sys.server_*` / `sys.cluster_*` 整组返回 `` `<name>` is not available in the WebAssembly runtime ``。
- native AOT：见 S3 约束 3，受 `byte[]` lowering 缺口阻塞；不得在 AOT 分派表伪登记。

#### Scenario: WebAssembly 访问服务原语

- **WHEN** WebAssembly 访问服务原语
- **THEN** 返回不可用错误。
