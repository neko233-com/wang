# wanglib-packaging — 自包含二进制、原生二进制与 `.wanglib` 热更包交付形态

## Purpose

> 范围：三种交付物（`build-bin --backend vm` 自包含运行时包 / 原生二进制 / `.wanglib`）、构建入口命令、包结构、装载与整模块接管、校验边界与热更约束。
> 不含：AOT 代码生成细节（见 [`../build-profiles/spec.md`](../build-profiles/spec.md)）、进程内热更规则（见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md)）、包依赖解析（见 [`../package-registry-git/spec.md`](../package-registry-git/spec.md)）。
> 实现：`crates/wang-core/src/wanglib.rs`、`crates/wang-cli/src/bundle.rs`、`crates/wang-cli/src/main.rs`（`BuildBin`/`BuildLib`/`Build`、`cmd_build_bin`、`run_embedded`、`cmd_build_lib`、`cmd_run_lib`）。旧导出命令见[退役规范](../native-source-export-retirement/spec.md)。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-delivery-forms | 自包含二进制、原生二进制与 `.wanglib` 三种交付形态 | [implemented]（打包 + 装载，截至 2026-12-07 实测）；原生程序见[构建模式](../build-profiles/spec.md) |
| R2-cli-entry | `build-bin` / `build-lib` / `build` 命令关系 | [implemented] |
| R3-package-layout | `.wanglib` 源码归档结构 | [implemented] |
| R4-load-takeover | 运行中整工程替换：卸载旧 + 新代码接管 + 重新进入 main | [implemented]（截至 2026-12-06 22:10 实测） |
| R5-validation | 魔数 / 格式 / ABI 版本校验；签名、依赖闭包哈希、字段布局兼容 | 基础校验 [implemented]；签名 / 依赖闭包 / 字段布局 [planned] |
| R6-hot-constraints | 热更包内存边界与 AOT 侧热更 | [planned] |
| R7-build-bin | 自包含二进制 trailer、内嵌装载、运行时选择与性能边界 | [implemented]（2026-12-07 实测） |

---

## Requirements

### Requirement: Portable single-file entry paths
Packaging a bare filename MUST use its working directory as the project root when no manifest is present.

#### Scenario: Sibling import from a bare entry
- **WHEN** a user runs `wang build-lib main.wang` beside an imported `state.wang`
- **THEN** both names are relative, contain no host path prefix, and resolve inside the archive.

### Requirement: R1-delivery-forms — 自包含二进制、原生二进制与 `.wanglib` 三种交付形态 [implemented]（截至 2026-12-07 实测）

构建工具 MUST 明确区分自包含 VM、原生程序与插件归档。

#### Scenario: R1-delivery-forms 场景
- **Given** 包 `examples\Tour.wang`，**When** 执行 `wang build-lib examples\Tour.wang -o <dir>\tour.wanglib`，**Then** stdout 输出 `wanglib: wrote <dir>\tour.wanglib (1 module(s), 1 KB)`。
- **Given** 上述 `.wanglib`，**When** 执行 `wang run <dir>\tour.wanglib`，**Then** 装载并运行，stderr 打印 `[wanglib] installed tour v0.1.0 (1 module(s), entry tour.wang)`，stdout 输出程序正常结果。

**R1-delivery-forms 约束与验证依据**

构建产物分三种形态：`build-bin --backend vm` 自包含二进制（复制 Wang 运行时并内嵌 `.wanglib` 负载，启动时由运行时解释执行）；原生二进制（经 `build` 直接由 Cranelift 生成独立可执行文件）；`.wanglib` 包——**源码归档**（非二进制产物），由解释器装载，用于业务代码热更。

- 依据：`bundle.rs`（`write_bundle` / `embedded_payload`）；`wanglib.rs` 注释（"source + metadata, loaded by the interpreter, replaced wholesale"）；`main.rs::cmd_build_bin` → `bundle::write_bundle`
- 约束 1：`.wanglib` 内保存模块源码文本与元数据，装载时重新解析与类型检查，不保存机器码或 AOT 产物。
- 约束 2：三种形态输入均为同一 `CheckedProject`，产物差异在打包阶段，不在类型检查阶段。
- 约束 3：`build-bin --backend vm` MUST NOT 调用原生编译器；其执行性能是 VM 级别，MUST NOT 表述为 AOT 性能。

### Requirement: R2-cli-entry — `build-bin` / `build-lib` / `build` 命令关系 [implemented]

构建可执行程序时，`build` 与 `build-bin` 默认 MUST 使用 Cranelift；原生失败必须非零退出，不得回退到 VM。只有 `build-bin --backend vm` 或 `build-bin --vm` 显式选择内嵌解释器。`build-lib` 与 `build --mode lib` 产出源码归档，不是原生库。

#### Scenario: 默认及显式原生程序
- **WHEN** 分别执行 `wang build examples/Hello.wang` 和 `wang build-bin examples/Hello.wang --backend native`
- **THEN** 成功时各自的 `wang.pack.json` 记录 `target=bin-aot`；原生工具链或代码生成失败不产生 VM 包。

#### Scenario: 显式 VM 包
- **WHEN** 执行 `wang build-bin examples/Hello.wang --backend vm -o out`
- **THEN** 无须原生工具链即可生成自包含程序，清单记录 `target=bin`，运行输出 `hello wang, total = 10`。

#### Scenario: 源码归档
- **WHEN** 执行 `wang build-lib pkg -o out/app.wanglib`
- **THEN** 在 `out/app.wanglib` 产出源码归档。

#### Scenario: 命令发现
- **WHEN** 执行 `wang --help`
- **THEN** 子命令列表包含 `run / check / build-bin / build-lib / build / test / task / new / get / add / clean / version`。

#### Scenario: 拒绝已退役入口和冲突的后端参数
- **WHEN** 请求 `build-cpp`、`build --emit-cpp` 或 `build-bin --backend auto`，或将 `--vm` 与任何 `--backend` 合用
- **THEN** 命令非零退出，不生成构建产物；旧名称不是兼容别名。

**R2-cli-entry 约束与验证依据**

- 依据：`main.rs::Command`（`BuildBin`、`BuildLib`、`Build`）、`cmd_build_bin`、`cmd_build_inner`、`cmd_build_lib`；`build-profiles` R2 与 `native-source-export-retirement`。
- 约束 1：`build-bin` 只接受 `native` 和 `vm` 两个后端名。仅显式 VM 模式会在运行时副本尾部追加归档，默认复制当前运行的 `wang`，可用 `--runtime <PATH>` 指定运行时。原生模式拒绝该参数，VM 包拒绝 `--target`。产物 MUST 在仓库外独立运行，不依赖源码目录。
- 约束 2：`build --target native` 是默认目标。仅显式 `build --target wasm` 或 `build --target web` 走实验性 `wasm_bundle`，产出 `index.html`、`wang_wasm.wasm` 与 `bundle.json`。
- 约束 3：`build-lib` 默认输出 `build/<name>.wanglib`；`-o` 给目录时按包名补全扩展名，给 `.wanglib` 文件时直接采用。`build --mode lib` 使用默认目标或显式 `--target native` 时写入服务端归档，拒绝其他目标。
- 约束 4：`build-bin --mode lib` MUST 显式失败并提示 `build-lib`。Windows x64 MSVC 本机原生构建默认或 `--mode server` 链接控制台子系统，`--mode app` 链接 GUI 子系统；两者不改变 Wang 入口，也不附加窗口宿主。

### Requirement: R7-build-bin — 自包含二进制 trailer 与内嵌装载 [implemented]（2026-12-07 实测）

`build-bin --backend vm` 产物 MUST 为合法宿主可执行文件；在文件尾部追加 payload、8 字节小端 payload 长度、16 字节 magic。magic 为 `WANGBIN\x01`（9 字节）后补 7 个零字节，总计 16 字节。运行时启动时 MUST 先检查自身尾部：magic 与长度合法则装载内嵌程序，把剩余命令行参数交给 `Os.Args()`，不再进入 CLI 解析；无 trailer 时保持普通 CLI 行为；magic 命中但长度非法 MUST 报错退出，不得静默回退到 CLI。

#### Scenario: R7-build-bin 场景
- **Given** 构建出的 `hello.exe`，**When** 复制到仓库外目录执行，**Then** 输出 `hello wang, total = 10`，退出码 `0`。

**R7-build-bin 约束与验证依据**

- 依据：`bundle.rs::write_bundle` / `embedded_payload`；`main.rs::run_embedded`
- 约束 1：写入 MUST 先写临时文件再 rename，失败不得留下半成品覆盖旧产物。
- 约束 2：trailer 校验 MUST 同时验证 magic 与长度不越界；损坏 payload 报错退出，不得静默执行空程序。
- 约束 3：内嵌程序 MUST 支持多模块工程与 `import`（`examples\hotpatch` 两模块实测通过）。
- 约束 4：当前 payload 固定；运行中替换内嵌程序属 [planned]，外部 `.wanglib` 热更仍按 R4 的装载语义。

### Requirement: R3-package-layout — `.wanglib` 源码归档结构 [implemented]

`.wanglib` 文件 MUST 以魔数 `WANGLIB\x01` 开头，其后为 JSON 头；头内至少包含格式标识、ABI 版本、包名、版本、入口、模块文件表、链接表、所需模块集合与打包策略快照。

#### Scenario: R3-package-layout 场景
- **Given** 一个 `.wanglib` 文件，**When** 目标装载器打开并读头，**Then** 可读出包名、版本、入口、模块源码与链接表；缺字段或魔数错误 MUST 判定为包损坏。
- **Given** 包内 `import plugin;` 引用 git tag 依赖，**When** 执行 `wang build-lib <pkg> -o out/app.wanglib` 后 `wang run out\app.wanglib`，**Then** 输出 `plugin-v1`；`wang build <pkg>` 的原生产物运行结果一致。

**R3-package-layout 约束与验证依据**

- 依据：`wanglib.rs::LibHeader` / `LibFile` / `LibLink` / `pack`
- 约束 1：头字段：`format = "wanglib/1"`、`abi: u32`（`ABI_VERSION = 2`）、`name`、`version`、`entry`、`files: [{ name, source }]`、`links: [{ from, package, to }]`、`required: [String]`（所需模块集合）、`policy: ModulePolicy`（打包工程 `[modules]` 策略快照，空策略=unrestricted）。
- 约束 1a：ABI 2 增加 `required` / `policy` 字段；ABI 1 归档装载时显式拒绝。装载前 capability 校验见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R14。
- 约束 2：`files` 保存各模块源码文本；`links` 记录包导入别名到模块的映射，供装载时重建模块链接。
- 约束 3：每个打包操作先独占创建同目录的临时文件，完整写入并刷新后再原子 rename。失败只能清理自身的临时文件，不得改动旧产物或既有兄弟文件。
- 约束 4：当前头内无独立"注解元数据区"——注解元数据随源码解析后由反射提供（见 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md) R4）；独立元数据区属后续扩展。
- 约束 5：`pack` 同时打包文件 import 与 package 依赖；`links` 记录包导入别名到模块的映射。git tag 依赖端到端已验证：源码 `import plugin;` → `build-lib` → `run` 输出 `plugin-v1`；同包 `build` 原生路径同样通过。

### Requirement: R4-load-takeover — 运行中整工程替换：卸载旧 + 新代码接管 + 重新进入 main [implemented]（截至 2026-12-06 22:10 实测）

`wang run <file|pkg> --watch` 与 `wang run x.wanglib --watch` MUST 为运行中替换，不是"等程序退出再 load 再 run"。主线程执行 VM；后台 watcher 每 200 ms 检测变更，重建后经 `Vm::reload_slot()` / `publish_reload()` 发布；VM 在每条语句安全点 `take_pending_reload()`，对整工程 `load(new, true)`，抛 reload 信号回卷到 `run()` 顶层并重新进入 `main`；旧栈帧丢弃、新代码完全接管。

#### Scenario: R4-load-takeover 场景（源码 watch）
- **Given** `tick.wang` 内含 `while true { Io.Println("tick v1"); }`，**When** 执行 `wang run tick.wang --watch` 后把源码改为 `tick v2` 并保存，**Then** stdout 连续出现新代码输出；stderr 依次为 `[wang] watching 1 file(s); press Ctrl+C to stop` 与 `[wang] published new program (1 module(s)) in 2 ms`。

#### Scenario: R4-load-takeover 场景（`.wanglib` watch）
- **Given** 进程以 `wang run tour.wanglib --watch` 运行并监听替换，**When** 用新归档覆盖该 `.wanglib` 且打开成功，**Then** stderr 打印 `[wanglib] unload old + install new: tour v<ver> (<n> module(s)) in <ms> ms`，新代码完全接管，`hot var` 值保留。
- **Given** 覆盖后的归档损坏或类型检查失败，**When** watch 轮询打开失败，**Then** 打印 `[wanglib] reload rejected: <原因>`，旧模块继续运行，进程不进入混合新旧状态。

**R4-load-takeover 约束与验证依据**

- 依据：`main.rs::cmd_run` / `cmd_run_lib`（watcher 线程 200 ms 轮询、`publish_reload`）、`interp.rs`（`reload_slot` / `publish_reload` / `take_pending_reload`、`exec_stmt` 安全点、`load(program, true)`、`RuntimeError::hot_reload`、`run()` 循环 `continue` 重入 main）、`wanglib.rs::open`
- 约束 1：整工程整包接管，MUST NOT 做 C# `partial class` 式局部替换，不存在新旧版本同名类型在同一进程内共存；同名类型、函数、全局接管后指向新版本定义。
- 约束 2：安全点在每条语句处；回卷丢弃旧调用栈，不存在旧栈帧继续跑旧代码；旧版本引用的处置对齐所有权规则（见 [`../ownership-memory/spec.md`](../ownership-memory/spec.md) R3）。
- 约束 3：`load(new, true)` 保留 `hot var` 值并按字段名迁移；类型不匹配的热全局 MUST 拒绝整包装载、旧模块继续服务（不回退默认值；规则见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R2/R5）。
- 约束 4：装载失败时旧模块保持运行——源码侧 `load` 失败回滚旧 project/globals/functions/structs；watch 轮询打开归档失败打印 `[wanglib] reload rejected: {message}`，不卸载、不半接管。

### Requirement: R5-validation — 魔数 / 格式 / ABI 版本校验；签名、依赖闭包、字段布局兼容 [基础 implemented；深度校验 planned]

基础校验已实现：魔数、`format` 字符串、ABI 版本不匹配时拒绝装载；包签名/来源校验、依赖闭包哈希比对、字段布局兼容性校验属 [planned]。

- 依据：`wanglib.rs::read_header`（魔数 `WANGLIB\x01`、`format != "wanglib/1"`）、`open`（`header.abi != ABI_VERSION` 分支）
- 约束 1：ABI 不匹配诊断固定为 `{path} uses .wanglib ABI {n} but this runtime supports ABI {m}; rebuild it with `wang build-lib``。
- 约束 2（planned）：包签名 / 来源校验、依赖包版本与哈希闭包比对、跨版本字段布局兼容校验当前均无实现；落地前 MUST NOT 声称具备。
- 约束 3：拒绝装载后旧模块保持运行，不回滚已保留的 `hot var` 状态。

#### Scenario: R5-validation 场景
- **Given** 一个旧 ABI 版本的归档，**When** 当前运行时 `open` 装载，**Then** 报 ABI 不匹配诊断并拒绝，旧模块不受影响。
- **Given** 目标签名校验落地后，**When** 归档被篡改，**Then** 校验失败、拒绝装载并保留旧模块（当前无此机制）。

### Requirement: R6-hot-constraints — 热更包内存边界与 AOT 侧热更 [planned]

`.wanglib` 热更 MUST 明确内存边界：被替换模块持有的对象随模块卸载处置；异步/协程中悬挂的旧模块任务 MUST 按取消或等待策略处置，不允许旧版本状态机继续驱动。直接替换原生机器码当前不支持。

- 依据：MainAgent 产品需求（2026-12-06）；所有权与回收现状见 [`../gc-memory/spec.md`](../gc-memory/spec.md) R3/R4、[`../ownership-memory/spec.md`](../ownership-memory/spec.md) R4
- 约束 1：热更包 MUST NOT 依赖进程内残留的旧模块私有状态跨版本存活。
- 约束 2：具备[插件宿主](../aot-plugin-host/spec.md)的原生程序可以由 VM 替换外部 `.wanglib`；原生机器码和 `build-bin --backend vm` 的内嵌 payload 不能靠此机制原地替换。

#### Scenario: R6-hot-constraints 场景（目标，当前不成立）
- **Given** 旧模块卸载时持有若干堆对象与一个挂起协程，**When** 新包接管，**Then** 旧模块对象按 arena/所有权规则释放，协程被取消或安全等待，无旧版本悬挂引用。

### Requirement: R8-bundle-staging — 独占暂存文件
VM 打包器 MUST 在目标目录独占创建临时文件，写入成功后才重命名，出错时只清理本次创建的暂存文件。

#### Scenario: 同名不同扩展名并发构建
- **WHEN** 并发打包 app.exe 与 app.bin，且目录已有 app.wangbin.tmp
- **THEN** 两个包各自携带正确的 payload，既有文件不变。

#### Scenario: 目标拒绝替换
- **WHEN** 输出路径为已有目录
- **THEN** 打包失败，原目录不变且不遗留暂存文件。

### Requirement: Report the stage of an unverified local archive comparison

The existing `wang-verify-lib/1` JSON response MUST distinguish a failed reference check from a candidate read failure without requiring clients to parse the legacy error string.

#### Scenario: The trusted reference does not pass validation

- **WHEN** the local reference's dependency, lock, source or policy validation returns diagnostics
- **THEN** the JSON document reports `unverified` with exit 2, no comparison evidence, and stage `reference_validation`
- **AND** `diagnostics` keeps the existing query order, codes, notes and available source positions including exclusive-end UTF-8 byte spans

#### Scenario: A different stage does not have compiler diagnoses

- **WHEN** the selected options, reference setup, reference encoding or candidate read fails without compiler diagnostics
- **THEN** the JSON reports the corresponding stable stage `options`, `reference_setup`, `reference_encoding` or `candidate_read`
- **AND** the diagnostics array is empty; the legacy error string is unchanged and candidate source locations are not invented

The added fields appear only on JSON exit 2. Exit 0/1 reports and default human output are unchanged. Comparing remains a local read-only operation; it does not decode or run the candidate, invoke hooks, fetch or repair packages, or write locks, archives, or reports.
