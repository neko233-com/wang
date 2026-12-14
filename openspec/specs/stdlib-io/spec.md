# stdlib-io — 句柄/流 IO 门面、gather/scatter、轮询 watch

## Purpose

> 范围：内置包 `io` 的签名、与 `fs`/`sys.*` 的分层关系、同步求值边界、watch 轮询限制与平台可用面。
> 实现：`crates/wang-core/src/builtins.rs`（`Sys.FsSeek` 原语）、`crates/wang-core/src/builtin_packages.rs`（注册）、`crates/wang-core/stdlib/io.wang`；测试 `crates/wang-core/stdlib/tests/io.test.wang`、`examples/tests.test.wang`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-handle | open / read / write / seek / close / 整文件读写 | [implemented]（native 解释器；seek 已对齐 native AOT） |
| R2-gather | writev / readv 多缓冲 | [partial]（聚合单写 / 逐段读；非 iovec 散射） |
| R3-async | `async_*` 包装 | [implemented]，**同步求值**；非真异步 |
| R4-watch | size+mtime 轮询快照 | [partial]（无事件订阅、无后台线程；回调循环 [planned]） |
| R5-sandbox | 复用 fs containment，回归不弱化 | [implemented] |
| R6-boundary | AOT / wasm / 平台边界 | [partial] |

## Requirements

### Requirement: R1-handle — 句柄与整文件读写 [implemented]

`io.open(path, mode)` MUST 返回持有底层 `sys.*` 句柄的 `Handle`；`mode` 接受 `r` / `w` / `a` / `rw`，未知模式 MUST panic。

#### Scenario: R1-handle 场景

- **Given** 写入 `"0123456789"`，**When** reader `seek(5, 0)` 后读 5 字节，**Then** 返回 `"56789"`；`seek(-3, 1)` 与 `seek(-3, 2)` 均落到位置 7。
- **Given** 4 段各 4 字节经 `writev` 写出，**When** 读回整文件，**Then** 等于 `"0123456789abcdef"`，返回写入字节数 16。

**R1-handle 约束与验证依据**

- `read(handle, max)` MUST 经 `Sys.FsReadChunk` 读取；`write(handle, data)` MUST 经 `Sys.FsWriteChunk` 写出并返回字节数；`close(handle)` MUST 释放句柄槽位。
- `seek(handle, offset, whence)` MUST 定位到新位置并返回该位置；`whence`：0=起点、1=当前、2=末尾；其它值 MUST 返回 `InvalidPath` 信封。
- `read_all(path)` / `write_all(path, data)` MUST 经 `Sys.FsReadText` / `Sys.FsWriteText` 整文件读写，与 `fs.read_text` / `fs.write_text` 同一沙箱路径。
- `rw` 模式当前复用 reader 槽位；专用 O_RDWR 打开为 [planned]。

### Requirement: R2-gather — scatter/gather [partial]

- `writev(handle, buffers: List<string>)` MUST 聚合所有段后发出一次 `write_all`，返回总字节数。它**不是**真实 `writev(2)` iovec 散射：段在单一写调用点聚合，未作为独立 iovec 交给内核。
- `readv(handle, caps: List<int64>)` MUST 按容量逐段顺序读，返回每段一个字符串；每段一次 read 调用，**不是**单次 `readv(2)` iovec 填充。
- 真实散射/聚集 syscall 为 [planned]，阻塞项：语言无 bytes 类型、跨平台 std 无便携 readv/writev 封装。

#### Scenario: R2-gather 场景

- **Given** 容量 `[4, 4, 8]`，**When** 对 `"0123456789abcdef"` 调 `readv`，**Then** 三段依次为 `"0123"`、`"4567"`、`"89abcdef"`。

### Requirement: R3-async — 同步求值的“异步”包装 [implemented]（同步）

`async_read` / `async_write` / `async_read_all` / `async_write_all` MUST 分别等价于 `read_all` / `write_all`。

- 文档与代码注释 MUST 显式标注：**同步求值**，无调度器、无状态机、无后台线程；调用阻塞当前流直到 syscall 返回。
- 禁止在文档/注释中把这些包装描述为非阻塞 IO、协程或 Future。
- 真实异步（线程池 / 完成端口 / 就绪队列）为 [planned]。

#### Scenario: R3-async 场景

- **Given** `io.async_write(path, body)` 后 `io.async_read(path)`，**When** 运行，**Then** 往返一致；调用期间不切换线程、不注册回调。

### Requirement: R4-watch — 轮询文件观察 [partial]

- `watch_snapshot(path)` MUST 返回 `fs.stat` 快照（`size`、`modified` 等）；`watch_poll(path, prev)` MUST 对比上一快照，返回 `{changed: bool, current}`。
- 变更判定 MUST 只比较 size 与 mtime；不做内容哈希。
- MUST 无 OS 事件订阅（无 FSEvents / ReadDirectoryChangesW / inotify）；MUST 无后台线程。
- 带用户回调的阻塞 `watch(path, cb, interval)` 循环为 [planned]：Wang 层缺按名字回调命名函数的宿主钩子。

#### Scenario: R4-watch 场景

- **Given** 快照 `prev` 后改写文件（size 变化），**When** `watch_poll(path, prev)`，**Then** `changed == true`；再轮询一次未改动文件，**Then** `changed == false`。

### Requirement: R5-sandbox — 沙箱回归 [implemented]

`io` 门面 MUST NOT 弱化 `fs` containment：越界路径在 `sys.*` 信封中仍返回 `SandboxViolation`；未授权能力仍返回 `PermissionDenied`。

#### Scenario: R5-sandbox 场景

- **Given** `Sys.FsReadText("../secret")`，**When** 解释器运行，**Then** 信封 `kind == "SandboxViolation"`，文件未被读取。
- **Given** 绝对路径指向根外（Windows `C:/Windows`，POSIX `/etc`），**When** 读取，**Then** `kind == "SandboxViolation"`。

### Requirement: R6-boundary — 平台边界 [partial]

- native 解释器：R1–R4 全部可用（R2/R4 按上述限制标注）。
- native AOT（Cranelift `build-bin`，Windows x64）：`Sys.FsSeek` 已对齐 `SetFilePointerEx`；open/read/write/close/stat 复用既有 C 运行时镜像；`writev`/`readv`/watch 原语经 Wang 层既有原语工作。
- 其他原生平台按目标分别验收 `Sys.FsSeek` 和各个流原语，未支持的操作必须显式报错，不得只返回成功信封。
- Wasm：`sys.*` 返回 `Unsupported` 信封。
- 平台不支持时 MUST 显式错误，不能静默返回空值。

#### Scenario: 按后端报告可用性

- **WHEN** 按后端报告可用性
- **THEN** 不得把 native 解释器的实现当作所有宿主均已实现。

### Requirement: R7-posix — hosted 流
Linux hosted native MUST 核对读写句柄类型，拒绝已关闭句柄，读取上限为 1 至 1048576 字节，定位使用 start/current/end 三种来源。

#### Scenario: 重定位
- **WHEN** 在同一文件写入分块内容，定位后分段读取
- **THEN** 返回字节数及数据与 VM 一致，结束位置读取返回空串。

### Requirement: Checked string lines on Windows x64 standard error

On Windows x64 MSVC, a reachable checked `Io.Eprintln(string)` MUST evaluate its argument once and, on a healthy redirected standard error handle, write exactly the string's UTF-8 bytes and one LF. It MUST NOT write the line to standard output, mark a test failure, add diagnostic decoration or stop the program. This is a synchronous non-retaining use. No ordering between the two streams is guaranteed.

#### Scenario: Text bytes remain separate from normal results

- **WHEN** a program emits an empty line, text with a NUL and supplementary scalar, and text already ending in LF, interleaved with normal output
- **THEN** standard error contains the complete bytes with an extra LF per call, including the empty line, and the original standard output is unchanged
- **AND** a side effect in an argument occurs once and its borrowed text can still be used afterwards

#### Scenario: Admission stays narrow

- **WHEN** a checked non-string argument reaches this native entry or its Io module is pruned
- **THEN** native compilation rejects it rather than reinterpreting the value or falling back to the VM
- **AND** a product with no reachable use does not import the private stderr helper from its generated code object

#### Scenario: A synchronous write makes limited progress

- **WHEN** a payload write reports only some of the bytes requested
- **THEN** the next write starts at the first unsent byte; failure, zero progress or an invalid count stops the call without retries or a fabricated success line
