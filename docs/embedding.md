# 在 Rust 中嵌入 Wang

> 本文分两部分：**已实现**的嵌入 API（逐行对照 `crates/wang-core/src/`）与 Wasm 嵌入现状/规划（web bundle 三件套已产出，JS 侧封装与多目标优化仍为 `[planned]`）。
> 状态标签：`[implemented]` / `[partial]` / `[planned]`，每段标注源码依据。语义细节见 [`./language-reference.md`](./language-reference.md)，热更模型见 [`./hot-reload.md`](./hot-reload.md)。

## 1. 已实现的嵌入面 [implemented]

### 1.1 公开类型与函数

`wang_core` 在 `crates/wang-core/src/lib.rs` 中重新导出以下符号，嵌入方只依赖 `wang-core` 即可：

| 符号 | 来源 | 用途 |
|---|---|---|
| `build(path: &Path) -> Result<Build, Vec<Diagnostic>>` | `driver.rs` | 发现工程、装载模块、类型检查，一步拿到可运行程序 |
| `Build` | `driver.rs` | 构建产物：`program: Arc<CheckedProject>`、`files`、`root`、`name`、`single_file` |
| `check(modules, entry) -> Result<CheckedProject, Vec<Diagnostic>>` | `checker.rs` | 低层类型检查入口；通常直接用 `build()`，不需要手动调 |
| `CheckedProject` | `checker.rs` | 检查后的工程：模块、类型表、符号解析、函数/结构体/全局表、反射元数据 |
| `Vm<H: Host>` | `interp.rs` | 解释器实例，持有全局表、函数表、结构体表 |
| `Host` trait | `host.rs` | 宿主抽象：输出、时钟、输入、环境变量、`extern fn` 绑定 |
| `StdHost` | `host.rs` | 接真实 stdout/stderr、stdin、环境变量的宿主 |
| `BufferHost` | `host.rs` | 捕获输出到内存字符串的宿主，用于测试与服务端沙箱 |
| `Value` | `value.rs` | 运行时值：`Void` / `Bool` / `Int` / `UInt` / `Float` / `Str` / `Json` / `Array` / `List` / `Map` / `Set` / `Queue` / `Obj` |
| `Type` | `types.rs` | 静态类型 |
| `Diagnostic` | `source.rs` | 诊断（严重级别、消息、文件、位置、附注） |
| `render_diagnostics(&[Diagnostic]) -> String` | `source.rs` | 把诊断渲染成带行列号与箭头的文本 |

### 1.2 最小可运行示例

下面这段落在已实现子集内，API 签名与源码一致：

```rust
use std::path::Path;
use wang_core::{build, Vm, StdHost, Diagnostic};

fn main() -> Result<(), Vec<Diagnostic>> {
    // 1. 装载并检查工程（单文件模式或包目录都可）
    let b = build(Path::new("examples/hello.wang"))?;

    // 2. 构造 VM，宿主接标准输出；args 作为 os.args() 传入脚本
    let mut vm = Vm::new(StdHost::with_args(vec![]));

    // 3. 加载程序。第二个参数 preserve_hot 见 1.3
    vm.load(b.program.clone(), false)?;

    // 4. 运行 main，返回 i32 退出码
    let code = vm.run()?;
    std::process::exit(code);
}
```

错误处理说明：`build` / `load` / `run` 失败时返回 `Vec<Diagnostic>`（不是单个错误）。嵌入方拿到后可用 `render_diagnostics` 渲染，或逐条读取 `Diagnostic.severity` / `message` / `file` / `span` / `notes` 接到自己的日志或编辑器：

```rust
match build(Path::new("examples/hello.wang")) {
    Ok(b) => { /* ... */ }
    Err(diags) => {
        eprint!("{}", wang_core::render_diagnostics(&diags));
        return Err(diags);
    }
}
```

### 1.3 `load(program, preserve_hot)` 两个参数

`Vm::load` 签名（`interp.rs`）：

```rust
pub fn load(
    &mut self,
    project: Arc<CheckedProject>,
    preserve_hot: bool,
) -> Result<(), Vec<Diagnostic>>
```

- `program`：`Build.program` 的克隆（`Arc`，廉价共享）。
- `preserve_hot`：是否在重装时保留 `hot var` 全局的旧值。
  - `false`：全部全局按类型取默认值，再执行各自的初始化表达式。CLI 首次 `wang run` 用的就是 `false`。
  - `true`：旧工程中标记为 `hot` 的全局，若旧值与新工程类型匹配（`value_type_matches`），则保留旧值并跳过其初始化表达式；非 hot 全局一律重置。类型不匹配时回退为默认值。细节与边界见 [`./hot-reload.md`](./hot-reload.md)。

### 1.4 `reload_count`、退出码与单函数调用

- **`reload_count: u64`**（`interp.rs`，pub 字段）：VM 已完成的重装次数。首次 `load` 不计数；之后每次成功 `load`（且旧工程存在）加 1。可用于嵌入方判断脚本是否发生过热更。
- **`run() -> Result<i32, Vec<Diagnostic>>`**：定位入口模块的 `main`（`fn main()` 或 `fn main(args: [string])`），调用后把 `Value::Int` / `Value::UInt` 转成 i32 退出码返回；其余值返回 0。脚本返回非零退出码时，嵌入方可按自己的进程策略处理。
- **`run_function(module: usize, name: &str, args: Vec<Value>) -> Result<Value, Vec<Diagnostic>>`**：不跑 `main`，直接调用指定模块中的单函数，返回 `Value`。适合把 Wang 脚本当作引擎侧的可调用插件：引擎先 `load` 一次，之后每帧/每次事件用 `run_function` 驱动脚本逻辑。`module` 是 `CheckedProject.modules` 的下标，`name` 是函数名。

```rust
// 假设模块 0 中有 fn score() -> i32
let args = vec![];
let value = vm.run_function(0, "score", args)?;
```

> 注意：`run_function` 调用 `extern fn` 时会委托给 `Host::call_extern`；默认宿主对未绑定的 extern 返回错误。

## 2. Host trait：嵌入引擎的关键扩展点 [implemented]

解释器不直接碰 stdout、文件、环境变量与线程睡眠，全部经由 `Host` trait（`host.rs`）。这是把 Wang 嵌入游戏引擎或服务端时最主要的定制位置。

### 2.1 trait 方法

| 方法 | 默认行为 | 嵌入方定制方式 |
|---|---|---|
| `print(&mut self, text: &str)` | 无默认实现，必须实现 | 接到引擎日志、控制台 UI 或内存缓冲 |
| `eprint(&mut self, text: &str)` | 无默认实现，必须实现 | 错误通道，同上 |
| `now_ms(&mut self) -> i64` | 无默认实现，必须实现 | 接引擎时钟；测试中可固定返回值 |
| `sleep_ms(&mut self, ms: u64)` | `std::thread::sleep` | 引擎内通常覆盖为帧等待或空操作，避免阻塞主线程 |
| `read_line(&mut self) -> Option<String>` | 读 stdin | 接入脚本输入通道；无输入环境返回 `None` |
| `args(&self) -> Vec<String>` | 读进程命令行参数 | 注入脚本启动参数 |
| `env(&self, key: &str) -> Option<String>` | 读进程环境变量 | 提供受控的键值表（服务端沙箱常用） |
| `call_extern(&mut self, name: &str, args: &[Value]) -> Result<Value, String>` | 拒绝未绑定的 extern | 把引擎原生函数暴露给 Wang 的 `extern fn` 声明 |

### 2.2 两个内置宿主

- **`StdHost`** [implemented]：`StdHost::new()` 接进程 stdout/stderr/stdin；`StdHost::with_args(Vec<String>)` 用显式参数覆盖 `os.args()`。CLI `wang run` 用的就是它。
- **`BufferHost`** [implemented]：`out` / `err` / `args` / `env_vars` / `now_ms` 均为 pub 字段；`take_out()` / `take_err()` 取出并清空捕获内容。`sleep_ms` 为空操作，`read_line` 返回 `None`。适合：
  - 自动化测试：跑脚本后断言 `buffer.out` 的内容；
  - 服务端沙箱：禁止真实文件/环境访问，输出进内存；
  - Wasm 运行时：宿主行为在 JS 侧镜像（见第 3 节）。

### 2.3 引擎接入示例思路 [implemented 机制，示例为使用方式]

游戏嵌入时典型做法是实现自己的 `Host`，而不是直接用 `StdHost`：

- `print` / `eprint` 转发到引擎日志系统，带上脚本模块与函数上下文；
- `fs.*` 相关能力在宿主侧映射到资源包/归档文件（Wang 的 fs 内置走 Rust 标准库，宿主隔离粒度见 `builtins.rs` 的 `fs_call`）；
- `call_extern` 注册引擎导出的原生函数（查询实体、播放音效、改 UI 等），Wang 侧用 `extern fn` 声明；
- `sleep_ms` 不阻塞主线程，按引擎帧调度实现。

## 3. 诊断接入编辑器 [implemented]

- `build` 失败时返回 `Vec<Diagnostic>`；每条诊断含 `severity`（`Error` / `Warning`）、`message`、`file: Option<Arc<SourceFile>>`、`span: Option<Span>`、`notes: Vec<String>`。
- `render_diagnostics(&diags)` 产出带文件路径、行列号、源码行与指向箭头的纯文本（格式见 `source.rs` 的 `Diagnostic::render`）。
- 编辑器/LSP 侧不需要走文本渲染：直接读 `file` + `span` 换算行列，把 `message` 与 `notes` 映射成语言服务器的 `Diagnostic`。当前仓库尚无 LSP（见 [`./roadmap.md`](./roadmap.md)）。

## 4. Wasm 嵌入现状与规划 [implemented]（截至 2026-12-06 22:10 构建实测）

> `--target wasm` 已产出自包含 web bundle；浏览器侧 JS 封装层与多目标优化仍为 `[planned]`。

**现状核对：**

- 产物打包 `[implemented]`：探测命令 `.\target\debug\wang.exe build examples\hello.wang --target wasm -o <dir>`，实测输出 `wang wasm: wrote <dir> (bundle: 1 module(s), runtime: 1141 KB)`，退出码 0；产物三件套 `index.html`（页面入口）、`wang_wasm.wasm`（内嵌解释器运行时）、`bundle.json`（模块集清单：`format` / `entry` / `files`）。
- C ABI `[implemented]` 骨架：`crates/wang-wasm/src/lib.rs` 导出下列函数（`crate-type = ["cdylib", "rlib"]`，依赖 `wang-core` / `serde` / `serde_json`）。内部 `WasmHost` 把 `print` / `eprint` 经 wasm import `wang_host_print` 回调宿主，时钟经 `wang_host_now_ms`；VM 为 `thread_local` 单例；无文件系统，入口走 `driver::build_sources`（内存源码表）。

| 导出函数 | 状态 | 职责 |
|---|---|---|
| `wang_alloc(len: usize) -> *mut u8` | `[implemented]` 骨架 | 在线性内存中分配字节段，供宿主写入源码/JSON |
| `wang_free(ptr, len)` | `[implemented]` 骨架 | 释放 `wang_alloc` 分配的段 |
| `wang_run(ptr: *const u8, len: usize) -> i32` | `[implemented]` 骨架 | 接收 UTF-8 源码字节段，检查并运行，返回退出码（诊断经回调输出） |
| `wang_run_bundle(ptr: *const u8, len: usize) -> i32` | `[implemented]` 骨架 | 接收 bundle JSON 字节段：`{"entry": "...", "files": [{"name": "...", "source": "..."}]}`，按多文件工程运行 |
| `wang_abi_version() -> u32` | `[implemented]` | ABI 版本号，当前为 1 |
| `wang_call(...)` 单函数调用 | `[planned]` | 调用已加载工程中的函数；参数与返回值经 JSON 交换 |
| `wang_compile(...)` 句柄复用 | `[planned]` | 编译与运行分离，返回可复用句柄 |

内存与字符串传递方案：

- 已落地路径：源码 / bundle JSON 由宿主写入 `wang_alloc` 段，以指针 + 长度传入；退出码为 i32；诊断经宿主回调输出。
- 待补 [planned]：返回字符串/JSON 写回线性内存的通道；值映射以 JSON 为边界——Wang 原始类型 ↔ JSON 标量，容器 ↔ JSON 数组/对象，`json` 值 ↔ 透传 JSON；`Obj` 序列化为字段对象。产物内 `index.html` 为基础加载页；完整 JS 封装层（实例句柄、单函数调用、输出缓冲取回）与浏览器内逐值一致验证待补。

Wasm 目标的编译路线、产物结构与不支持清单见 [`./wasm.md`](./wasm.md)。

## 5. 嵌入能力 × 状态一览

| 能力 | 状态 | 源码依据 | 备注 |
|---|---|---|---|
| `build()` 装载 + 类型检查 | `[implemented]` | `driver.rs` `build` | 返回 `Vec<Diagnostic>` |
| `Vm::load` / `run` / `run_function` | `[implemented]` | `interp.rs` | 退出码 i32；`run_function` 调单函数 |
| `reload_count` 计数 | `[implemented]` | `interp.rs` | 仅重装计数，首载不增 |
| `Host` trait 抽象 | `[implemented]` | `host.rs` | 输出/时钟/输入/环境/extern 全隔离 |
| `StdHost` | `[implemented]` | `host.rs` | 真实标准 IO |
| `BufferHost` 捕获输出 | `[implemented]` | `host.rs` | 测试/沙箱/Wasm 候选宿主 |
| 诊断结构与文本渲染 | `[implemented]` | `source.rs` | 编辑器可直接消费 `span` |
| `extern fn` 宿主绑定 | `[implemented]` | `host.rs` `call_extern` | 默认拒绝，需宿主实现 |
| 自定义 Host 接入引擎日志/资源包 | `[implemented]` 机制 | `host.rs` | 具体引擎适配由嵌入方实现 |
| AOT 原生产物（命令行） | `[implemented]（截至 2026-12-06 构建实测）` | `codegen.rs` + `crates/wang-core/runtime/` | `wang build --target native <file>.wang -o dist` 产出可执行文件；`Vm` 解释执行与 AOT 产物 stdout 逐值一致。AOT 运行时随生成代码内嵌（`crates/wang-core/runtime/`），接口仍在稳定化；C++ 侧嵌入 API 仍 `[planned]`。详见 [`./aot.md`](./aot.md) |
| 解释器编入 wasm32 | `[implemented]`（MVP 产物） | `wasm_bundle.rs` 打包已出三件套；浏览器内逐值一致待验 | 见 [`./wasm.md`](./wasm.md) |
| wasm C ABI 导出（`wang_run` / `wang_run_bundle` / `wang_alloc` / `wang_free` / `wang_abi_version`） | `[implemented]` 骨架 | `wang-wasm/src/lib.rs`；已随产物打包，浏览器内运行验证待补 | 内存与字符串方案见第 4 节 |
| `wang_call` / `wang_compile` 导出 | `[planned]` | 单函数调用与句柄复用未实现 | 见第 4 节 |
| 引擎原生函数批量注册表 | `[planned]` | 目前仅逐个 `call_extern` 分派 | 后续随引擎运行时落地 |
