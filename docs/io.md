# io — 句柄/流 IO 门面

> Windows x64 Cranelift 已接入 `Sys.FsSeek`，文件句柄往返测试通过。包函数和 `Io.*` 内建不等价，后者需按操作核验。

`io` 是内置官方包，`import io;` 不需要 `wang.toml` 依赖。它叠在沙箱化 `fs` 包所用的同一套 `sys.*` 原语之上，提供句柄/流式 API、整文件读写、gather/scatter 辅助与轮询 watch 原语。

## 与 `fs` 的关系（不允许两套语义）

> 命名提示：`import io;` 引入本包后，若同一文件还要用内置 stdio（`Io.Println` / `Io.Print` / `Io.ReadLine` 等），请用包别名避免遮蔽：`import io as iof;`，包调用写 `iof.open(...)`，stdio 仍写 `Io.Println(...)`。

| 层 | 位置 | 职责 |
|---|---|---|
| 低层原语 | `sys.fs_*`（`crates/wang-core/src/builtins.rs`） | 路径规范化、containment 校验、能力令牌、句柄表、实际 syscall；返回 JSON 错误信封 |
| 沙箱文件系统包 | `fs`（`crates/wang-core/stdlib/fs.wang`，文档 [`fs.md`](./fs.md)） | 目录/元数据/遍历/原子写/能力令牌的 Wang 层封装 |
| 流门面包 | `io`（本包，`crates/wang-core/stdlib/io.wang`） | 句柄 open/read/write/seek/close、整文件读写、gather/scatter、watch 快照 |

- `io` 不做第二套沙箱：每个调用仍走 `sys.*` 信封，继承 `fs` 的 `SandboxViolation` / `PermissionDenied` / `NotFound` 分类。
- 需要目录遍历、元数据、原子写、能力令牌时用 `fs`；需要持有句柄做流式读写/随机定位时用 `io`。
- 二进制负载沿用 `fs` 约定：字符串承载 UTF-8 文本；原始字节用小写 hex（`crypto.hex_*` / `fs.read_bytes`），语言暂无 bytes 类型。

## API

### 句柄

| 类型 / 函数 | 签名 | 说明 |
|---|---|---|
| `open` | `(path: string, mode: string) -> Handle` | `mode`：`r` 读、`w` 截断写、`a` 追加、`rw` 读写 |
| `Handle.read` | `(max: int64) -> string` | 请求上限限制到 1 至 1,048,576 字节（含边界）；`max <= 0` 按 1 字节请求；EOF 返回空串 |
| `Handle.write` | `(data: string) -> int64` | 写一段，返回字节数 |
| `Handle.seek` | `(offset: int64, whence: int64) -> int64` | 定位；`whence` 0=起点、1=当前、2=末尾；返回新位置 |
| `Handle.close` | `() -> void` | 关闭句柄 |
| `read` | `(handle: Handle, max: int64) -> string` | 句柄方法的自由函数形式 |
| `write` | `(handle: Handle, data: string) -> int64` | 同上 |
| `seek` | `(handle: Handle, offset: int64, whence: int64) -> int64` | 同上 |
| `close` | `(handle: Handle) -> void` | 同上 |

### 整文件

| 函数 | 签名 | 说明 |
|---|---|---|
| `read_all` | `(path: string) -> string` | 整文件读为 UTF-8 字符串 |
| `write_all` | `(path: string, data: string) -> void` | 覆盖写整文件 |

### scatter / gather

| 函数 | 签名 | 状态 | 说明 |
|---|---|---|---|
| `writev` | `(handle: Handle, buffers: List<string>) -> int64` | [partial] | 聚合所有段到一个缓冲，一次 `write_all` 写出；返回总字节数。**不是**真实 `writev(2)` iovec 散射调用：段在单一写调用点聚合，未作为独立 iovec 交给内核。 |
| `readv` | `(handle: Handle, caps: List<int64>) -> List<string>` | [partial] | 按容量逐段顺序读，每段一次 read 调用；**不是**单次 `readv(2)` iovec 填充。 |

> 真实散射/聚集 syscall（`writev(2)` / `readv(2)`，Windows 无标准等价物）为 `[planned]`，受限于语言无 bytes 类型与跨平台 std 封装。

### “异步”面（同步求值）

| 函数 | 签名 | 说明 |
|---|---|---|
| `async_read` | `(path: string) -> string` | 等价 `read_all` |
| `async_write` | `(path: string, data: string) -> void` | 等价 `write_all` |
| `async_read_all` | `(path: string) -> string` | 等价 `read_all` |
| `async_write_all` | `(path: string, data: string) -> void` | 等价 `write_all` |

**!!! 这些 `async_*` 函数是同步求值**，对齐 Wang 当前 `async/await` 基线：无调度器、无状态机、无后台线程；调用阻塞当前执行流直到 syscall 返回。不要当作非阻塞 IO 使用。真实异步（线程池 / 完成端口 / 就绪队列）为 `[planned]`。

### 文件 watch（[partial] 轮询）

| 函数 | 签名 | 说明 |
|---|---|---|
| `watch_snapshot` | `(path: string) -> json` | 取 `fs.stat` 快照：`size`、`modified`（epoch 毫秒）、`is_file` 等 |
| `watch_poll` | `(path: string, prev: json) -> json` | 对比上一快照，返回 `{changed: bool, current: <stat>}` |

限制：

- 无 OS 事件订阅：不使用 FSEvents / ReadDirectoryChangesW / inotify。
- 无后台线程；调用方在自己的循环里驱动 `watch_poll`。
- 变更判定只比 size + mtime，不做内容哈希比对；mtime 同 tick 且 size 不变时漏报。
- 带用户回调的阻塞 `watch(path, cb, interval)` 循环为 `[planned]`：Wang 层还没有按名字回调命名函数的宿主钩子。

## 能力矩阵

| 能力 | Windows | Linux | macOS | 备注 |
|---|---|---|---|---|
| 句柄 open / read / write / close | ✅ | ✅ | ✅ | 复用 `sys.fs_open_*` / `read_chunk` / `write_chunk` / `close` |
| `seek`（set / cur / end） | ✅ | ✅ | ✅ | 解释器 `std::io::Seek`；Windows x64 native 用 `SetFilePointerEx`，Linux x86_64 hosted native 用 `lseek`；macOS native 待验证 |
| 整文件读 / 写 | ✅ | ✅ | ✅ | 复用 `Sys.FsReadText` / `write_text` |
| `writev` 聚合写 | [partial] | [partial] | [partial] | 单写调用点聚合；非 iovec 散射 |
| `readv` 逐段读 | [partial] | [partial] | [partial] | 逐段 read；非单次 readv |
| `async_*` 包装 | [implemented] 同步求值 | 同左 | 同左 | 非真异步；无调度器/状态机 |
| watch 快照 / 轮询对比 | [partial] | [partial] | [partial] | size+mtime 轮询；无事件订阅、无后台线程 |
| 带回调 watch 循环 | [planned] | [planned] | [planned] | 需命名函数回调宿主钩子 |
| 真异步 IO | [planned] | [planned] | [planned] | 线程池 / 完成端口 / 就绪队列 |
| Wasm 运行时 | ❌ | ❌ | ❌ | `sys.*` 返回 `Unsupported` 信封 |

## 实测数据

> 机器：Windows 本机；debug 构建（`target\debug\wang.exe`）与 Cranelift `build-bin --backend native` 产物各跑一次。基准程序：`benchmarks/wang/io_throughput.wang`、`io_writev.wang`、`io_watch.wang`。读取耗时受 UTF-8 有损转换与解释器分发影响，两次运行有抖动，下列为首轮原始值。

### 8 MB 顺序写 / 读回吞吐

| 运行时 | 写耗时 | 写吞吐 | 读耗时 | 读吞吐 |
|---|---|---|---|---|
| 解释器（debug） | 16 ms | 500.00 MB/s | 39 ms | 205.13 MB/s |
| native AOT（Cranelift PE） | 6 ms | 1333.33 MB/s | 40 ms | 200.00 MB/s |

原始输出（解释器）：

```text
io-throughput bytes=8388608 write_ms=16 read_ms=39 write_mb_s=500.0 read_mb_s=205.12820512820514
```

原始输出（native AOT）：

```text
io-throughput bytes=8388608 write_ms=6 read_ms=40 write_mb_s=1333.3333333333333 read_mb_s=200.0
```

### writev 4 段聚合写 vs 4 次单独写（500 轮，每轮 4 KB，共 2 MB/臂）

| 运行时 | `writev` 聚合 | 4 次单独写 | 比值 |
|---|---|---|---|
| 解释器（debug） | 67 ms | 169 ms | 聚合约 2.52× 快 |
| native AOT | 15 ms | 27 ms | 聚合约 1.80× 快 |

原始输出：

```text
# 解释器
io-writev rounds=500 writev_ms=67 separate_ms=169
# native AOT
io-writev rounds=500 writev_ms=15 separate_ms=27
```

### watch 轮询成本（10 000 轮 tight poll，无 sleep）

| 运行时 | 总墙钟 | 单次轮询 |
|---|---|---|
| 解释器（debug） | 27532 ms | 2753.20 µs/次 |
| native AOT | 11740 ms | 1174.00 µs/次 |

单次轮询 = 一次 `stat` syscall + 快照字段对比 + JSON 信封往返。CPU 时间**未测**：Wang 侧没有暴露进程 CPU tick 接口，上表为墙钟（wall-clock）值。

### 分配次数

**未测**。`wang analysis --json` 暴露的字段为 `calls` / `elapsed_ms` / `live_slots` / `profile`，没有堆分配计数器；watch 基准结束时 `live_slots = 0`。逐次分配计数需要分析器新增分配事件埋点，列为后续项。

## 示例

```wang
import io;
import fs;

fn main() {
    let dir = fs.temp_dir("io-demo");
    let path = fs.join(dir, "demo.txt");

    let w = io.open(path, "w");
    io.write(w, "hello ");
    io.write(w, "wang");
    io.close(w);

    let r = io.open(path, "r");
    io.seek(r, 6, 0);
    Io.Println(io.read(r, 16)); // wang
    io.close(r);

    Io.Println(io.read_all(path));
}
```

## 回归

```powershell
.\target\debug\wang.exe test crates\wang-core\stdlib\tests\io.test.wang -j 4
```
