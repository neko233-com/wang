# Wasm 目标与浏览器加载（可选能力）

打包器按路径组件计算模块键。即使在 Unix 宿主解析 Windows 格式的模块清单，也会移除扩展前缀和盘符，使用正斜杠相对键；根外依赖只保留文件名。

> 状态口径：Wasm 在本仓库是**可选 / 实验性目标**，不是主推交付路径；本轮不维护
> 兼容性与体积优化。下列记录反映 2026-12-06 Node 实测过的产物形态，后续改动以
> 解释器 / native AOT 为准。`[planned]` 的部分是目标设计，不得当作已有能力。
> 嵌入 API 见 [`./embedding.md`](./embedding.md)；原生 AOT 见 [`./aot.md`](./aot.md)；规格归属 `openspec/specs/wasm-target/spec.md`（规划路径）。

## 1. 现状 [experimental：可选，本轮不维护]（截至 2026-12-06 22:10 构建实测）

探测命令：

```powershell
.\target\debug\wang.exe build examples\hello.wang --target wasm -o <dir>
```

实测输出：

```text
wang wasm: wrote <dir> (bundle: 1 module(s), runtime: 1141 KB)
wang wasm: serve it with `python -m http.server -d <dir>` and open http://localhost:8000
```

退出码 0，产物目录三件套：

| 产物 | 用途 |
|---|---|
| `index.html` | 页面加载入口：实例化 wasm、加载 `bundle.json` 与 `wang_wasm.wasm`，提供控制台/输出挂载点 |
| `wang_wasm.wasm` | 编译后的解释器运行时（路线 ①，解释器 + checker + loader + builtins 整体编入 wasm32），当前内嵌运行时约 1142 KB |
| `bundle.json` | 模块集清单：`{"format": "wang-bundle/1", "entry": "<入口模块>", "files": [{"name": "...", "source": "..."}]}`，描述本次打包的全部 Wang 源码 |

### 1.1 `wang-wasm` C ABI 导出

`crates/wang-wasm/src/lib.rs`（`crate-type = ["cdylib", "rlib"]`，依赖 `wang-core` / `serde` / `serde_json`）导出下列 C ABI；内部 `WasmHost` 经 wasm import `wang_host_print` / `wang_host_now_ms` 回调宿主，VM 为 `thread_local` 单例，入口走 `driver::build_sources` 内存源码表：

| 导出函数 | 职责 |
|---|---|
| `wang_alloc(len: usize) -> *mut u8` | 在线性内存中分配字节段，供宿主写入源码/JSON |
| `wang_free(ptr, len)` | 释放 `wang_alloc` 分配的段 |
| `wang_run(ptr: *const u8, len: usize) -> i32` | 接收 UTF-8 源码字节段，检查并运行，返回退出码（诊断经回调输出） |
| `wang_run_bundle(ptr: *const u8, len: usize) -> i32` | 接收 bundle JSON 字节段，按多文件工程运行 |
| `wang_abi_version() -> u32` | ABI 版本号，当前为 1 |
| `wang_fs_len(path_ptr, path_len) -> usize` | 查询 wasm 内存中虚拟文件系统里生成文件的字节数 |
| `wang_fs_take(path_ptr, path_len, dst, dst_len) -> usize` | 把生成文件拷进宿主缓冲区，返回实际字节数；每个文件只能取一次 |

### 1.2 仍属 `[planned]` 的部分

- 稳定的公共 JS 封装层（`WangRuntime.init/run/call`）与值映射双向桥接；页面内已有一次性加载/运行脚本，但不是版本化 API；
- 多目标优化（体积裁剪、未引用元数据剔除、分包加载）；
- 单函数调用 `wang_call` 与编译/运行分离的句柄复用 `wang_compile`。

## 2. 两条编译路线与取舍

| 路线 | 做法 | 优点 | 代价 | 状态 |
|---|---|---|---|---|
| ① 解释器编入 wasm32 | 把 `wang-core` 解释器整体编译为 `wasm32-unknown-unknown`，浏览器内加载脚本源码并解释执行 | 复用已实现的解释器语义；脚本可在浏览器内动态加载、热更友好；与 native 解释器共享同一份检查/执行代码 | Wasm 体积偏大；执行速度受解释层限制；重型计算不适合 | **首期落地路线（已出产物）** |
| ② wang2cpp → emscripten | 走 AOT 路线生成 C++，再经 emscripten 编成 wasm | 执行性能接近原生；去除解释层后单脚本体积可控 | 构建链复杂；失去浏览器内动态装载脚本的能力；调通周期长 | AOT 稳定后的后续路线，未开工 |

两条路线共享同一套 Wang 语义规格，不在 Wasm 侧另定义行为。

## 3. 产物结构与浏览器加载

`wang build --target wasm examples\hello.wang -o dist` 产物：

```text
dist/
├── index.html        # 页面入口：实例化 wasm、读取 bundle.json、输出挂载
├── wang_wasm.wasm    # 内嵌解释器运行时
└── bundle.json       # 模块集清单（format / entry / files）
```

本地预览：不能直接 `file://` 加载 wasm，需起静态 HTTP 服务（CLI 输出已给出提示）：

```powershell
python -m http.server -d <dir>
# 浏览器打开 http://localhost:8000
```

### 3.1 JS 侧 API [planned]

> crate 侧已有 C ABI（指针 + 长度 + i32 退出码，见 1.1）；下列 `WangRuntime` JS 封装层尚未稳定化。

```javascript
// 初始化运行时（异步，等待 wasm 实例化）
const rt = await WangRuntime.init({ args: [] });

// 直接运行脚本源码，返回退出码；print/eprint 输出经回调或缓冲取出
const code = rt.run('fn main() { Io.Println("hello wang") }');

// 调用脚本中的单函数，参数与返回值经 JSON 传递
const result = rt.call('score', [10, 20]);
```

| JS API | 职责 | 状态 |
|---|---|---|
| `WangRuntime.init(options)` | 实例化 wasm，注入启动参数、环境变量表与输出回调 | `[planned]` |
| `rt.run(source: string) -> number` | 检查并运行脚本源码，返回 i32 退出码 | 底层 C ABI 已有，JS 封装 `[planned]` |
| `rt.call(fn: string, args: Array) -> any` | 调用已加载工程中的函数，参数序列化为 JSON 传入，返回值反序列化 | `[planned]` |
| `rt.takeOutput() -> { out: string, err: string }` | 取出并清空缓冲的标准输出/错误（对应 `BufferHost` 模式） | `[planned]` |

### 3.2 内存与字符串传递

- 已落地路径：源码 / bundle JSON 由宿主写入 `wang_alloc` 段，以指针 + 长度传入；退出码为 i32；诊断经宿主回调输出。
- 待补 `[planned]`：返回字符串/JSON 写回线性内存的通道；值映射以 JSON 为边界——Wang 原始类型 ↔ JSON 标量，容器 ↔ JSON 数组/对象，`json` 值 ↔ 透传 JSON；`Obj` 序列化为字段对象。

### 3.3 JS ↔ Wang 值映射表 [planned]

| Wang 值 | JS 侧表示 | 说明 |
|---|---|---|
| `void` | `undefined` | 无返回值 |
| `bool` | `boolean` | 直传 |
| `int8/int16/int32/int64/uint8/..` | `number` | 超出 `number` 安全整数范围的大整数后续考虑 BigInt |
| `float32/float64` | `number` | NaN / Inf 按 JS 对应值 |
| `string` | `string` | 经线性内存拷贝 |
| `json` | 任意 JSON 值（对象/数组/标量） | 透传 JSON 结构 |
| `List` / 数组 | `Array` | 按元素转换 |
| `Map` | `Object`（字符串键）或 `Array<[k, v]>` | 非字符串键后续补充 |
| `Set` | `Array`（去重后） | 无原生 Set 对称映射 |
| `Queue` | `Array` | 按出队顺序 |
| `Obj`（struct/class） | `Object`（字段名 → 值） | 反射元数据不自动暴露 |

## 4. 宿主行为在浏览器侧的对应

解释器的外部交互全部经 `Host` trait（见 [`./embedding.md`](./embedding.md)），Wasm 宿主需要在 JS 侧镜像：

| Host 方法 | 浏览器侧实现 |
|---|---|
| `print` / `eprint` | 转发到 `console.log` / `console.error` 或页面输出区，同时进缓冲 |
| `now_ms` | 接 `performance.now()` / `Date.now()` |
| `sleep_ms` | 为空操作或异步延迟调度；**不支持阻塞主线程**（见第 5 节） |
| `read_line` | 返回 `None`；输入通道后续接页面表单/回调 |
| `args` / `env` | 初始化时由 JS 注入参数表与环境变量表 |
| `call_extern` | JS 注册的原生函数注册表，按名分派 |

## 5. 不支持清单（wasm32）

以下能力在当前代码中已按目标架构裁剪或报错，Wasm 产物内不可用：

| 能力 | wasm32 现状 | 源码依据 | 浏览器替代 |
|---|---|---|---|
| `net.tcp_*` / `net.udp_*` | 不编译 `net` 模块；调用进入 `net_call` wasm32 桩，报错 `` `<name>` is not available in the WebAssembly runtime `` | `lib.rs` cfg；`builtins.rs` `net_call` | 浏览器内用 `fetch` / `WebSocket` 经 JS 桥实现，脚本侧经 extern 或包装命名空间调用 |
| `WebsocketListen` / `WebsocketAccept` / `WebsocketConnect` / `WebsocketSend` / `WebsocketRecv` / `WebsocketDisconnect` | 同 `net_call` 桩，不可用 | `builtins.rs` `net_call` | JS `WebSocket` 桥接 |
| `Fs.ReadToString` / `write_string` / `exists` / `remove` / `create_dir_all` / `list_dir` / `cwd` / `canonicalize` | 进入 `fs_call` wasm32 桩，报错 `` `fs.<op>` is not available in the WebAssembly runtime `` | `builtins.rs` `fs_call` | 预置资源打进产物清单，经 JS 侧文件表/`fetch` 读取；持久化用 IndexedDB |
| `Time.SleepMs` | 不阻塞浏览器主线程；作为协作让出点，先排空 `wang func` 任务队列，再调用宿主空实现。**不保证真实等待时长** | `builtins.rs` `Time.SleepMs`；`interp.rs` `drain_coroutines` | 需要真实延迟时由 JS 调度并在下一帧重新进入 |
| `wang func` 协程 | 单线程 FIFO 协作队列：`wang func` 只入队，`Time.SleepMs` / `Thread.YieldNow()` / 程序退出时排空；任务运行到完成，不抢占、不并行 | `interp.rs` `spawn_coroutine` / `drain_coroutines` | Unity WebGL / 浏览器主线程可直接使用；CPU 密集任务需自行分片 |
| `Thread.Id` / `Thread.AvailableParallelism` | 分别恒为 `0` / `1` | `builtins.rs` | 用于单线程能力探测，不暴露浏览器 Worker 数 |
| 原生线程 / 进程环境变量直读 | 不可用 | `host.rs` 默认实现读进程环境 | 由 JS 注入受控参数表 |

> 说明：`json` / `yaml` / `math` / `random` / 容器与字符串方法不依赖原生线程或文件系统，路线 ① 下随解释器编入 wasm32，行为与 native 解释器对齐。S0 后无收集器、无 `gc.collect`、无分配阈值自动清扫；`HEAP` 弱槽注册表仍是线程本地（每个 wasm 实例一份），仅供 `wang analysis` 读存活诊断。

### 5.1 Web / Unity WebGL 单线程模型

Wasm 目标固定为单线程 VM，不创建 `std::thread`、不申请 SharedArrayBuffer、不假设 pthread：

- 每个 WebAssembly 实例一份 `thread_local` VM；Unity WebGL 与浏览器页面主线程直接调用导出 ABI。
- `wang func f(args)` 是**延迟任务**，不是 OS 线程。任务按 FIFO 入队，首个协作让出点开始执行。
- `Time.SleepMs(ms)` 不阻塞页面，只排空当前 `go` 队列；`Thread.YieldNow()` 提供显式让出点。任务内部再次 `go` 时，新任务追加到队尾。
- 同一时刻只有一个 Wang 执行栈。任务运行到完成，不抢占；CPU 密集任务必须自行拆分并插入 `Thread.YieldNow()`，否则会占满浏览器主线程。
- `Thread.Id()` 恒为 `0`，`Thread.AvailableParallelism()` 恒为 `1`，用于脚本探测单线程环境。
- 脚本退出前 `drain_coroutines` 会执行完队列；未完成任务的错误写入 stderr，不改变主流程返回码。

Unity WebGL 接入方式：把 `wang_wasm.wasm` 与 `bundle.json` 作为 StreamingAssets，用 `.jslib` 包装 `wang_alloc` / `wang_run_bundle` / `wang_free`，输出经 `wang_host_print` 回到 C# 或页面。具体 ABI 见第 2 节；`net` / `ws` 在 WebGL 上仍会显式报错。`fs` 写入落在 wasm 内存虚拟文件系统里，用 `wang_fs_len` / `wang_fs_take` 取出，不落宿主机磁盘。

## 6. 与其他目标的关系

- 与解释器（native）：路线 ① 编译的是同一份 `wang-core` 检查与执行代码，语义差异应止于宿主行为（第 4、5 节）。
- 与 AOT：浏览器内高性能场景的后续路线是 wang2cpp → emscripten，见 [`./aot.md`](./aot.md)。
- 与热更：浏览器内重新运行源码即重载脚本；hot 全局的保留语义与 native 进程内重载一致，见 [`./hot-reload.md`](./hot-reload.md)。

## 7. 验收现状

已达成（2026-12-07 实测）：

1. `wang build --target wasm examples\hello.wang -o dist` 退出码 0，产出 `index.html` / `wang_wasm.wasm` / `bundle.json` 三件套。
2. 产物可由静态 HTTP 服务加载（CLI 输出给出 `python -m http.server` 预览命令）。
3. `examples\coroutine.wang` 在 Node Wasm 冒烟中完整执行：两个 `go` 任务在 `Time.SleepMs` 让出点按 FIFO 运行，输出全部 worker tick / done 与 `main end`。
4. `tests\wasm_coroutine_smoke.mjs` 断言单线程协程输出；`tests\wasm_smoke.mjs` 继续覆盖 hello/tour。

仍待验 `[planned]`：

- 浏览器内控制台输出与 `wang run examples\hello.wang` 逐字节一致；
- `rt.call` 单函数调用取回返回值；不支持的 `net` / `ws` / `fs` 调用返回预期的 WebAssembly 运行时报错，不导致 wasm 实例崩溃。
