# stdlib-network — TCP / UDP / WebSocket 标准库

## Purpose

> 范围：`net` 命名空间 12 个函数与 `ws` 命名空间 6 个函数的参数、返回类型、错误语义与资源释放。
> 不含：异步/协程化调度（见 [`../coroutines/spec.md`](../coroutines/spec.md)）、wasm 目标的网络桥接（见 [`../wasm-target/spec.md`](../wasm-target/spec.md)）。
> 实现：`crates/wang-core/src/net.rs`、`crates/wang-core/src/builtins.rs`；原生 TCP/UDP 见 `crates/wang-aot/src/lib.rs`、`runtime_types.c` 和 `posix_net.inc`。WebSocket 的原生支持单独验收。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-net-api | `net.*` 12 函数签名与句柄模型 | [implemented]（native + AOT） |
| R2-ws-api | WebSocket 客户端与服务端 | [partial] 解释器实现；Cranelift 未实现 |
| R3-wasm-unavailable | wasm32 目标调用 MUST 失败 | [implemented] |
| R4-blocking-model | 阻塞式同步调用模型 | [implemented]；异步 [planned] |
| R5-error-semantics | 连接/超时/句柄错误诊断形式 | [implemented] |
| R6-resource-release | 句柄关闭与注册表回收 | [implemented]；关闭幂等性 [partial] |
| R7-byte-api | 字节级零拷贝收发原语（TCP + UDP） | 解释器、Windows x64 和 Linux x86_64 native |

---

## Requirements

### Requirement: R1-net-api — `net.*` 12 函数签名与句柄模型 [implemented]（native + AOT）

句柄 MUST 以 `i64`（`Value::Int`）形式暴露给 Wang 代码；底层由 `NetRegistry` 的 `HashMap<i64, NetHandle>` 保管，句柄编号从 1 递增。

#### Scenario: R1-net-api 场景
- **Given** native 程序执行 `let l = Net.TcpListen("127.0.0.1:0")`，**When** 求值，**Then** `l` 为正整数句柄；`Net.LocalAddr(l)` 返回形如 `127.0.0.1:port` 的字符串。
- **Given** 传入非数字句柄 `Net.TcpSend("x", "hi")`，**When** 求值，**Then** 诊断含 `expected an integer`。

**R1-net-api 约束与验证依据**

| 函数 | 参数 | 返回 |
|---|---|---|
| `Net.TcpListen` | `addr: string` | 监听句柄 `int` |
| `Net.TcpAccept` | `listener: int` | 连接句柄 `int`（阻塞等待） |
| `Net.TcpConnect` | `addr: string` | 连接句柄 `int` |
| `Net.TcpSend` | `handle: int, data: string` | 写入字节数 `int` |
| `Net.TcpRecv` | `handle: int, max: int` | 收到的 `string`（非 `[u8]`） |
| `Net.UdpBind` | `addr: string` | 套接字句柄 `int` |
| `Net.UdpSend` | `handle: int, addr: string, data: string` | 发送字节数 `int` |
| `Net.UdpRecv` | `handle: int, max: int` | 收到的 `string` |
| `Net.SetTimeout` | `handle: int, ms: int` | `void` |
| `Net.LocalAddr` | `handle: int` | 地址 `string` |
| `Net.PeerAddr` | `handle: int` | 地址 `string` |
| `Net.Close` | `handle: int` | `void` |

- 依据：`crates/wang-core/src/builtins.rs::net_call`（参数解包与 `Value::Int/str/Void` 包装）、`net.rs::NetRegistry`
- 约束 1：`tcp_recv` / `udp_recv` 以 `String::from_utf8_lossy` 解码，非法 UTF-8 字节被替换为替换字符；当前不存在返回 `[u8]` 的 API。
- 约束 2：`max` 上限被钳制：TCP 为 `1..=16*1024*1024`，UDP 为 `1..=65535`；低于 1 按 1 处理。
- 约束 3：`set_timeout` 仅支持 `TcpStream` 与 `UdpSocket`；监听器、WebSocket 句柄调用 MUST 报 `handle {id} does not support timeouts`；`ms <= 0` 表示清除读超时（永久阻塞）。

### Requirement: R2-ws-api — WebSocket 客户端与服务端 [partial]

解释器的 WebSocket 客户端和服务端 MUST 使用以下签名和错误约定。Cranelift 暂未接入 WebSocket；构建时必须显式拒绝，不能将 TCP 互通记作 WebSocket 支持。

#### Scenario: R2-ws-api 场景
- **Given** 本地存在 WebSocket 服务，**When** 解释器执行 `let c = WebsocketConnect("ws://127.0.0.1:8080/"); WebsocketSend(c, "hello");`，**Then** 连接与发送成功；`WebsocketDisconnect(c)` 后该句柄不再可用。
- **Given** `let l = WebsocketListen("127.0.0.1:0"); let c = WebsocketAccept(l);`，**When** 客户端完成握手并发送文本，**Then** `WebsocketRecv(c)` 返回该文本，`WebsocketSend(c, ...)` 可回写。
- **Given** 对不存在的地址调用 `WebsocketConnect("ws://127.0.0.1:1/")`，**When** 求值，**Then** 运行期诊断以 `websocket connect` 开头。

**R2-ws-api 约束与验证依据**

| 函数 | 参数 | 返回 |
|---|---|---|
| `WebsocketListen` | `addr: string` | 监听句柄 `int` |
| `WebsocketAccept` | `listener: int` | 已完成握手的连接句柄 `int`（阻塞等待） |
| `WebsocketConnect` | `url: string` | WebSocket 句柄 `int`（`ws://` / `wss://`） |
| `WebsocketSend` | `handle: int, data: string` | `void`（仅发 `Message::Text`） |
| `WebsocketRecv` | `handle: int` | 文本 `string`；Binary 帧按 UTF-8 lossy 解码；Close 帧返回空串 |
| `WebsocketDisconnect` | `handle: int` | `void`（复用 `Net.Close` 注册表移除；监听句柄同样可关） |

- 依据：`net.rs::ws_listen/ws_accept/ws_connect/ws_send/ws_recv`、`NetHandle::WsListener`、`builtins.rs`（`WebsocketListen` / `WebsocketAccept` 分派；`WebsocketDisconnect` 与 `Net.Close` 同一分派臂）、`checker.rs` 签名。
- 约束 1：`WebsocketRecv` 内部循环自动回 Pong 应答 Ping 帧；遇到 Close 帧返回空串而非错误；`local_addr`/`peer_addr` 对 WS 连接句柄返回空串，对监听句柄返回本地地址。
- 约束 2：传输基于 tungstenite 0.24；客户端启用 `rustls-tls-webpki-roots`，并显式安装 `rustls::crypto::ring` provider；`wss://` 用 webpki 根证书校验；握手失败诊断前缀为 `websocket connect {url}:`。
- 约束 3：`WebsocketAccept` 接受 TCP 连接后调用 `tungstenite::accept` 完成 HTTP Upgrade 握手；握手失败 MUST 返回 `websocket accept on handle {id}: {e}`，不 panic。
- 约束 4：服务端为阻塞式串行 accept；并发连接需由调用方用 `go` 协程或独立进程处理，当前无内置事件循环。

回归证据：

- `net::tests::websocket_client_roundtrip`：Wang `WebsocketConnect` 连接 std `TcpListener` + tungstenite 服务端，发送 `ping` 并收到回显。
- `net::tests::websocket_server_roundtrip`：Wang `WebsocketListen` / `WebsocketAccept` 服务端与 tungstenite 客户端完成 `hello` 回显。
- CLI 双进程实测：`examples/ws_echo.wang` 服务端输出 `recv=hello`，`examples/ws_client.wang` 客户端输出 `reply=echo:hello`。
- 公网 TLS 实测：`WebsocketConnect("wss://ws.postman-echo.com/raw")` 发送 `wss-ping` 后 `WebsocketRecv` 返回 `wss-ping`；验证 rustls 证书链与服务端握手路径。

### Requirement: R3-wasm-unavailable — wasm32 目标调用 MUST 失败 [implemented]

`net.*` 与 `ws.*` 在 `cfg(not(target_arch = "wasm32"))` 下编译；wasm32 目标的 `net_call` MUST 返回运行期诊断 `` `<name>` is not available in the WebAssembly runtime ``。

- 依据：`builtins.rs` 两处 `#[cfg(target_arch = "wasm32")]` 桩分派；`lib.rs` 中 `net` 模块本身同样按 `cfg(not(target_arch = "wasm32"))` 编译
- 约束：wasm 目标的网络能力规划见 [`../wasm-target/spec.md`](../wasm-target/spec.md)；当前 MUST NOT 在文档中声称 wasm 下可联网。

#### Scenario: R3-wasm-unavailable 场景
- **Given** wasm32 构建的程序调用 `Net.TcpConnect("127.0.0.1:80")`，**When** 求值，**Then** 诊断含 `is not available in the WebAssembly runtime`。

### Requirement: R4-blocking-model — 阻塞式同步调用模型 [implemented]；异步 [planned]

当前所有网络调用 MUST 为阻塞式同步：`tcp_accept`、`tcp_recv`、`udp_recv`、`WebsocketRecv` 在就绪前阻塞当前执行流；`set_timeout` 仅控制读超时，不提供非阻塞轮询接口。

- 依据：`net.rs` 使用 `std::net::{TcpListener, TcpStream, UdpSocket}` 阻塞原语；`Read`/`Write` 直接读写
- 约束：协程化/事件循环化的网络 API 属 [planned]，与 [`../coroutines/spec.md`](../coroutines/spec.md) 的调度模型一并落地；在实现前 MUST NOT 描述为非阻塞。
- 约束：解释器单线程执行期间，阻塞调用会卡住同一 VM 内的其它语句（协程隔离语义见 coroutines 规格）。

#### Scenario: R4-blocking-model 场景
- **Given** 服务端未应答，客户端 `Net.TcpRecv(h, 1024)`，**When** 未设置超时，**Then** 该调用阻塞直到对端关闭或出错；设置 `Net.SetTimeout(h, 500)` 后超时 MUST 转为诊断而非无限等待。

### Requirement: R5-error-semantics — 连接/超时/句柄错误诊断形式 [implemented]

每类失败 MUST 携带可定位的前缀与底层原因文本；句柄类型不匹配与未知句柄分别有固定文案。

#### Scenario: R5-error-semantics 场景
- **Given** 对一个 UDP 套接字句柄调用 `Net.TcpSend`，**When** 求值，**Then** 诊断含 `is not a TCP stream` 与句柄编号。
- **Given** 对已移除的句柄再次调用任意网络函数，**When** 求值，**Then** 诊断含 `unknown network handle`。

**R5-error-semantics 约束与验证依据**

- 依据：`net.rs` 各方法的 `map_err` 闭包；`builtins.rs::net_call` 的 `map_err` 包装为 `RuntimeError`
- 约束 1：连接类：`bind {addr}: {e}`、`connect {addr}: {e}`、`accept on handle {id}: {e}`。
- 约束 2：IO 类：`send on handle {id}: {e}`、`recv on handle {id}: {e}`、`udp send to {addr}: {e}`、`udp recv on handle {id}: {e}`。
- 约束 3：句柄类：`unknown network handle {id}`、`handle {id} is not a TCP listener` / `is not a TCP stream` / `is not a UDP socket` / `is not a websocket`。
- 约束 4：运行期错误 MUST 附带调用栈 note（见 [`../interpreter/spec.md`](../interpreter/spec.md) R4）。

### Requirement: R6-resource-release — 句柄关闭与注册表回收 [implemented]；关闭幂等性 [partial]

`Net.Close(handle)` / `WebsocketDisconnect(handle)` MUST 从注册表移除句柄并释放底层 OS 资源；`NetRegistry` 的 `Drop` MUST 清空全部残留句柄。

- 依据：`net.rs::NetRegistry::close`、`impl Drop for NetRegistry`
- 约束 1（残缺，未验证为有意设计）：重复关闭同一编号 MUST 失败并报 `unknown network handle {id}`——当前关闭操作**不是幂等**的；二次关闭不报"已关闭"而是按未知句柄处理。
- 约束 2：进程退出时 VM 销毁连带 `NetRegistry` 析构，未显式 `close` 的句柄由 OS 回收；规格层不保证析构诊断。
#### Scenario: R6-resource-release 场景
- **Given** `let h = Net.TcpConnect("127.0.0.1:80"); Net.Close(h);`，**When** 再次 `Net.Close(h)`，**Then** 第二次调用诊断含 `unknown network handle`（当前非幂等）。
- **Given** 程序退出而持有未关闭的监听句柄，**When** VM 析构，**Then** 注册表 Drop 清空句柄列表，底层套接字由 OS 释放。

### Requirement: R7-byte-api — 字节级零拷贝收发原语

在既有字符串 / hex 通路之外，提供直接读写 `byte[]` / `memview` 缓冲的原语；通路本身 MUST NOT 分配中间 `String`，也 MUST NOT 构造中间 `Vec<u8>` 缓冲。

#### Scenario: R7-byte-api 场景
- **Given** 客户端 `Net.TcpSendBytes(c, b"hello")`，服务端 `Net.TcpRecvInto(s, buf, 0, 16)`，**When** 回显后客户端收回，**Then** 逐字节比对一致，返回值为 5。
- **Given** `Net.TcpRecvInto(h, buf, 2, 2)`，**When** 缓冲头部 / 尾部未覆盖区间，**Then** 保持零值，只有 `[2,4)` 被写入。
- **Given** native AOT  lowering 一个调用 `Net.TcpSendBytes` 的程序，**When** 后端尚未支持 `byte[]`，**Then** 显式报未支持，不得回退解释器产物。

**R7-byte-api 约束与验证依据**

| 函数 | 参数 | 返回 |
|---|---|---|
| `Net.TcpSendBytes` | `handle: int, data: byte[]` / `memview` | 写入字节数 `int` |
| `Net.TcpRecvInto` | `handle: int, buf: byte[]` / `memview, off: int, len: int` | 读取字节数 `int`；EOF 返回 `0` |
| `Net.UdpSendBytes` | `handle: int, addr: string, data: byte[]` / `memview` | 发送字节数 `int` |
| `Net.UdpRecvInto` | `handle: int, buf: byte[]` / `memview, off: int, len: int` | 接收字节数 `int` |

- 依据：`net.rs::tcp_send_bytes/tcp_recv_into/udp_send_slice/udp_recv_into`、`builtins.rs::net_call` 分派臂、`bytes_window` 借用助手；检查器签名见 `checker.rs` 对应条目。
- 约束 1（零拷贝）：send 侧把缓冲借用切片直接交给 `write_all`；recv 侧在调用方缓冲的借用切片上 `read`/`recv_from`。`memview` 对象是小 `Rc` 视图句柄，不算字节拷贝。
- 约束 2（窗口校验）：`off < 0`、`len < 0`、`off + len > 缓冲长度` MUST 报 `recv_into range {off}..{off+len} out of bounds (buffer length {cap})`；非 `byte[]` / `memview` 实参 MUST 报 `expected `byte[]` or `memview`, found `{type}``。
- 约束 3（部分 IO）：send 侧 `write_all` 写满视图后返回；recv 侧单次系统调用返回多少即返回多少，调用方负责按帧循环收满。TCP EOF 返回 `0`；UDP 数据报超出窗口按窗口长度截断。
- 约束 4（错误前缀）：连接 / IO / 句柄错误沿用 R5 既有前缀与文案。
- 约束 5（AOT 边界）：Windows x64 与 Linux x86_64 native MUST 直接访问缓冲窗口；其他目标和实验性 Wasm 的可用性分别验收，禁止静默回退解释器。
- 约束 6（配套时钟）：`Time.NowUs` 返回进程启动起单调微秒数（native 基于 `Instant`；wasm32 退化为毫秒 ×1000），专供微秒级延迟基准；不替代 `Time.NowMs`。

回归证据：

- Rust 单测：`net::tests::tcp_byte_into_roundtrip`、`net::tests::tcp_recv_into_partial_window`、`net::tests::udp_byte_into_roundtrip`。
- Wang 用例：`crates/wang-core/stdlib/tests/Net.test.wang`（TCP 回显、偏移窗口部分接收、UDP 回环）。
- 基准：`examples/net_bench_bytes.wang`（吞吐 / 分配代理 / 64B P50/P99，原始数字见 [`../../docs/net.md`](../../../docs/net.md) §实测数据）。

### Requirement: R8-hosted — Linux musl 原生套接字
Linux hosted native MUST 支持 TCP/UDP 句柄、地址、超时、文本、hex 与二进制窗口。监听器不能设置读超时；零和负值取消读超时。关闭后编号不得重用。非法句柄、类型、地址和窗口在访问缓冲或阻塞前诊断。

#### Scenario: 回环与错误
- **WHEN** 传输含 NUL、非法 UTF-8 的数据，清除读超时、读取 EOF 或重复关闭
- **THEN** 字节路径不改写载荷，TCP EOF 返回零，超时或重复关闭产生可定位诊断。

### Requirement: R9-native-parity — 原生句柄与消息一致性
Windows x64 和 Linux x86_64 原生网络 MUST 使用有类型、递增且关闭后不可复用的数字句柄，不得将迟到的旧编号操作转给新的连接。读超时不改变写超时，ms <= 0 取消。UDP 超长消息按窗口截断，文本读取采用有损 UTF-8，二进制路径保留所有字节。

#### Scenario: 关闭、重新分配与数据报
- **WHEN** 关闭第一个套接字，创建第二个，将长报文读入其子视图后再接收一条消息
- **THEN** 新编号大于旧编号，接收窗口以外字节保持不变，后一条消息单独返回，使用旧编号报错。

### Requirement: Checked synchronous TCP send windows

A checked `Net.TcpSendWindow` MUST require Net and Bytes, a direct unexposed local `Bytes.New` owner, and a synchronous immutable function-body binding. Operands are evaluated once from left to right. Both bounds and the signed 32-bit length are checked before any send. The owner is held through synchronous consumption without exposing a Wang view or copying payload bytes.

#### Scenario: Initialized subwindow only
- **GIVEN** a local owner filled by direct checked `Net.TcpRecvInto` and containing bytes outside the requested half-open window.
- **WHEN** the caller sends the checked window on a TCP stream.
- **THEN** only the selected bytes are sent; a valid empty window checks the socket and sends zero bytes.

#### Scenario: No authority for another view or use
- **GIVEN** an aliased, erased, escaped, wrong-owner, or asynchronous use.
- **WHEN** it cannot earn the exact checked send proof.
- **THEN** it is rejected before code generation or execution. Direct receive does not grant the existing growth or callback-window permission.
