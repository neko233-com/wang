# wanglib-packaging — 原生二进制与 `.wanglib` 热更包交付形态

> 范围：两种交付物（原生二进制 / `.wanglib`）、构建入口命令、包结构、装载与整模块接管、校验边界与热更约束。
> 不含：AOT 代码生成细节（见 [`../aot-wang2cpp/spec.md`](../aot-wang2cpp/spec.md)）、进程内热更规则（见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md)）、包依赖解析（见 [`../package-registry-git/spec.md`](../package-registry-git/spec.md)）。
> 实现：`crates/wang-core/src/wanglib.rs`、`crates/wang-cli/src/main.rs`（`BuildBin`/`BuildLib`/`Build`、`cmd_build_lib`、`cmd_run_lib`）。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-delivery-forms | 原生二进制与 `.wanglib` 两种交付形态 | [implemented]（打包 + 装载，截至 2026-12-06 22:10 实测）；native 二进制见 aot 规格 |
| R2-cli-entry | `build-bin` / `build-lib` / `build` 命令关系 | [implemented] |
| R3-package-layout | `.wanglib` 源码归档结构 | [implemented] |
| R4-load-takeover | 运行中整工程替换：卸载旧 + 新代码接管 + 重新进入 main | [implemented]（截至 2026-12-06 22:10 实测） |
| R5-validation | 魔数 / 格式 / ABI 版本校验；签名、依赖闭包哈希、字段布局兼容 | 基础校验 [implemented]；签名 / 依赖闭包 / 字段布局 [planned] |
| R6-hot-constraints | 热更包内存边界与 AOT 侧热更 | [planned] |

---

### R1-delivery-forms — 原生二进制与 `.wanglib` 两种交付形态 [implemented]（打包 + 装载，截至 2026-12-06 22:10 实测）

构建产物分两种形态：原生二进制（经 AOT 生成独立可执行文件，细节见 aot-wang2cpp 规格）；`.wanglib` 包——**源码归档**（非二进制产物），由解释器装载，用于业务代码热更。

- 依据：`wanglib.rs` 注释（"source + metadata, loaded by the interpreter, replaced wholesale"）；`main.rs::cmd_build_lib` → `wanglib::pack`
- 约束 1：`.wanglib` 内保存模块源码文本与元数据，装载时重新解析与类型检查，不保存机器码或 AOT 产物。
- 约束 2：两种形态输入均为同一 `CheckedProject`，产物差异在打包阶段，不在类型检查阶段。

#### 场景
- **Given** 包 `examples\tour.wang`，**When** 执行 `wang build-lib examples\tour.wang -o <dir>\tour.wanglib`，**Then** stdout 输出 `wanglib: wrote <dir>\tour.wanglib (1 module(s), 1 KB)`。
- **Given** 上述 `.wanglib`，**When** 执行 `wang run <dir>\tour.wanglib`，**Then** 装载并运行，stderr 打印 `[wanglib] installed tour v0.1.0 (1 module(s), entry tour.wang)`，stdout 输出程序正常结果。

### R2-cli-entry — `build-bin` / `build-lib` / `build` 命令关系 [implemented]

CLI MUST 提供 `wang build-bin`（产出原生二进制）与 `wang build-lib`（产出 `.wanglib`）；`wang build` 保留为兼容入口，按 `--target native|wasm` 分流。

- 依据：`main.rs::Command`（`BuildBin`、`BuildLib`、`Build`）、`cmd_build`、`cmd_build_lib`
- 约束 1：`build-bin` 等价 `build --target native`（`codegen::build_native`）；`build-lib` 走 `wanglib::pack`，不经过 AOT 代码生成。
- 约束 2：`build --target wasm|web` 走 `wasm_bundle`，产出 `index.html` / `wang_wasm.wasm` / `bundle.json`（见 aot 规格 R1）；`build` 作为兼容别名的归属在文档中注明。
- 约束 3：`build-lib` 输出缺省为 `build/<name>.wanglib`；`-o` 给目录时按包名补全扩展名，给 `.wanglib` 文件时直接采用。

#### 场景
- **Given** 包目录 `pkg`，**When** 执行 `wang build-lib pkg -o out/app.wanglib`，**Then** 在 `out/app.wanglib` 产出源码归档。
- **Given** 执行 `wang --help`，**When** 查看子命令列表，**Then** 依次含 `run / check / build-bin / build-lib / build / test / task / new / get / add / clean / version`。

### R3-package-layout — `.wanglib` 源码归档结构 [implemented]

`.wanglib` 文件 MUST 以魔数 `WANGLIB\x01` 开头，其后为 JSON 头；头内至少包含格式标识、ABI 版本、包名、版本、入口、模块文件表与链接表。

- 依据：`wanglib.rs::LibHeader` / `LibFile` / `LibLink` / `pack`
- 约束 1：头字段：`format = "wanglib/1"`、`abi: u32`（`ABI_VERSION = 1`）、`name`、`version`、`entry`、`files: [{ name, source }]`、`links: [{ from, package, to }]`。
- 约束 2：`files` 保存各模块源码文本；`links` 记录包导入别名到模块的映射，供装载时重建模块链接。
- 约束 3：打包先写 `.wanglib.tmp` 再原子 rename；写入失败 MUST 保留原文件。
- 约束 4：当前头内无独立"注解元数据区"——注解元数据随源码解析后由反射提供（见 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md) R4）；独立元数据区属后续扩展。
- 约束 5：`pack` 同时打包文件 import 与 package 依赖；`links` 记录包导入别名到模块的映射。git tag 依赖端到端已验证：源码 `import plugin;` → `build-lib` → `run` 输出 `plugin-v1`；同包 `build-bin` AOT 路径同样通过。

#### 场景
- **Given** 一个 `.wanglib` 文件，**When** 目标装载器打开并读头，**Then** 可读出包名、版本、入口、模块源码与链接表；缺字段或魔数错误 MUST 判定为包损坏。
- **Given** 包内 `import plugin;` 引用 git tag 依赖，**When** 执行 `wang build-lib <pkg> -o out/app.wanglib` 后 `wang run out\app.wanglib`，**Then** 输出 `plugin-v1`；`wang build-bin <pkg>` 的 AOT 产物运行结果一致。

### R4-load-takeover — 运行中整工程替换：卸载旧 + 新代码接管 + 重新进入 main [implemented]（截至 2026-12-06 22:10 实测）

`wang run <file|pkg> --watch` 与 `wang run x.wanglib --watch` MUST 为运行中替换，不是"等程序退出再 load 再 run"。主线程执行 VM；后台 watcher 每 200 ms 检测变更，重建后经 `Vm::reload_slot()` / `publish_reload()` 发布；VM 在每条语句安全点 `take_pending_reload()`，对整工程 `load(new, true)`，抛 reload 信号回卷到 `run()` 顶层并重新进入 `main`；旧栈帧丢弃、新代码完全接管。

- 依据：`main.rs::cmd_run` / `cmd_run_lib`（watcher 线程 200 ms 轮询、`publish_reload`）、`interp.rs`（`reload_slot` / `publish_reload` / `take_pending_reload`、`exec_stmt` 安全点、`load(program, true)`、`RuntimeError::hot_reload`、`run()` 循环 `continue` 重入 main）、`wanglib.rs::open`
- 约束 1：整工程整包接管，MUST NOT 做 C# `partial class` 式局部替换，不存在新旧版本同名类型在同一进程内共存；同名类型、函数、全局接管后指向新版本定义。
- 约束 2：安全点在每条语句处；回卷丢弃旧调用栈，不存在旧栈帧继续跑旧代码；旧版本引用的处置对齐所有权规则（见 [`../ownership-memory/spec.md`](../ownership-memory/spec.md) R3）。
- 约束 3：`load(new, true)` 保留 `hot var` 值；类型不匹配的热全局回退默认值（规则见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R2/R5）。
- 约束 4：装载失败时旧模块保持运行——源码侧 `load` 失败回滚旧 project/globals/functions/structs；watch 轮询打开归档失败打印 `[wanglib] reload rejected: {message}`，不卸载、不半接管。

#### 场景（源码 watch）
- **Given** `tick.wang` 内含 `while true { io.println("tick v1"); }`，**When** 执行 `wang run tick.wang --watch` 后把源码改为 `tick v2` 并保存，**Then** stdout 连续出现新代码输出；stderr 依次为 `[wang] watching 1 file(s); press Ctrl+C to stop` 与 `[wang] published new program (1 module(s)) in 2 ms`。

#### 场景（`.wanglib` watch）
- **Given** 进程以 `wang run tour.wanglib --watch` 运行并监听替换，**When** 用新归档覆盖该 `.wanglib` 且打开成功，**Then** stderr 打印 `[wanglib] unload old + install new: tour v<ver> (<n> module(s)) in <ms> ms`，新代码完全接管，`hot var` 值保留。
- **Given** 覆盖后的归档损坏或类型检查失败，**When** watch 轮询打开失败，**Then** 打印 `[wanglib] reload rejected: <原因>`，旧模块继续运行，进程不进入混合新旧状态。

### R5-validation — 魔数 / 格式 / ABI 版本校验；签名、依赖闭包、字段布局兼容 [基础 implemented；深度校验 planned]

基础校验已实现：魔数、`format` 字符串、ABI 版本不匹配时拒绝装载；包签名/来源校验、依赖闭包哈希比对、字段布局兼容性校验属 [planned]。

- 依据：`wanglib.rs::read_header`（魔数 `WANGLIB\x01`、`format != "wanglib/1"`）、`open`（`header.abi != ABI_VERSION` 分支）
- 约束 1：ABI 不匹配诊断固定为 `{path} uses .wanglib ABI {n} but this runtime supports ABI {m}; rebuild it with `wang build-lib``。
- 约束 2（planned）：包签名 / 来源校验、依赖包版本与哈希闭包比对、跨版本字段布局兼容校验当前均无实现；落地前 MUST NOT 声称具备。
- 约束 3：拒绝装载后旧模块保持运行，不回滚已保留的 `hot var` 状态。

#### 场景
- **Given** 一个旧 ABI 版本的归档，**When** 当前运行时 `open` 装载，**Then** 报 ABI 不匹配诊断并拒绝，旧模块不受影响。
- **Given** 目标签名校验落地后，**When** 归档被篡改，**Then** 校验失败、拒绝装载并保留旧模块（当前无此机制）。

### R6-hot-constraints — 热更包内存边界与 AOT 侧热更 [planned]

`.wanglib` 热更 MUST 明确内存边界：被替换模块持有的对象随模块卸载处置；异步/协程中悬挂的旧模块任务 MUST 按取消或等待策略处置，不允许旧版本状态机继续驱动。AOT 原生二进制侧的热更替换当前不支持。

- 依据：MainAgent 产品需求（2026-12-06）；所有权与回收现状见 [`../gc-memory/spec.md`](../gc-memory/spec.md) R3/R4、[`../ownership-memory/spec.md`](../ownership-memory/spec.md) R4
- 约束 1：热更包 MUST NOT 依赖进程内残留的旧模块私有状态跨版本存活。
- 约束 2：当前热更路径仅覆盖解释器装载的 `.wanglib`；原生二进制（build-bin/AOT）运行中替换属 [planned]。

#### 场景（目标，当前不成立）
- **Given** 旧模块卸载时持有若干堆对象与一个挂起协程，**When** 新包接管，**Then** 旧模块对象按 arena/所有权规则释放，协程被取消或安全等待，无旧版本悬挂引用。
