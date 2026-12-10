# 标准库函数表

> 源码依据：`crates/wang-core/src/builtins.rs`（`call_builtin` / `call_method` 分派）、`checker.rs`（签名与检查规则）。
> 调用方式：命名空间函数以 `ns.fn(...)` 形式调用，**不需要 import**；容器与字符串方法以 `receiver.method(...)` 调用。
> 配套：[`./language-reference.md`](./language-reference.md) 语法、[`./packages.md`](./packages.md) 包管理。

## 0. 可用性约定

- **native 构建**：`fs` / `net` / `ws` 系列在原生解释器可用；编译到 WebAssembly 运行时这些函数会报 `` `<ns>.<fn>` is not available in the WebAssembly runtime ``。`gc` 与容器方法在 native / wasm 均可用。
- `json` 值在运行时是 `Rc<RefCell<serde_json::Value>>`，可经自由函数或值方法两种方式操作。
- 返回列中的 `int64` / `float64` / `bool` / `string` / `json` / `[T]` 对应 [`./language-reference.md`](./language-reference.md) §4 类型表。

## 0.1 内置官方包

以下包编译进编译器与 VM，`import` 即用，**不需要 `wang.toml` 依赖**，解释器 / native AOT / Wasm / `.wanglib` 共用同一份 Wang 源码：

| 包 | 导入 | 说明 | 文档 |
|---|---|---|---|
| datetime | `import datetime;` | Joda-Time 风格不可变日期时间、格式化、ISO-8601、Duration | [`datetime.md`](./datetime.md) |
| cron | `import cron;` | 五字段 cron 解析、匹配、`next_after` / `next_matches` | [`cron.md`](./cron.md) |
| cli | `import cli;` | ANSI/真彩色、表格、进度条、Spinner、光标与超链接 | [`cli.md`](./cli.md) |
| stopwatch | `import stopwatch;` | 单调毫秒秒表、链式 start/stop/reset/restart、lap、秒与浮点秒 | [`stopwatch.md`](./stopwatch.md) |
| fs | `import fs;` | 沙箱化跨平台文件系统：读写、流式、元数据、目录遍历、原子写、能力令牌 | [`fs.md`](./fs.md) |
| os | `import os;` | 环境变量、参数、cwd、时钟、locale、stdio 桥接、平台名 | [`os.md`](./os.md) |

内置包源码位于 `crates/wang-core/stdlib/`，注册表为 `crates/wang-core/src/builtin_packages.rs`。外部 Git 库与内置包是两条不同通道：常用基础能力进标准库，可选生态进 `libraries/` 独立仓库。

## 1. 全局函数（无命名空间前缀）

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `panic` | `msg: string` | `void` | 直接抛出运行时错误 | 用于不可恢复状态 |
| `assert` | `cond: bool` | `void` | 条件为假时报 `assertion failed` | 测试 / 前置条件 |
| `assert_eq` | `a`, `b` | `void` | 两值不等时报 `assertion failed: \`<a>\` != \`<b>\`` | 两侧类型需可比较 |
| `assert_ne` | `a`, `b` | `void` | 两值相等时报 `assertion failed: \`<a>\` == \`<b>\`` | 两侧类型需可比较 |
| `parse_i32` | `s: string` | `int32` | 解析为 32 位有符号整数 | 失败报错 `cannot parse ... as int32`；无 `str.` 前缀 |
| `parse_i64` | `s: string` | `int64` | 解析为 64 位有符号整数 | 失败报错 `cannot parse ... as int64` |
| `parse_f64` | `s: string` | `float64` | 解析为浮点 | 失败报错 `cannot parse ... as float64` |
| `to_string` | `v` | `string` | 把任意值按显示形式转字符串 | 等价调用值的 `display` |

测试框架：`@test` + `wang test`，支持 `-j` 并行与 `@skip`；断言用 `assert` / `assert_eq` / `assert_ne` / `panic`。mock 当前有两层：`mock.set/get/has/clear` 按名称替换显式读取的测试值；接口替身用“接口 + 假类”（`examples/mock.wang`）。自动 mock 生成器仍未实现。

| 函数 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `mock.set` | `name: string, value` | `void` | 写入当前测试 VM 的 mock 值 |
| `mock.get` | `name: string` | `string` | 读取字符串值；未注册/类型不符报错 |
| `mock.get_i64` | `name: string` | `int64` | 读取整数值 |
| `mock.get_bool` | `name: string` | `bool` | 读取布尔值 |
| `mock.has` | `name: string` | `bool` | 判断是否注册 |
| `mock.clear` | 无 | `void` | 清空当前 VM 的 mock 表 |

## 2. `io` 输入输出

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `io.print` | `v` | `void` | 输出到标准输出，**不换行** | |
| `io.println` | `v` | `void` | 输出到标准输出，末尾换行 | |
| `io.eprintln` | `v` | `void` | 输出到标准错误，末尾换行 | |
| `io.flush` | — | `void` | 刷新输出缓冲 | |
| `io.read_line` | — | `string` | 读取一行；EOF 返回空串 | |

## 3. `fs` 文件系统（仅 native）

> 新代码请用内置包 `import fs;`（见 [`fs.md`](./fs.md)）：带沙箱根、能力令牌、错误分类与流式读写。下表是早期底层 builtin，行为保持不变，未做沙箱约束。

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `fs.read_to_string` | `path: string` | `string` | 整文件读为字符串 | wasm 不可用 |
| `fs.write_string` | `path: string`, `text: string` | `void` | 写字符串到文件 | wasm 不可用 |
| `fs.exists` | `path: string` | `bool` | 路径是否存在 | wasm 不可用 |
| `fs.remove` | `path: string` | `void` | 删除文件；目录递归删除 | wasm 不可用 |
| `fs.create_dir_all` | `path: string` | `void` | 递归创建目录 | wasm 不可用 |
| `fs.list_dir` | `path: string` | `[string]` | 目录条目文件名，已排序 | wasm 不可用 |
| `fs.cwd` | — | `string` | 当前工作目录 | wasm 不可用 |
| `fs.canonicalize` | `path: string` | `string` | 规范化绝对路径 | wasm 不可用 |

## 4. `os` 运行环境

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `os.getenv` | `key: string` | `string` | 读环境变量；未设置返回空串 | |
| `os.args` | — | `[string]` | 命令行参数 | 与 `fn main(args: [string])` 同源 |
| `os.platform` | — | `string` | 操作系统标识（`std::env::consts::OS`） | 如 `windows` / `linux` / `macos` |

## 5. `json`

### 5.1 自由函数

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `json.parse` | `text: string` | `json` | 解析 JSON 文本 | 非法 JSON 报 `invalid json: ...` |
| `json.stringify` | `j: json` | `string` | 压缩序列化为字符串 | |
| `json.pretty` | `j: json` | `string` | 带缩进序列化 | |
| `json.object` | — | `json` | 新建空对象 | |
| `json.array` | — | `json` | 新建空数组 | |
| `json.null` | — | `json` | JSON null 值 | |
| `json.from_i64` | `n: int64` | `json` | 整数包装为 JSON 值 | |
| `json.from_f64` | `n: float64` | `json` | 浮点包装为 JSON 值 | |
| `json.from_bool` | `b: bool` | `json` | 布尔包装为 JSON 值 | |
| `json.from_string` | `s: string` | `json` | 字符串包装为 JSON 值 | |
| `json.as_i64` | `j: json` | `int64` | 取整数；浮点截断，字符串尝试解析 | 非数字报错 |
| `json.as_f64` | `j: json` | `float64` | 取浮点；字符串尝试解析 | 非数字报错 |
| `json.as_bool` | `j: json` | `bool` | 取布尔；整数按非零转换 | 非布尔报错 |
| `json.as_string` | `j: json` | `string` | 取字符串；null 为空串，其他按文本形式 | |
| `json.get` | `j: json`, `path: string` | `json` | 按路径取值，缺失返回 null | 路径支持 `.key` 与 `[idx]` |
| `json.has` | `j: json`, `path: string` | `bool` | 路径是否存在 | |
| `json.set` | `j: json`, `path: string`, `value: json` | `void` | 按路径写值；沿途自动补对象/数组 | |
| `json.push` | `j: json`, `value: json` | `void` | 追加到数组 | 非数组报 `json.push requires an array` |
| `json.put` | `j: json`, `key: string`, `value: json` | `void` | 写入对象键值 | 非对象报 `json.put requires an object` |
| `json.remove` | `j: json`, `path: string` | `void` | 按路径删除 | 根值不可删除 |
| `json.len` | `j: json` | `int64` | 数组长度 / 对象键数 / 字符串字符数 | 其他类型返回 0 |
| `json.keys` | `j: json` | `[string]` | 对象键名；数组返回下标字符串 | |
| `json.type` | `j: json` | `string` | 类型名：`null` `bool` `int` `float` `string` `array` `object` | |

### 5.2 json 值方法

与自由函数等价的链式调用形式。

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `stringify` | — | `string` | 同 `json.stringify` |
| `pretty` | — | `string` | 同 `json.pretty` |
| `get` | `path: string` | `json` | 同 `json.get` |
| `has` | `path: string` | `bool` | 同 `json.has` |
| `set` | `path: string`, `value: json` | `void` | 同 `json.set` |
| `push` | `value: json` | `void` | 同 `json.push` |
| `put` | `key: string`, `value: json` | `void` | 同 `json.put` |
| `remove` | `path: string` | `void` | 同 `json.remove` |
| `type_name` | — | `string` | 同 `json.type` |
| `as_string` | — | `string` | 同 `json.as_string` |
| `as_i64` | — | `int64` | 同 `json.as_i64` |
| `as_f64` | — | `float64` | 同 `json.as_f64` |
| `as_bool` | — | `bool` | 同 `json.as_bool` |
| `len` | — | `int64` | 同 `json.len` |
| `keys` | — | `[string]` | 同 `json.keys` |

## 6. `yaml`

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `yaml.parse` | `text: string` | `json` | 解析 YAML；内部先转 serde_yaml 再转 JSON 值 | 非法 YAML 报 `invalid yaml: ...` |
| `yaml.stringify` | `j: json` | `string` | 把 JSON 值序列化为 YAML 文本 | |

## 7. `math`

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `math.pi` | — | `float64` | 圆周率常量 | 无参 |
| `math.abs` | `x: float64` | `float64` | 浮点绝对值 | |
| `math.iabs` | `x: int64` | `int64` | 整数绝对值（wrapping abs） | |
| `math.min` | `a`, `b: float64` | `float64` | 浮点较小值 | |
| `math.max` | `a`, `b: float64` | `float64` | 浮点较大值 | |
| `math.imin` | `a`, `b: int64` | `int64` | 整数较小值 | |
| `math.imax` | `a`, `b: int64` | `int64` | 整数较大值 | |
| `math.floor` | `x: float64` | `float64` | 向下取整 | |
| `math.ceil` | `x: float64` | `float64` | 向上取整 | |
| `math.round` | `x: float64` | `float64` | 四舍五入 | |
| `math.sqrt` | `x: float64` | `float64` | 平方根 | |
| `math.pow` | `a`, `b: float64` | `float64` | `a` 的 `b` 次幂 | |
| `math.exp` | `x: float64` | `float64` | 自然指数 e^x | |
| `math.log` | `x: float64` | `float64` | 自然对数 ln(x) | |
| `math.sin` | `x: float64` | `float64` | 正弦 | |
| `math.cos` | `x: float64` | `float64` | 余弦 | |
| `math.tan` | `x: float64` | `float64` | 正切 | |
| `math.atan2` | `y`, `x: float64` | `float64` | 二象限反正切 | |
| `math.random` | — | `float64` | `[0,1)` 随机浮点 | 与 `random.float` 同源 |

## 8. `time` 与 `random`

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `time.now_ms` | — | `int64` | 当前毫秒时间戳 | |
| `time.sleep_ms` | `ms: int32` | `void` | 阻塞睡眠；负值按 0 处理 | native 真睡眠；wasm32 只作协作让出点，不保证时长 |
| `random.int` | `min`, `max: int32` | `int64` | `[min, max)` 随机整数；`max <= min` 返回 `min` | |
| `random.float` | — | `float64` | `[0,1)` 随机浮点 | |

### 8.1 `thread` 线程探测

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `thread.id` | — | `int64` | 当前逻辑线程 id | native 进程内唯一；wasm32 恒为 `0` |
| `thread.available_parallelism` | — | `int64` | 可用并行度 | native 取系统值，取不到返回 `1`；wasm32 恒为 `1` |
| `thread.yield_now` | — | `void` | 让出当前线程 | native 调用 OS yield；wasm32 排空 `wang func` 队列 |

`thread.*` 在 native 解释器、`build-cpp` AOT 与 Cranelift `build-bin`（Windows x64）可用；`thread.spawn` 走 Win32 `CreateThread`，堆分配带临界区，跨线程安全。

### 8.2 `channel`、`task`、`cancel`

这些是语言内置的并发原语，不是外部包；解释器、native 协程池与 wasm 单线程运行时共用同一 API。

| 函数 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `channel.create` / `channel.buffered` | `capacity: int32` | `Channel<T>` | 有界通道，容量至少 1 |
| `channel.unlimited` | — | `Channel<T>` | 容量 1,000,000 的通道 |
| `channel.rendezvous` | — | `Channel<T>` | 当前按容量 1 实现 |
| `channel.select` | `[Channel<T>]` | `int32` | 返回首个就绪下标；不消费值 |
| `task.launch` | `fn`, `args...` | `Task` | 启动任务 |
| `task.launch_with` | `CancellationToken`, `fn`, `args...` | `Task` | 绑定令牌启动 |
| `task.cancel` | `Task` | `bool` | 请求取消 |
| `task.join` | `Task` | `bool` | 等待结束；正常完成 `true` |
| `task.is_done` / `task.is_cancelled` | `Task` | `bool` | 状态查询 |
| `cancel.token` / `cancellation.token` | — | `CancellationToken` | 创建令牌 |
| `cancel.cancel` / `cancellation.cancel` | `CancellationToken` | `void` | 取消令牌 |
| `cancel.is_cancelled` / `cancellation.is_cancelled` | `CancellationToken` | `bool` | 查询令牌 |

`Channel<T>` 方法：`send/sendBlocking`、`trySend`、`receive/recv`、`tryReceive/tryRecv`、`receiveOr`、`close`、`isClosed/isClosedForSend/isClosedForReceive`、`len/size`、`capacity`。`Task` 方法：`cancel`、`join/await`、`isDone`、`isCompleted`、`isCancelled`。`CancellationToken` 方法：`cancel`、`isCancelled`、`throwIfCancelled`。

```wang
fn worker(ch: Channel<int>) {
    ch.send(41);
}

fn main() {
    let ch: Channel<int> = channel.create(1);
    let task: Task = task.launch(worker, ch);
    io.println("{ch.receive()} {task.join()}");
}
```

边界：负载只支持标量、字符串、数组和 `Channel` / `Task` / `CancellationToken` 句柄；取消是协作式的，循环体需要语句级检查点；wasm 上 `receive` / `join` 不能真正阻塞，无法推进时报错而不是卡死页面。详见 [`language-reference.md` §12.1](./language-reference.md#121-channeltask-与协作取消-implemented解释器--wasm)。

## 9. `net` 网络（仅 native）

句柄（handle）为整数标识；`net.close` 释放句柄。wasm 运行时整组不可用。
AOT 分两条通道：`build-cpp` 全平台可用；Cranelift `build-bin` 目前只在 Windows x64 有 winsock2 实现，交叉到其它平台时这些函数在运行期返回 `net: sockets are not wired for this target yet`（详见 `docs/cross-compilation.md` 7.4）。

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `net.tcp_listen` | `addr: string` | `int64` | 监听 TCP 地址，返回服务端句柄 | AOT 可用 |
| `net.tcp_accept` | `server: int64` | `int64` | 接受连接，返回客户端句柄 | 阻塞；AOT 可用 |
| `net.tcp_connect` | `addr: string` | `int64` | 主动连接 TCP 地址，返回句柄 | AOT 可用 |
| `net.tcp_send` | `handle: int64`, `data: string` | `int32` | 发送字符串，返回字节数 | AOT 可用 |
| `net.tcp_send_hex` | `handle: int64`, `hex: string` | `int32` | 发送十六进制表示的原始字节；用于二进制协议（Postgres/MySQL/Kafka） | AOT 可用 |
| `net.tcp_recv` | `handle: int64`, `max: int32` | `string` | 接收最多 `max` 字节（非 UTF-8 会被替换） | AOT 可用 |
| `net.tcp_recv_hex` | `handle: int64`, `max: int32` | `string` | 接收最多 `max` 字节并返回小写十六进制，字节精确保留 | AOT 可用 |
| `net.udp_bind` | `addr: string` | `int64` | 绑定 UDP 地址，返回句柄 | AOT 可用 |
| `net.udp_send` | `handle: int64`, `addr: string`, `data: string` | `int32` | 向指定地址发送 UDP 数据 | AOT 可用 |
| `net.udp_recv` | `handle: int64`, `max: int32` | `string` | 接收 UDP 数据报 | AOT 可用 |
| `net.set_timeout` | `handle: int64`, `ms: int32` | `void` | 为句柄设置超时（毫秒） | AOT 可用 |
| `net.local_addr` | `handle: int64` | `string` | 本地地址 | AOT 可用 |
| `net.peer_addr` | `handle: int64` | `string` | 对端地址 | AOT 可用 |
| `net.close` | `handle: int64` | `void` | 关闭句柄 | AOT 可用 |

## 10. `ws` WebSocket（仅 native）

基于 tungstenite；`ws://` 与 `wss://`（rustls + webpki roots）均可用；wasm 运行时不可用。

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `ws.listen` | `addr: string` | `int64` | 监听 WebSocket 地址，返回监听句柄 | 服务端；AOT 可用 |
| `ws.accept` | `listener: int64` | `int64` | 接受连接并完成握手，返回客户端句柄 | 阻塞；AOT 可用 |
| `ws.connect` | `url: string` | `int64` | 连接 WebSocket 地址，返回句柄 | 支持 `ws://` / `wss://`；AOT 仅 `ws://` |
| `ws.send` | `handle: int64`, `data: string` | `void` | 发送文本帧 | AOT 可用 |
| `ws.recv` | `handle: int64` | `string` | 接收文本帧 | 阻塞；AOT 可用 |
| `ws.close` | `handle: int64` | `void` | 关闭连接或监听器 | 同 `net.close` 分派 |

## 11. `reflect` 反射

目标名约定：类型用类型名（`Player`）；方法用 `Class.method`（`Player.heal`）。

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `reflect.type_of` | `value` | `string` | 值的运行时类型名 | |
| `reflect.kind` | `target: string` | `string` | 目标种类：`type` / `method` 等 | |
| `reflect.fields` | `target: string` | `[string]` | 类型字段名数组 | |
| `reflect.field_type` | `target: string`, `field: string` | `string` | 指定字段的类型名 | |
| `reflect.annotations` | `target: string` | `[string]` | 目标挂的注解名数组 | |
| `reflect.has` | `target: string`, `anno: string` | `bool` | 是否存在某注解 | |
| `reflect.get` | `target: string`, `anno: string`, `key: string` | `string` | 取注解命名参数值；位置参数以 `"0"` `"1"` 为键 | |
| `reflect.field_annotations` | `target: string`, `field: string` | `[string]` | 字段级注解名数组 | 源码补充，见 `examples/class.wang` |
| `reflect.field_get` | `target: string`, `field: string`, `anno: string`, `key: string` | `string` | 取字段注解参数值 | 源码补充 |
| `reflect.new` | `target: string` | 对象 | 按类型名创建实例，字段取零值（int 0 / float 0.0 / bool false / string "" / 容器空 / 其他 nil） | AOT 可用；同名字段类型取首个匹配 |
| `reflect.field_set` | `obj`, `field: string`, `value` | `bool` | 按字段名写值；字段不存在返回 `false`，不抛错 | AOT 可用 |

## 12. 容器构造函数

| 函数 | 返回 | 说明 |
|---|---|---|
| `list.new()` | `List<T>` | 新建空列表 |
| `map.new()` | `Map<K, V>` | 新建空映射 |
| `set.new()` | `Set<T>` | 新建空集合 |
| `queue.new()` | `Queue<T>` | 新建空队列 |

### 12.1 `List<T>` 方法

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `len` | — | `int64` | 元素个数 |
| `push` | `v` | `void` | 尾部追加 |
| `pop` | — | `T` | 弹出尾部元素；空列表报错 |
| `get` | `index: int32` | `T` | 按下标读取；越界报错 |
| `set` | `index: int32`, `v` | `void` | 按下标覆盖；越界报错 |
| `insert` | `index: int32`, `v` | `void` | 在下标处插入；越界报错 |
| `remove` | `index: int32` | `T` | 按下标删除并返回；越界报错 |
| `clear` | — | `void` | 清空 |
| `contains` | `v` | `bool` | 是否包含相等元素 |
| `join` | `sep: string` | `string` | 用分隔符拼接各元素显示形式 | 检查器当前仅对 `List<string>` 放行；运行时支持任意元素 display 拼接 |
| `where` | `fn(T) -> bool` | 同容器 `T` | 过滤；谓词必须是命名函数引用 |
| `map` | `fn(T) -> R` | 同容器 `R` | 逐元素映射 |
| `any` / `all` | `fn(T) -> bool` | `bool` | 是否存在 / 是否全部满足 |
| `count` | 无 / `fn(T) -> bool` | `int32` | 长度或匹配数 |
| `first` | 无 / `fn(T) -> bool` | `T` | 首个元素 / 首个匹配；空或未命中报错 |

### 12.2 `Map<K, V>` 方法

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `len` | — | `int64` | 键值对数 |
| `set` | `k`, `v` | `void` | 写入键值；存在则覆盖 |
| `get` | `k` | `V` | 取值；键缺失报错 |
| `get_or` | `k`, `fallback` | `V` | 取值；缺失返回 `fallback` |
| `has` | `k` | `bool` | 键是否存在 |
| `remove` | `k` | `V` | 删除并返回值；键缺失报错 |
| `clear` | — | `void` | 清空 |
| `keys` | — | `[K]` | 键数组 |
| `values` | — | `[V]` | 值数组 |

### 12.3 `Set<T>` 方法

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `len` | — | `int64` | 元素个数 |
| `add` | `v` | `bool` | 加入元素；已存在返回 `false` |
| `has` | `v` | `bool` | 是否包含 |
| `remove` | `v` | `bool` | 删除元素；不存在返回 `false` |
| `clear` | — | `void` | 清空 |
| `values` | — | `[T]` | 元素数组 |

### 12.4 `Queue<T>` 方法

| 方法 | 参数 | 返回 | 说明 | 别名 |
|---|---|---|---|---|
| `len` | — | `int64` | 元素个数 | |
| `push` | `v` | `void` | 队尾入队 | `enqueue` 同义 |
| `pop` | — | `T` | 队首出队；空队列报错 | `dequeue` 同义 |
| `peek` | — | `T` | 查看队首；空队列报错 | |
| `clear` | — | `void` | 清空 | |

### 12.5 `string` 方法

| 方法 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `len` | — | `int64` | 字符数（按 Unicode 字符计） |
| `contains` | `needle: string` | `bool` | 是否包含子串 |
| `starts_with` | `needle: string` | `bool` | 是否前缀匹配 |
| `ends_with` | `needle: string` | `bool` | 是否后缀匹配 |
| `substr` | `start: int32`, `len: int32` | `string` | 按字符下标截取；负数 / 越界报错 |
| `split` | `sep: string` | `[string]` | 分隔为数组；空串按逐字符拆分 |
| `trim` | — | `string` | 去除首尾空白 |
| `to_upper` | — | `string` | 转大写 |
| `to_lower` | — | `string` | 转小写 |
| `to_int` | — | `int32` | 解析为 int32（同 `parse_i32`） |
| `to_i64` | — | `int64` | 解析为 int64 |
| `to_f64` | — | `float64` | 解析为 float64 |
| `replace` | `from: string`, `to: string` | `string` | 替换全部匹配 |
| `index_of` | `needle: string` | `int64` | 子串首个字符下标；未找到返回 `-1` |

## 13. 组合示例

### 13.1 加载 JSON 配置并回写

```wang
fn main() {
    let text = r#"{"name": "wang", "stars": 5, "tags": ["dev", "game"]}"#;
    let cfg = json.parse(text);

    io.println("name={json.as_string(json.get(cfg, "name"))}");
    io.println("stars={json.as_i64(json.get(cfg, "stars"))}");

    json.put(cfg, "version", json.from_string("0.1.0"));
    json.set(cfg, "stars", json.from_i64(6));

    io.println(json.pretty(cfg));
}
```

### 13.2 读取 YAML 配置并转 JSON 处理

```wang
fn main() {
    let doc = yaml.parse("engine: wang\nhot: true\nratio: 1.5\n");
    io.println("engine={json.as_string(json.get(doc, "engine"))}");
    io.println("ratio={json.as_f64(json.get(doc, "ratio"))}");

    let out = json.object();
    json.put(out, "engine", json.from_string("wang"));
    io.println(yaml.stringify(out));
}
```

### 13.3 TCP echo 服务端骨架（仅 native 构建）

> 依赖 `net.tcp_*`，WebAssembly 运行时不可用。下面骨架只做连接级回显，按接受顺序串行处理；`go` 协程已 `[implemented]`（基础，见 [`./language-reference.md`](./language-reference.md) §12），可后续改为每连接一个 `go` 启动流，但当前骨架未使用。

```wang
fn main() {
    var server: int64 = net.tcp_listen("127.0.0.1:9000");
    io.println("listening on 127.0.0.1:9000");

    var count: int32 = 0;
    while count < 2 {
        var client: int64 = net.tcp_accept(server);
        var data: string = net.tcp_recv(client, 1024);
        net.tcp_send(client, "echo: " + data);
        net.close(client);
        count += 1;
    }

    net.close(server);
}
```

编译检查（不启动监听）：

```text
wang check echo.wang
```

### 13.4 WebSocket 双进程回显（仅 native 构建）

服务端 `examples/ws_echo.wang`：

```wang
fn main() {
    let listener = ws.listen("127.0.0.1:18765");
    io.println("ws server listening");
    let client = ws.accept(listener);
    let message = ws.recv(client);
    io.println("recv={message}");
    ws.send(client, "echo:{message}");
    ws.close(client);
    ws.close(listener);
}
```

客户端 `examples/ws_client.wang`：

```wang
fn main() {
    let client = ws.connect("ws://127.0.0.1:18765");
    ws.send(client, "hello");
    io.println("reply={ws.recv(client)}");
    ws.close(client);
}
```

先启动服务端，再运行客户端；实测客户端输出 `reply=echo:hello`，服务端输出 `recv=hello`。公网 TLS 把 URL 换成 `wss://...` 即可，证书根由 webpki roots 校验；已用 `wss://ws.postman-echo.com/raw` 实测 `wss-ping` 回显。

## 14. `gc` 内存回收

引用计数即时回收无环垃圾；循环引用由 trial-deletion 收集器清扫。收集器只处理容器/对象槽位，不扫描栈，不做 STW 全堆标记。

| 函数 | 参数 | 返回 | 说明 | 备注 |
|---|---|---|---|---|
| `gc.collect` | — | `int64` | 同步执行一次循环回收，返回被清空的堆槽位数 | 每 4096 次容器/对象分配也会自动触发一次 |

```wang
class Node {
    children: List<Node>,
}

fn main() {
    let kept = new Node { children: list.new() };
    kept.children.push(kept);
    io.println("reachable collected={gc.collect()}"); // 0

    {
        let a = new Node { children: list.new() };
        a.children.push(a);
    }
    io.println("cycle collected={gc.collect()}"); // 2：Node 与内部 List 各计一个槽位
    io.println("kept children={kept.children.len()}"); // 1
}
```

实测 `wang run examples/gc.wang` 输出：

```text
reachable collected=0
cycle collected=2
kept children=1
```

边界：收集器不移动对象，不压缩堆；显式调用是同步的，大堆上单次耗时随存活槽位数增长。追求更低延迟时优先减少循环引用，或把 `gc.collect()` 放在加载/切场景等安全点。
## 15. `uuid`

| 函数 | 参数 | 返回 | 说明 | AOT |
|---|---|---|---|---|
| `uuid.new` | — | `string` | RFC 4122 UUID v4（随机） | 支持 |
| `uuid.v7` | — | `string` | 时间有序 UUID v7 | 支持 |

```wang
fn main() {
    io.println(uuid.new());
    io.println(uuid.v7());
}
```

> 随机源说明：解释器使用 VM 的进程内 `random_u64()`，AOT 使用 `std::mt19937_64`；两者都**不是 CSPRNG**，不要用于密钥、令牌或安全敏感标识。CSPRNG 接入前，安全场景请用 `crypto` 提供的哈希/HMAC 另行构造。

## 16. `crypto` 密码学基础

仅覆盖可组合的基础原语，不替代专用密码库；密码哈希（Argon2/bcrypt）仍为规划项。

| 函数 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `crypto.sha1(text)` | `string` | `string` | SHA-1 小写十六进制；仅用于 MySQL 等遗留协议，不要用于新密码存储 |
| `crypto.sha1_hex(hex)` | `string` | `string` | 输入十六进制原始字节，输出 SHA-1 十六进制；二进制协议用 |
| `crypto.sha256_hex(hex)` | `string` | `string` | 输入十六进制原始字节，输出 SHA-256 十六进制 |
| `crypto.hmac_sha256_hex(key_hex, msg_hex)` | `string, string` | `string` | 原始字节的 HMAC-SHA-256，输入输出均为十六进制 |
| `crypto.pbkdf2_sha256_hex(password_hex, salt_hex, iterations)` | `string, string, int64` | `string` | 原始字节的 PBKDF2-HMAC-SHA-256；SCRAM/MySQL 认证用 |
| `crypto.sha256(text)` | `string` | `string` | SHA-256 小写十六进制 |
| `crypto.sha512(text)` | `string` | `string` | SHA-512 小写十六进制 |
| `crypto.hmac_sha256(key, text)` | `string, string` | `string` | HMAC-SHA-256 小写十六进制 |
| `crypto.pbkdf2_sha256(password, salt, iterations)` | `string, string, int64` | `string` | PBKDF2-HMAC-SHA-256，输出小写十六进制；`iterations` 必须 ≥ 1 |
| `crypto.base64_encode(text)` | `string` | `string` | 标准 Base64 |
| `crypto.base64_decode(text)` | `string` | `string` | 解码为 UTF-8 字符串；非法 UTF-8 以替换字符呈现 |
| `crypto.hex_encode(text)` | `string` | `string` | UTF-8 字节转小写十六进制 |
| `crypto.hex_decode(text)` | `string` | `string` | 十六进制转 UTF-8 字符串 |

```wang
fn main() {
    io.println(crypto.sha256("abc"));
    io.println(crypto.base64_encode("wang"));
    io.println(crypto.hmac_sha256("key", "data"));
    io.println(crypto.pbkdf2_sha256("password", "salt", 100000));
}
```

AOT 已内置 SHA-256/512、HMAC-SHA-256、PBKDF2-HMAC-SHA-256、Base64、Hex 的 C++ 实现；`wang build-cpp` 可生成原生二进制。实现位于 `wang2cpp_runtime.hpp`，不依赖外部 crypto 库。PBKDF2 用于口令派生；Argon2/bcrypt 适配仍为 `[planned]`，需要额外实现或绑定。

## 17. `compress` 压缩

二进制结果统一用 Base64 字符串承载，避免语言层引入未定义的 `bytes` 类型；解压返回 UTF-8 字符串（非法字节以替换字符呈现）。

| 函数 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `compress.gzip_base64(text)` | `string` | `string` | gzip 压缩后 Base64 |
| `compress.gunzip_base64(text)` | `string` | `string` | Base64 gzip 解压 |
| `compress.zlib_base64(text)` | `string` | `string` | zlib 压缩后 Base64 |
| `compress.unzlib_base64(text)` | `string` | `string` | Base64 zlib 解压 |

```wang
fn main() {
    let packed = compress.gzip_base64("hello wang");
    io.println(compress.gunzip_base64(packed));
}
```

AOT 已支持 `compress.*` 的 gzip/zlib 往返（stored DEFLATE；不解析外部压缩块）。

## 18. `http` 客户端与服务端

native 与 AOT 可用；Wasm 显式不支持。返回 `json` 对象：

```json
{"status": 200, "headers": {"content-type": "text/plain"}, "body": "..."}
```

| 函数 | 参数 | 返回 | 说明 |
|---|---|---|---|
| `http.get(url)` | `string` | `json` | HTTP/HTTPS GET；跟随重定向；非 2xx 也返回 status/body |
| `http.post(url, body)` | `string, string` | `json` | `content-type: text/plain; charset=utf-8` |
| `http.serve(port, handler)` | `int32, string` | `void` | 阻塞式 HTTP/1.1 服务端；每个请求调用 `handler(raw_request) -> string` |
| `http.method(request)` | `string` | `string` | 请求行方法，如 `GET` |
| `http.path(request)` | `string` | `string` | 请求路径，去掉 query |
| `http.query(request)` | `string` | `string` | 原始 query 串，不含 `?` |
| `http.header(request, name)` | `string, string` | `string` | 大小写不敏感读取请求头；缺失返回空串 |
| `http.response(status, content_type, body)` | `int64, string, string` | `string` | 构造完整 HTTP/1.1 响应，自动写 `Content-Length` |

```wang
fn main() {
    let r = http.get("https://example.com/");
    io.println("status={json.as_i64(json.get(r, "status"))}");
    io.println(json.as_string(json.get(r, "body")));
}
```

`http.serve` 是阻塞式 HTTP/1.1 最小服务端：handler 收到原始请求文本（含请求行、头、正文），返回完整 HTTP 响应文本；返回非 `HTTP/` 开头的内容会自动包成 200 文本响应。`http.method/path/query/header/response` 提供基础路由与响应构造；没有路由表、中间件、连接池、超时、streaming 或 HTTP/2。`examples/http_router.wang` 是按路径分发的示例。

```wang
fn handle(request: string) -> string {
    if http.path(request) == "/health" {
        return http.response(200, "text/plain", "ok");
    }
    return http.response(404, "text/plain", "not found");
}

fn main() {
    http.serve(8080, "handle");
}
```

边界：客户端 GET/POST 在 native 解释器可用；AOT 支持 `http://` 的 GET/POST、`http.serve` 与路由 helper（端口必须为整数字面量，handler 必须同程序声明；TLS/`https://` 仍拒绝）；Wasm 返回不可用诊断。TLS 使用 rustls + webpki roots。
