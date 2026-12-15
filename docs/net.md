# net — TCP / UDP 套接字（零拷贝字节通路）

`net` 是内置命名空间，不需要 `import`。句柄（handle）为整数标识，`Net.Close` 释放。本页覆盖两类收发通路：

- **字符串 / hex 通路**（既有）：`Net.TcpSend` / `Net.TcpRecv` / `Net.TcpSendHex` / `Net.TcpRecvHex` / `Net.UdpSend` / `Net.UdpRecv`，数据经 `String` 中转，非 UTF-8 字节会被替换或经 hex 编解码。
- **零拷贝字节通路**（本轮新增）：`Net.TcpSendBytes` / `Net.TcpRecvInto` / `Net.UdpSendBytes` / `Net.UdpRecvInto`，直接读写调用方预分配的 `byte[]` / `memview`，不产生中间 `String`，也不产生中间 `Vec<u8>` 缓冲。

既有字符串 / hex API 保留可用，未标记废弃；新代码写二进制协议（Postgres / MySQL / Kafka / 自定义帧）应优先使用字节通路。

## API

### 字节级收发原语

| 函数 | 签名 | 返回 | 语义 |
|---|---|---|---|
| `Net.TcpSendBytes` | `handle: int64, data: byte[]` / `memview` | `int32` | 从缓冲视图直写 TCP 流，返回实际发送字节数。`data` 为 `memview` 时只发窗口区间。 |
| `Net.TcpSendWindow` | `handle: int64, owner: bytes, start: int64, end: int64` | `int32` | 受检同步发送本地所有者的半开字节窗口。不创建可外泄的 `memview`，不拷贝载荷。 |
| `Net.TcpRecvInto` | `handle: int64, buf: byte[]` / `memview`, `off: int64, len: int64` | `int32` | 直接读入 `buf` 的 `[off, off+len)` 窗口；返回实际读取字节数。对端干净关闭（EOF）返回 `0`。 |
| `Net.UdpSendBytes` | `handle: int64, addr: string, data: byte[]` / `memview` | `int32` | 从缓冲视图直发 UDP 数据报，返回发送字节数。 |
| `Net.UdpRecvInto` | `handle: int64, buf: byte[]` / `memview`, `off: int64, len: int64` | `int32` | 直接读入缓冲窗口；返回实际接收数据报的字节数。UDP 数据报大于窗口时按窗口长度截断。 |

### 既有通路（保留）

| 函数 | 签名 | 返回 | 备注 |
|---|---|---|---|
| `Net.TcpListen` | `addr: string` | `int64` | 监听句柄 |
| `Net.TcpAccept` | `server: int64` | `int64` | 阻塞接受连接 |
| `Net.TcpConnect` | `addr: string` | `int64` | 连接句柄 |
| `Net.TcpSend` | `handle: int64, data: string` | `int32` | 字符串发送 |
| `Net.TcpSendHex` | `handle: int64, hex: string` | `int32` | hex 字符串解码后发出 |
| `Net.TcpRecv` | `handle: int64, max: int32` | `string` | 非 UTF-8 被替换字符替换 |
| `Net.TcpRecvHex` | `handle: int64, max: int32` | `string` | 收到小写 hex 字符串，字节精确保留 |
| `Net.UdpBind` | `addr: string` | `int64` | 绑定 UDP 套接字 |
| `Net.UdpSend` | `handle: int64, addr: string, data: string` | `int32` | 字符串 UDP 发送 |
| `Net.UdpRecv` | `handle: int64, max: int32` | `string` | 字符串 UDP 接收 |
| `Net.SetTimeout` | `handle: int64, ms: int32` | `void` | 读超时；`ms <= 0` 清除超时 |
| `Net.LocalAddr` | `handle: int64` | `string` | 本地地址 |
| `Net.PeerAddr` | `handle: int64` | `string` | 对端地址 |
| `Net.Close` | `handle: int64` | `void` | 关闭句柄（当前非幂等） |

## 语义与错误

- **零拷贝契约**：send 侧把缓冲的借用切片直接交给 `write_all`；recv 侧在调用方缓冲的借用切片上 `read`。通路本身不分配新的字节缓冲、不构造中间字符串。`memview` 对象本身是一个小的 `Rc` 句柄（视图分配），不是字节拷贝；复用同一 `memview` 可避免该句柄开销。
- **窗口校验**：`off < 0`、`len < 0`、`off + len > 缓冲长度` MUST 报错，文案 `recv_into range {off}..{off+len} out of bounds (buffer length {cap})`。类型不是 `byte[]` / `memview` 时报 `expected `byte[]` or `memview`, found `{type}``。
- **EOF / 关闭**：TCP `recv_into` 在对端干净关闭时返回 `0`；超时、连接重置、句柄类型不匹配、未知句柄沿用既有错误前缀（见规格 R5）。
- **部分写 / 部分读**：send 侧内部 `write_all` 保证写满整个视图后返回；recv 侧单次 `read`/`recv_from` 返回多少算多少，返回值即实际字节数，调用方负责循环收满帧。
- **阻塞模型**：与既有 `net.*` 一致，全部为阻塞式同步调用；无内置事件循环 / 非阻塞轮询。协程化网络 API 仍为 `[planned]`。
- **UDP 上限**：`udp_recv_into` 窗口长度由调用方给定；单数据报超过窗口时截断，不额外分配扩容。

### 受检的同步发送窗口

在普通同步函数体中，先将 `Bytes.New` 绑定到未暴露的不可变本地变量，
然后用顶层 `let` 绑定 `Net.TcpSendWindow` 的发送字节数。直接受检的
`Net.TcpRecvInto` 可以填充这个缓冲区，不会发布它；这不会放宽既有
`Bytes.TryGrow` 或 `Bytes.WithReadWindow` 的规则。四个操作数按从左到右
各求值一次。发送前验证 `0 <= start <= end <= owner.Len()` 与有符号
32 位长度上限。合法空窗口仍检验 socket，但不发送；网络错误仍可能在
部分字节已经发出后发生。接收或其它任务不会获得发送中的视图。

需要 `Net` 和 `Bytes` 两项能力。该入口的 native lowering 限于 Windows x64，
VM 单独检查该调用，WebAssembly 不支持。旧的 `Net.TcpSendBytes` 及性能
基准仍保持各自的兼容入口。

## 实测数据（解释器，本机回环）

> 机器：Windows 本机；debug 构建 `target\debug\wang.exe`；仅 `127.0.0.1` 回环。基准程序：`examples/net_bench_bytes.wang`，块大小 64 KiB，echo ping-pong（客户端发一帧、服务端收回并回显、客户端收回一帧）。吞吐按**客户端两个方向合计**字节数（`2 × payload`）/ 墙钟秒计算。
>
> 下列数字来自**解释器**，受解释器分发开销主导，不代表内核回环带宽上限；native AOT 状态见下方边界清单。

### 回显正确性

`examples/net_echo_bytes.wang` 的历史输出形状（临时端口随运行变化）：

```text
listen=127.0.0.1:61131
sent=5 recv=5 reply=5 match=true
```

### 吞吐对比（MB/s，两位小数）

| 负载 | 字节通路（复用缓冲） | 字节通路（每包新分配） | hex 旧通路 | 新/旧 比值（复用） |
|---|---|---|---|---|
| 1 MiB | 725.16 MB/s（2758 µs） | 566.57 MB/s（3530 µs） | 3.74 MB/s（535249 µs） | 193.9× |
| 8 MiB | 954.37 MB/s（16765 µs） | 973.06 MB/s（16443 µs） | 3.53 MB/s（4538760 µs） | 270.4× |
| 64 MiB | 1112.08 MB/s（115100 µs） | 966.01 MB/s（132504 µs） | 3.68 MB/s（34820340 µs） | 302.2× |

原始输出：

```text
size=1MiB chunk=65536
  bytes-reuse: 2758 us, 725.1631617113851 MB/s
  bytes-alloc: 3530 us, 566.5722379603399 MB/s
  hex-legacy : 535249 us, 3.736578676466467 MB/s
size=8MiB chunk=65536
  bytes-reuse: 16765 us, 954.3692215926037 MB/s
  bytes-alloc: 16443 us, 973.0584443228122 MB/s
  hex-legacy : 4538760 us, 3.5251919026342 MB/s
size=64MiB chunk=65536
  bytes-reuse: 115100 us, 1112.076455256299 MB/s
  bytes-alloc: 132504 us, 966.0085733260881 MB/s
  hex-legacy : 34820340 us, 3.676012353699016 MB/s
```

### 延迟（64 B ping-pong，1000 次采样）

```text
latency 64B samples=1000 P50=71 us P99=153 us
```

| 指标 | 值 |
|---|---|
| 采样次数 | 1000 |
| P50 | 71 µs |
| P99 | 153 µs |

### 分配次数（代理指标，非真实计数）

Wang 分析器当前**没有暴露堆分配计数器**，无法给出逐次分配的真实数字。基准用两种情形做代理对比：

- **复用缓冲**：固定 `byte[]` 全程复用，通路内不分配字节缓冲；
- **每包新分配**：每块通过 `slice(0, chunk)` 新建一个 `byte[]` 并拷贝，代理每包分配 + 拷贝的代价。

上表两列耗时差即该代理指标；它不等于真实分配次数，也不区分 `Rc` 句柄、视图对象与底层 `Vec` 扩容。真实分配计数需分析器新增分配事件埋点（`[planned]`）。

## 边界清单

| 项 | 状态 | 说明 |
|---|---|---|
| 解释器 TCP 字节收发 | [implemented] | `Net.TcpSendBytes` / `Net.TcpRecvInto`，本机回显实测通过。 |
| 解释器 UDP 字节收发 | [implemented] | `Net.UdpSendBytes` / `Net.UdpRecvInto`，回环单播实测通过。 |
| native AOT（Cranelift / `build-bin` native） | Windows x64、Linux x86_64 musl 实测 | TCP/UDP 直接读写字节和子视图。Windows 将 WSAEMSGSIZE 的已接收前缀作为截断消息返回，后续数据报独立。macOS 原生未实测。 |
| WebSocket `ws.*` | native 不支持 | `ws://` 的解释器结果不能作为 Cranelift 证据；原生调用必须显式拒绝。字节通路不覆盖 WS 帧。 |
| WebAssembly 运行时 | 不可用 | `net.*` 整组在 wasm32 目标返回 `is not available in the WebAssembly runtime`。 |
| 非阻塞 / IO 多路复用 | [planned] | 无 `poll` / 事件循环 / 就绪队列；当前全部阻塞。 |
| 真实分配计数 | [planned] | 分析器缺分配事件埋点，当前仅代理对比。 |

## 示例

```wang
// examples/net_echo_bytes.wang
fn main() {
    let listener = Net.TcpListen("127.0.0.1:0");
    let addr = Net.LocalAddr(listener);
    let client = Net.TcpConnect(addr);
    let server = Net.TcpAccept(listener);

    let sent: bytes = b"hello";
    let n_send = Net.TcpSendBytes(client, sent);

    let recv: bytes = Bytes.New(16);
    let n_recv = Net.TcpRecvInto(server, recv, 0, 16);
    let n_echo = Net.TcpSendWindow(server, recv, 0, n_recv);
    AssertEq(n_echo, n_recv);

    let reply: bytes = Bytes.New(16);
    let n_reply = Net.TcpRecvInto(client, reply, 0, 16);
    Io.Println("sent={n_send} recv={n_recv} reply={n_reply}");
}
```

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\net.test.wang -j 4
cargo test -p wang-core --lib net::
```

## 跨平台回归

在仓库根目录以 pwsh 执行：

```powershell
.\target\debug\wang.exe test tests/native-network.test.wang --strict
.\target\debug\wang.exe test tests/native-network.test.wang --strict --native
pwsh -NoProfile -File scripts/verify-hosted-linux.ps1
```

Windows x64 与 Linux x86_64 musl 的 VM 和原生测试均覆盖地址、hex、EOF、UDP 子视图截断、失效编号不复用、UTF-8 替换、分段/连续帧、超长帧拒绝、半帧关闭和 262145 字节回显。Linux 脚本另起进程验证超时、错误句柄和偏移溢出；超时必须由程序主动报告，外部看门狗终止不算通过。

套接字是进程资源，不要用 fd 猜测 Wang 句柄。关闭后句柄失效。调用方应在关闭前协调同一连接上的任务；并发关闭不保证取消另一个任务正在执行的阻塞操作。服务端使用独立的关闭协议，见 [server](server.md)。
