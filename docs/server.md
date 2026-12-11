# server — 线程化 TCP 服务 + 长度前缀二进制 RPC

`server` 是内置官方包：`import server;` 不需要 `wang.toml` 依赖。底层机器在解释器后端（`crates/wang-core/src/server.rs`），Wang 侧门面在 `crates/wang-core/stdlib/server.wang`。本页同时覆盖服务生命周期、并发模型、超时/取消、优雅关闭与 RPC 线格式（RPC 不再单列 `docs/rpc.md`）。

## 架构与并发模型

**当前实现：acceptor OS 线程 + 每连接一个 worker OS 线程。**

- `bind`：在指定地址上 `TcpListener::bind`，返回服务端句柄。
- `start`：取走 listener 起一个 acceptor 线程；`accept` 成功后登记连接，并为该连接 `std::thread::spawn` 一个 worker 线程循环读帧、分发、回写。
- worker 线程数随连接数增长；连接断开（EOF / 重置 / 写失败）后 worker 退出。
- **就绪多路复用（epoll / IOCP / kqueue）为 `[planned]`**，当前不是事件循环，也不是线程池 + 阻塞 IO 的池化模型；超大 fan-out（单进程数万线程）是已知边界，见文末清单。

> 解释器自身的调度器是固定 worker 池（按机器并行度），Job 跑独立 `Vm`、run-to-completion；阻塞 host 调用会占住 worker，且每个 worker Vm 有自己的 `NetRegistry`，socket 句柄不能跨 Vm 共享。因此 Wang 代码层无法自行做多连接并发服务，并发服务循环落在 Rust 运行时，这是本包把 acceptor/worker 线程做在后端的原因。

## 状态机与优雅关闭

```text
bind ──► start ──► serve (accept + per-conn worker)
                        │
                        ▼
                     shutdown(handle, drain_ms)
```

`shutdown` 顺序：

1. 置 `stopping`，关闭监听，**停止接受新连接**；
2. 轮询等待在途连接排空（上限 `drain_ms`，1 ms 轮询一次）；
3. 超时后清空连接表，**强关剩余连接**；
4. 返回经过的墙钟时间（微秒）。

关闭耗时在示例 `shutdown drain=53 us` 量级（空闲排空）。`drain_ms <= 0` 表示不等待，直接强关。

## `async` 语义（如实说明）

**当前无异步调度器。** `async fn` / `await` 在解释器里是同步求值：调用即执行到返回点，没有协程调度器、没有就绪队列、不跨线程切换。本包不引入真调度器，worker 线程是 OS 线程，不是语言级协程。

## 超时与取消

- **读超时**：沿用 `Net.SetTimeout(handle, ms)`；server 连接句柄在后端持有，worker 内的阻塞读受同一套超时约束。`ms <= 0` 清除超时。
- **任务取消**：既有 `Task.Cancel` / `token.cancel` 已具备，取消在 sleep / 通道阻塞点自杀式退出。server 侧 worker 没有独立的可取消句柄；连接关闭即 worker 退出，不提供按请求粒度的在线取消。

## RPC 线格式（二进制，禁止 JSON 中转）

```text
frame   = u32 LE payload_len | payload
payload = 方法参数字节（按方法约定解释）
```

- 长度前缀为小端 `u32`；payload 直接走 `byte[]` / `memview` 零拷贝通路，中间层**不产生中间 `String`**，也不产生中间 `Vec<u8>` 缓冲（复用车道 A 的 `Net.TcpSendBytes` / `Net.TcpRecvInto`）。
- 内置方法（`start(handle, mode)` 的 `mode` 选择）：

| mode | 入参 | 回包 |
|---|---|---|
| `echo` | 任意 payload | 原样回包，字节与请求一致 |
| `add` | 16 字节：两个 i64 LE（`a` 低 8 字节 + `b` 高 8 字节） | 8 字节：和的 i64 LE |

参数打包 / 解包由后端原语完成，避免在 Wang 层做位运算：

| 函数 | 签名 | 返回 | 说明 |
|---|---|---|---|
| `server.frame` | `payload: byte[]` | `byte[]` | 包成长度前缀帧（u32 LE len \| payload） |
| `server.frame_len` | `header: byte[]` | `int64` | 从 4 字节头部读 u32 LE 长度；短头返回 `-1` |
| `server.pack_i64` | `a: int64, b: int64` | `byte[]` | 打包 16 字节 i64 LE 对（`add` 入参） |
| `server.unpack_i64` | `reply: byte[]` | `int64` | 读前 8 字节 i64 LE；短缓冲返回 `0` |

### RPC 客户端

```wang
import server;

let client = server.rpc_client(server.addr(srv));
let reply = client.call(payload);   // 发一帧、读一帧
client.close();
```

`RpcClient` 内部：`server.frame` 封帧 → `Net.TcpSendBytes` 直发 → `tcp_recv_into` 收 4 字节头 → `frame_len` 取长度 → 预分配回包缓冲 → 收满帧。

## API

| 函数 | 签名 | 返回 | 语义 |
|---|---|---|---|
| `server.bind` | `addr: string` | `int64` | 绑定监听地址，返回服务端句柄 |
| `server.start` | `handle: int64, mode: string` | `void` | 起 acceptor + worker 线程；`mode` ∈ `echo` / `add` |
| `server.shutdown` | `handle: int64, drain_ms: int64` | `int64` | 停止接受、排空（上限 `drain_ms`）、强关；返回关闭耗时 µs |
| `server.count` | `handle: int64` | `int64` | 当前在途 worker 连接数 |
| `server.addr` | `handle: int64` | `string` | 绑定的本地地址（`127.0.0.1:port`） |
| `server.failures` | `handle: int64` | `int64` | OS 拒绝派生 worker 线程的次数（commit / 线程上限） |
| `server.frame` | `payload: byte[]` | `byte[]` | 见 RPC 线格式 |
| `server.frame_len` | `header: byte[]` | `int64` | 见 RPC 线格式 |
| `server.pack_i64` | `a: int64, b: int64` | `byte[]` | 见 RPC 线格式 |
| `server.unpack_i64` | `reply: byte[]` | `int64` | 见 RPC 线格式 |

## 集群原语（接口冻结，全部 `[planned]`）

以下三个名字只做接口冻结，**当前调用显式报错 `[planned]`，不是已实现**：

| 名字 | 状态 | 说明 |
|---|---|---|
| `cluster.discover` | `[planned]` | 节点发现（播种地址、成员列表拉取） |
| `cluster.heartbeat` | `[planned]` | 节点心跳、超时判定 |
| `cluster.membership` | `[planned]` | 成员变更（加入 / 离开 / 视图版本） |

节点发现、心跳、成员变更的协议、一致性模型与持久化均未落地；本包不含任何集群组网代码。

## 边界清单

| 项 | 状态 | 说明 |
|---|---|---|
| 解释器 echo / add RPC | [implemented] | 本机回环实测通过（`examples/server_echo.wang`、`examples/server_rpc.wang`、`server.test.wang`） |
| 线程模型 | [implemented] | acceptor + 每连接 OS 线程；线程数随连接数增长 |
| 就绪多路复用 | `[planned]` | epoll / IOCP / kqueue 事件循环未实现 |
| 真异步调度器 | `[planned]` | 语言无调度器；`async fn` / `await` 同步求值 |
| 集群发现 / 心跳 / 成员 | `[planned]` | 见上节，调用显式报错 |
| native AOT（Cranelift / `build-bin` native） | **[blocked] 依赖 `byte[]`/`memview` AOT lowering** | 本包帧编解码与 RPC 回包都走 `byte[]`；native 后端尚未降低 `byte[]`/`memview`，使用本包的程序无法 lowering 成 native 产物。AOT 侧按未支持构造显式报错，不得静默回退解释器。 |
| WebAssembly 运行时 | 不可用 | `sys.server_*` 整组在 wasm32 目标返回 `is not available in the WebAssembly runtime` |
| 每连接线程上限 | 已知边界 | 线程栈与调度开销随连接数线性增长；万级长连接的实测数字见下方压测，达不到的部分如实记录卡点（errno / 句柄 / 线程数），不谎报 |

## 压测

> 机器：Windows 本机；debug 构建 `target\debug\wang.exe`；`127.0.0.1` 回环。负载驱动为外部 .NET TcpClient runspaces（`scripts/server_load.ps1`），服务端进程为 `examples/server_load_target.wang`。数字口径：QPS、P50 / P99（µs）、RSS（MB，两位小数）。下列结果来自解释器进程，受分发与线程模型主导，不代表内核回环上限。

### 1000 并发长连接 × 64 B 回显

负载驱动：1000 条并发连接，每条 20 次 64 B ping-pong（共 20000 采样），debug 构建，本机回环。下表为多次运行的中位数代表值（3 次采样）。

```text
qps=18276 p50=651us p99=15173us rss=15.88MB samples=20000 errors=0 elapsed=1.09s
```

| 指标 | 值 |
|---|---|
| QPS | 18276 |
| P50 | 651 µs |
| P99 | 15173 µs |
| 服务端 RSS | 15.88 MB |
| 错误数 | 0 |

> 尾延迟说明：debug 构建下线程/连接 1:1，P99 尾部受系统调度与线程饥饿影响，多次实测 P99 落在 3.4–17.4 ms 区间（P50 稳定在 0.61–0.92 ms）；P99 单次波动大，上表取中位数。

### 10000 连接稳定性

| 负载 | 建立 | 连接丢失（终保活探测） | 错误数 | 峰值 RSS | 备注 |
|---|---|---|---|---|---|
| 2000 连接 / 30 s | 2000/2000 | 0 | 0 | 82.25 MB | 约 2009 线程，保活探测全通过 |
| 10000 连接 / 60 s | 10000/10000 | 0 | 0 | 350.07 MB | 线程/连接 1:1；60 s 内进程未崩、未丢连接 |

### 10000 连接实测（原始输出）

```text
connected=10000/10000 drops=0 errors=0 peak-rss=350.07MB held=60s
```

- 10000 条连接在 60 s 保持期内建立成功、终保活探测 0 丢失、0 错误，峰值 RSS 350.07 MB；服务端进程未崩溃。
- 线程模型为每连接一个 OS 线程（2000 连接时采样约 2009 线程）；10000 连接对应约万级线程，栈与调度开销随连接数线性增长，这是该模型的已知上限边界。就绪多路复用（epoll / IOCP / kqueue）为 `[planned]`。
- 早期两次 30 s 试跑在并发爆发后的串行保活探测上出现过批量探测失败（当时峰值 RSS 349.12–351.48 MB，8 次连接失败）；60 s 正式跑复现为 0 丢失。该现象与 debug 构建下万级线程的调度饥饿有关，生产级低延迟需等事件循环模型落地。

## 示例

```wang
// examples/server_echo.wang
import server;

fn main() {
    let srv = server.bind("127.0.0.1:0");
    server.start(srv, "echo");
    let addr = server.addr(srv);

    let client = server.rpc_client(addr);
    let payload: bytes = b"hello-wang";
    let reply = client.call(payload);
    // reply 与 payload 逐字节一致

    client.close();
    let drain_us = server.shutdown(srv, 1000);
}
```

```wang
// examples/server_rpc.wang
let srv = server.bind("127.0.0.1:0");
server.start(srv, "add");
let client = server.rpc_client(server.addr(srv));
let params: bytes = Sys.ServerPackI64(40, 2);
let reply = client.call(params);
let sum = Sys.ServerUnpackI64(reply);   // 42
```

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\server.test.wang -j 4
```
