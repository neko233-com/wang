# Wasm 目标与浏览器加载

> 现状 **`[implemented]（2026-12-06 Node 实测）`**：`--target wasm` 产出自包含 web bundle（`index.html` + `wang_wasm.wasm` + `bundle.json`，解释器运行时内嵌）；页面自带 JS 加载器真实执行，`node tests/wasm_smoke.mjs` 跑通 hello/tour/async。稳定的 `WangRuntime` 公共 JS API 与多目标优化仍为 `[planned]`。
> 嵌入 API 见 [`./embedding.md`](./embedding.md)；原生 AOT 见 [`./aot.md`](./aot.md)；规格归属 `openspec/specs/wasm-target/spec.md`（规划路径）。

## 1. 现状 [implemented]（截至 2026-12-06 22:10 构建实测）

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
const code = rt.run('fn main() { io.println("hello wang") }');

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
| `ws.listen` / `ws.accept` / `ws.connect` / `ws.send` / `ws.recv` / `ws.close` | 同 `net_call` 桩，不可用 | `builtins.rs` `net_call` | JS `WebSocket` 桥接 |
| `fs.read_to_string` / `write_string` / `exists` / `remove` / `create_dir_all` / `list_dir` / `cwd` / `canonicalize` | 进入 `fs_call` wasm32 桩，报错 `` `fs.<op>` is not available in the WebAssembly runtime `` | `builtins.rs` `fs_call` | 预置资源打进产物清单，经 JS 侧文件表/`fetch` 读取；持久化用 IndexedDB |
| `time.sleep_ms` | 宿主 `sleep_ms` 默认实现基于线程睡眠，wasm32 无线程睡眠语义；BufferHost 式宿主为空操作。**行为与 native 不一致**：脚本不得依赖阻塞时长 | `host.rs`；`builtins.rs` `time.sleep_ms` | 异步延迟由 JS 调度；脚本侧避免在热路径上调用 |
| `go` 协程 | wasm32 下直接报错：`coroutines are not available in the WebAssembly runtime yet`；native 解释器侧基础 `go` 已可用（`std::thread` 级，无 join/取消） | `interp.rs` `spawn_coroutine` | wasm 侧待并发模型定稿后再映射；首期 wasm 脚本为单线程执行 |
| 原生线程 / 进程环境变量直读 | 不可用 | `host.rs` 默认实现读进程环境 | 由 JS 注入受控参数表 |

> 说明：`json` / `yaml` / `math` / `random` / 容器与字符串方法不依赖原生线程或文件系统，路线 ① 下随解释器编入 wasm32，行为与 native 解释器对齐。`gc.collect` 与自动阈值回收同样可用；wasm 单线程下 `HEAP` 仍是线程本地（每个 wasm 实例一份）。

## 6. 与其他目标的关系

- 与解释器（native）：路线 ① 编译的是同一份 `wang-core` 检查与执行代码，语义差异应止于宿主行为（第 4、5 节）。
- 与 AOT：浏览器内高性能场景的后续路线是 wang2cpp → emscripten，见 [`./aot.md`](./aot.md)。
- 与热更：浏览器内重新运行源码即重载脚本；hot 全局的保留语义与 native 进程内重载一致，见 [`./hot-reload.md`](./hot-reload.md)。

## 7. 验收现状

已达成（2026-12-06 22:10 实测）：

1. `wang build --target wasm examples\hello.wang -o dist` 退出码 0，产出 `index.html` / `wang_wasm.wasm` / `bundle.json` 三件套。
2. 产物可由静态 HTTP 服务加载（CLI 输出给出 `python -m http.server` 预览命令）。

仍待验 `[planned]`：

- 浏览器内控制台输出与 `wang run examples\hello.wang` 逐字节一致；
- `rt.call` 单函数调用取回返回值；不支持的 `net` / `ws` / `fs` 调用返回预期的 WebAssembly 运行时报错，不导致 wasm 实例崩溃。
