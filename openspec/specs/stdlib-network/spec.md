# stdlib-network — TCP / UDP / WebSocket 标准库

> 范围：`net` 命名空间 12 个函数与 `ws` 命名空间 6 个函数的参数、返回类型、错误语义与资源释放。
> 不含：异步/协程化调度（见 [`../coroutines/spec.md`](../coroutines/spec.md)）、wasm 目标的网络桥接（见 [`../wasm-target/spec.md`](../wasm-target/spec.md)）。
> 实现：`crates/wang-core/src/net.rs`、`crates/wang-core/src/builtins.rs::net_call`；AOT 实现：`crates/wang-core/src/wang2cpp_runtime.hpp`（`w_net_*` / `w_ws_*`）。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-net-api | `net.*` 12 函数签名与句柄模型 | [implemented]（native + AOT） |
| R2-ws-api | `ws.*` 6 函数签名，客户端 + 服务端，`ws/wss` | [implemented]（native + AOT `ws://`；TLS `wss://` 仅 native） |
| R3-wasm-unavailable | wasm32 目标调用 MUST 失败 | [implemented] |
| R4-blocking-model | 阻塞式同步调用模型 | [implemented]；异步 [planned] |
| R5-error-semantics | 连接/超时/句柄错误诊断形式 | [implemented] |
| R6-resource-release | 句柄关闭与注册表回收 | [implemented]；关闭幂等性 [partial] |

---

### R1-net-api — `net.*` 12 函数签名与句柄模型 [implemented]（native + AOT）

句柄 MUST 以 `i64`（`Value::Int`）形式暴露给 Wang 代码；底层由 `NetRegistry` 的 `HashMap<i64, NetHandle>` 保管，句柄编号从 1 递增。

| 函数 | 参数 | 返回 |
|---|---|---|
| `net.tcp_listen` | `addr: string` | 监听句柄 `int` |
| `net.tcp_accept` | `listener: int` | 连接句柄 `int`（阻塞等待） |
| `net.tcp_connect` | `addr: string` | 连接句柄 `int` |
| `net.tcp_send` | `handle: int, data: string` | 写入字节数 `int` |
| `net.tcp_recv` | `handle: int, max: int` | 收到的 `string`（非 `[u8]`） |
| `net.udp_bind` | `addr: string` | 套接字句柄 `int` |
| `net.udp_send` | `handle: int, addr: string, data: string` | 发送字节数 `int` |
| `net.udp_recv` | `handle: int, max: int` | 收到的 `string` |
| `net.set_timeout` | `handle: int, ms: int` | `void` |
| `net.local_addr` | `handle: int` | 地址 `string` |
| `net.peer_addr` | `handle: int` | 地址 `string` |
| `net.close` | `handle: int` | `void` |

- 依据：`crates/wang-core/src/builtins.rs::net_call`（参数解包与 `Value::Int/str/Void` 包装）、`net.rs::NetRegistry`
- 约束 1：`tcp_recv` / `udp_recv` 以 `String::from_utf8_lossy` 解码，非法 UTF-8 字节被替换为替换字符；当前不存在返回 `[u8]` 的 API。
- 约束 2：`max` 上限被钳制：TCP 为 `1..=16*1024*1024`，UDP 为 `1..=65535`；低于 1 按 1 处理。
- 约束 3：`set_timeout` 仅支持 `TcpStream` 与 `UdpSocket`；监听器、WebSocket 句柄调用 MUST 报 `handle {id} does not support timeouts`；`ms <= 0` 表示清除读超时（永久阻塞）。

#### 场景
- **Given** native 程序执行 `let l = net.tcp_listen("127.0.0.1:0")`，**When** 求值，**Then** `l` 为正整数句柄；`net.local_addr(l)` 返回形如 `127.0.0.1:port` 的字符串。
- **Given** 传入非数字句柄 `net.tcp_send("x", "hi")`，**When** 求值，**Then** 诊断含 `expected an integer`。

### R2-ws-api — `ws.*` 6 函数签名，客户端 + 服务端 [implemented]（native + AOT `ws://`）

| 函数 | 参数 | 返回 |
|---|---|---|
| `ws.listen` | `addr: string` | 监听句柄 `int` |
| `ws.accept` | `listener: int` | 已完成握手的连接句柄 `int`（阻塞等待） |
| `ws.connect` | `url: string` | WebSocket 句柄 `int`（`ws://` / `wss://`） |
| `ws.send` | `handle: int, data: string` | `void`（仅发 `Message::Text`） |
| `ws.recv` | `handle: int` | 文本 `string`；Binary 帧按 UTF-8 lossy 解码；Close 帧返回空串 |
| `ws.close` | `handle: int` | `void`（复用 `net.close` 注册表移除；监听句柄同样可关） |

- 依据：`net.rs::ws_listen/ws_accept/ws_connect/ws_send/ws_recv`、`NetHandle::WsListener`、`builtins.rs`（`ws.listen` / `ws.accept` 分派；`ws.close` 与 `net.close` 同一分派臂）、`checker.rs` 签名；AOT 为 `wang2cpp_runtime.hpp` 的 `w_ws_*`（仅 `ws://`，`wss://` 显式拒绝）
- 约束 1：`ws.recv` 内部循环自动回 Pong 应答 Ping 帧；遇到 Close 帧返回空串而非错误；`local_addr`/`peer_addr` 对 WS 连接句柄返回空串，对监听句柄返回本地地址。
- 约束 2：传输基于 tungstenite 0.24；客户端启用 `rustls-tls-webpki-roots`，并显式安装 `rustls::crypto::ring` provider；`wss://` 用 webpki 根证书校验；握手失败诊断前缀为 `websocket connect {url}:`。
- 约束 3：`ws.accept` 接受 TCP 连接后调用 `tungstenite::accept` 完成 HTTP Upgrade 握手；握手失败 MUST 返回 `websocket accept on handle {id}: {e}`，不 panic。
- 约束 4：服务端为阻塞式串行 accept；并发连接需由调用方用 `go` 协程或独立进程处理，当前无内置事件循环。

回归证据：

- `net::tests::websocket_client_roundtrip`：Wang `ws.connect` 连接 std `TcpListener` + tungstenite 服务端，发送 `ping` 并收到回显。
- `net::tests::websocket_server_roundtrip`：Wang `ws.listen` / `ws.accept` 服务端与 tungstenite 客户端完成 `hello` 回显。
- CLI 双进程实测：`examples/ws_echo.wang` 服务端输出 `recv=hello`，`examples/ws_client.wang` 客户端输出 `reply=echo:hello`。
- 公网 TLS 实测：`ws.connect("wss://ws.postman-echo.com/raw")` 发送 `wss-ping` 后 `ws.recv` 返回 `wss-ping`；验证 rustls 证书链与服务端握手路径。

#### 场景
- **Given** 本地存在 WebSocket 服务，**When** 解释器或 AOT 产物执行 `let c = ws.connect("ws://127.0.0.1:8080/"); ws.send(c, "hello");`，**Then** 连接与发送成功；`ws.close(c)` 后该句柄不再可用。
- **Given** `let l = ws.listen("127.0.0.1:0"); let c = ws.accept(l);`，**When** 客户端完成握手并发送文本，**Then** `ws.recv(c)` 返回该文本，`ws.send(c, ...)` 可回写。
- **Given** 对不存在的地址调用 `ws.connect("ws://127.0.0.1:1/")`，**When** 求值，**Then** 运行期诊断以 `websocket connect` 开头。

### R3-wasm-unavailable — wasm32 目标调用 MUST 失败 [implemented]

`net.*` 与 `ws.*` 在 `cfg(not(target_arch = "wasm32"))` 下编译；wasm32 目标的 `net_call` MUST 返回运行期诊断 `` `<name>` is not available in the WebAssembly runtime ``。

- 依据：`builtins.rs` 两处 `#[cfg(target_arch = "wasm32")]` 桩分派；`lib.rs` 中 `net` 模块本身同样按 `cfg(not(target_arch = "wasm32"))` 编译
- 约束：wasm 目标的网络能力规划见 [`../wasm-target/spec.md`](../wasm-target/spec.md)；当前 MUST NOT 在文档中声称 wasm 下可联网。

#### 场景
- **Given** wasm32 构建的程序调用 `net.tcp_connect("127.0.0.1:80")`，**When** 求值，**Then** 诊断含 `is not available in the WebAssembly runtime`。

### R4-blocking-model — 阻塞式同步调用模型 [implemented]；异步 [planned]

当前所有网络调用 MUST 为阻塞式同步：`tcp_accept`、`tcp_recv`、`udp_recv`、`ws.recv` 在就绪前阻塞当前执行流；`set_timeout` 仅控制读超时，不提供非阻塞轮询接口。

- 依据：`net.rs` 使用 `std::net::{TcpListener, TcpStream, UdpSocket}` 阻塞原语；`Read`/`Write` 直接读写
- 约束：协程化/事件循环化的网络 API 属 [planned]，与 [`../coroutines/spec.md`](../coroutines/spec.md) 的调度模型一并落地；在实现前 MUST NOT 描述为非阻塞。
- 约束：解释器单线程执行期间，阻塞调用会卡住同一 VM 内的其它语句（协程隔离语义见 coroutines 规格）。

#### 场景
- **Given** 服务端未应答，客户端 `net.tcp_recv(h, 1024)`，**When** 未设置超时，**Then** 该调用阻塞直到对端关闭或出错；设置 `net.set_timeout(h, 500)` 后超时 MUST 转为诊断而非无限等待。

### R5-error-semantics — 连接/超时/句柄错误诊断形式 [implemented]

每类失败 MUST 携带可定位的前缀与底层原因文本；句柄类型不匹配与未知句柄分别有固定文案。

- 依据：`net.rs` 各方法的 `map_err` 闭包；`builtins.rs::net_call` 的 `map_err` 包装为 `RuntimeError`
- 约束 1：连接类：`bind {addr}: {e}`、`connect {addr}: {e}`、`accept on handle {id}: {e}`。
- 约束 2：IO 类：`send on handle {id}: {e}`、`recv on handle {id}: {e}`、`udp send to {addr}: {e}`、`udp recv on handle {id}: {e}`。
- 约束 3：句柄类：`unknown network handle {id}`、`handle {id} is not a TCP listener` / `is not a TCP stream` / `is not a UDP socket` / `is not a websocket`。
- 约束 4：运行期错误 MUST 附带调用栈 note（见 [`../interpreter/spec.md`](../interpreter/spec.md) R4）。

#### 场景
- **Given** 对一个 UDP 套接字句柄调用 `net.tcp_send`，**When** 求值，**Then** 诊断含 `is not a TCP stream` 与句柄编号。
- **Given** 对已移除的句柄再次调用任意网络函数，**When** 求值，**Then** 诊断含 `unknown network handle`。

### R6-resource-release — 句柄关闭与注册表回收 [implemented]；关闭幂等性 [partial]

`net.close(handle)` / `ws.close(handle)` MUST 从注册表移除句柄并释放底层 OS 资源；`NetRegistry` 的 `Drop` MUST 清空全部残留句柄。

- 依据：`net.rs::NetRegistry::close`、`impl Drop for NetRegistry`
- 约束 1（残缺，未验证为有意设计）：重复关闭同一编号 MUST 失败并报 `unknown network handle {id}`——当前关闭操作**不是幂等**的；二次关闭不报"已关闭"而是按未知句柄处理。
- 约束 2：进程退出时 VM 销毁连带 `NetRegistry` 析构，未显式 `close` 的句柄由 OS 回收；规格层不保证析构诊断。
#### 场景
- **Given** `let h = net.tcp_connect("127.0.0.1:80"); net.close(h);`，**When** 再次 `net.close(h)`，**Then** 第二次调用诊断含 `unknown network handle`（当前非幂等）。
- **Given** 程序退出而持有未关闭的监听句柄，**When** VM 析构，**Then** 注册表 Drop 清空句柄列表，底层套接字由 OS 释放。
