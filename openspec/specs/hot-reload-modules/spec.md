# hot-reload-modules — `hot var`、源码监听、`.wanglib` 归档与热替换

> 范围：热更全局声明、VM 装载保留策略、`wang run -w` 源码轮询、重载后状态命运、`.wanglib` 源码归档打包/装载/监听替换/失败保留、版本签名与依赖闭包等未落地项。
> 不含：反射元数据（见 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md)）、VM 基础 API（见 [`../interpreter/spec.md`](../interpreter/spec.md) R1）、包注册表与 Git 拉取（见 [`../package-registry-git/spec.md`](../package-registry-git/spec.md)）。
> 实现：`crates/wang-core/src/interp.rs`、`loader.rs`、`wanglib.rs`、`crates/wang-cli/src/main.rs`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-hot-var | `hot var` 声明约束 | [implemented]（截至 2026-12-06 构建实测） |
| R2-preserve-load | `load(program, preserve_hot)` 保留策略 | [implemented]（截至 2026-12-06 构建实测） |
| R3-watch-loop-source | `-w` 源码轮询、重装与日志 | [implemented]（截至 2026-12-06 构建实测） |
| R4-state-fate | 重载后状态命运表 | [implemented]（截至 2026-12-06 构建实测） |
| R5-type-compat | hot 全局类型兼容校验 | [implemented]（截至 2026-12-06 构建实测） |
| R6-wanglib-archive | `.wanglib` 源码归档、打包与装载 | [implemented]（截至 2026-12-06 构建实测） |
| R7-wanglib-hot-swap | `.wanglib` 监听替换、整模块卸载/装载 | [implemented]（截至 2026-12-06 构建与测试实测） |
| R8-version-signature-closure | 版本签名与依赖闭包校验 | [planned] |
| R9-module-incremental | 模块级增量热装卸 | [planned] |
| R10-aot-hot-reload | AOT / wasm 侧热更 | [planned] |
| R11-use-cases | 后端 / 客户端热修场景 API | [partial]（`.wanglib` 替换机制可用，场景 API 未定义） |

---

### R1-hot-var — `hot var` 声明约束 [implemented]（截至 2026-12-06 构建实测）

顶层热更状态 MUST 声明为 `hot var`；`hot` MUST 只与 `var` 组合，`hot let` MUST 报错：`` `hot` globals must be declared with `var` so their state can be restored ``。

- 依据：`crates/wang-core/src/ast.rs`（`GlobalDecl { mutable, hot }`）、`parser.rs`；探测命令：`target\debug\wang.exe check examples\hello.wang`。
- 约束：非 hot 全局重载时不保留（见 R4）；hot 变量类型 MUST 前后兼容（见 R5）。
#### 场景
- **Given** `hot var ticks: i32 = 0;`，**When** `-w` 模式触发一次重载，**Then** `ticks` 旧值被保留（兼容时）；**Given** `hot let x = 1`，**Then** 诊断含 `hot`/`var` 错误文案。

### R2-preserve-load — `load(program, preserve_hot)` 保留策略 [implemented]（截至 2026-12-06 构建实测）

`Vm::load(project, preserve_hot)` MUST 在 `preserve_hot = true` 时取出旧全局表中的 `hot` 旧值；类型兼容则写入新工程，否则回退默认值；`false` 时全部按新工程初始化表达式重建。

- 依据：`crates/wang-core/src/interp.rs`（`preserved` 收集、`preserved_keys` 跳过初始化、失败回滚旧工程/全局/函数/结构表与 `reload_count`）
- 约束：hot 旧值跳过新初始化表达式；装载失败整体回滚，不留半更新 VM；`reload_count` 首次装载不计入。
#### 场景
- **Given** 已运行一次的 VM，**When** `load(new_program, true)` 且 hot 全局兼容，**Then** 该全局保留旧值；非 hot 全局按新声明重建。

### R3-watch-loop-source — `-w` 源码轮询、重装与日志 [implemented]（截至 2026-12-06 构建实测）

`wang run -w <src.wang>` MUST 首次运行成功后进入监听循环：每 200ms 快照源文件与清单 mtime；变化时重新构建、`vm.load(program, true)` 后再次 `run()`；重载成功打印 `` [wang] reloaded `<n>` module(s) in `<ms>` ms (reload #`<count>`) ``。

- 依据：`crates/wang-cli/src/main.rs`（`cmd_run`：200ms 轮询、`take_snapshot`、`vm.load(..., true)`、reload 日志）、`loader.rs`（`LoadedProject.files` 收集源文件与 `wang.toml`）；探测命令：`target\debug\wang.exe run -w examples\hello.wang`。
- 约束：构建/装载失败打印诊断并保留上次可运行状态，循环继续；重载后 `main` 再次调用，可见副作用会重复发生。
#### 场景
- **Given** 两文件工程执行 `wang run -w app.wang`，**When** 改第二文件保存、等待 200ms，**Then** stderr 出现 `[wang] reloaded` 行，模块数/耗时/`reload #` 可观测。

### R4-state-fate — 重载后状态命运表 [implemented]（截至 2026-12-06 构建实测）

| 状态类别 | 重载后命运 |
|---|---|
| `hot var` 全局 | 兼容时保留旧值；不兼容回退默认值（R5） |
| 普通 `let` / `var` 全局 | 不保留，按新工程初始化表达式重建 |
| 局部变量 / 活跃调用帧 | 不保留；重载在语句边界换装，无按帧保护（见 R9） |
| 函数 / 结构定义 | 整体替换为新工程函数表与结构表 |

- 依据：`crates/wang-core/src/interp.rs`（`load` 重建 `functions`/`structs`/`globals`、`reload_slot` 语句边界换装）、`main.rs`（重载前上一轮 `run` 已返回）
- 约束：引用计数即时释放旧对象；旧对象成环时由 `gc.collect()` / 4096 次分配阈值回收（见 [`../gc-memory/spec.md`](../gc-memory/spec.md) R3/R5）。
#### 场景
- **Given** 非 hot `var counter` 与 `hot var ticks`，**When** 两次重载间分别累加，**Then** `ticks` 保留，`counter` 每轮回到初始化值。

### R5-type-compat — hot 全局类型兼容校验 [implemented]（截至 2026-12-06 构建实测）

保留 hot 旧值前 MUST 经 `value_type_matches` 比对新声明类型与旧值种类：布尔对布尔、整数按位宽回绕相等、`f32` 按 `f32` 精度、`f64` 恒匹配、string/json/Array/List/Map/Set/Queue/Obj 按种类匹配；其余不匹配，回退默认值。

- 依据：`crates/wang-core/src/interp.rs`（`value_type_matches` 各分支、`default_value`）
- 约束：不兼容时静默回退默认值、不中断重载；无诊断警告；`List` 与 `Array` 互认；Obj 仅校验种类不校验字段结构。
#### 场景
- **Given** hot 旧值 `i32`、新声明仍 `i32`，**When** 重载，**Then** 保留；新声明改为 `string`，**Then** 回退空串默认值。

### R6-wanglib-archive — `.wanglib` 源码归档、打包与装载 [implemented]（截至 2026-12-06 构建实测）

`.wanglib` MUST 定位为**源码归档 + 解释执行 + 模块集装载**：包内不存字节码，装载时由解释器重做类型检查并执行；`wang build-lib <src>` 把全部模块源码、entry、包名/版本、import 链接打进单文件；`wang run <file>.wanglib` 读取归档、校验格式与 ABI、重建模块集并运行入口。

- 依据：`crates/wang-core/src/wanglib.rs`（`MAGIC = b"WANGLIB\x01"`、`format: "wanglib/1"`、`ABI_VERSION = 1`、`LibHeader { format, abi, name, version, entry, files: LibFile{name,source}, links: LibLink{from,package,to} }`、`pack` 写 `.tmp` 后 rename 原子替换、`open` 校验魔数/format/abi → `build_sources_with_links`）、`crates/wang-cli/src/main.rs`（`BuildLib`→`cmd_build_lib`；`.wanglib` 后缀→`cmd_run_lib`）
- 探测命令：
  ```
  target\debug\wang.exe build-lib examples\tour.wang -o <dir>\tour.wanglib
  target\debug\wang.exe run <dir>\tour.wanglib
  ```
  实测：`wanglib: wrote ... (1 module(s), 1 KB)`；运行 stderr `[wanglib] installed tour v0.1.0 (1 module(s), entry tour.wang)`，stdout 7 行，退出码 `0`。
- 约束：归档内为 UTF-8 源码；ABI 不符报 `uses .wanglib ABI X but this runtime supports ABI Y; rebuild it with wang build-lib`；首次装载 `preserve_hot = false`。
#### 场景
- **Given** `examples\tour.wang`，**When** 打包后 `run` 该 `.wanglib`，**Then** 日志可读包名/版本/模块数/entry；容器/JSON/YAML 输出与直接 `wang run examples\tour.wang` 一致。

### R7-wanglib-hot-swap — `.wanglib` 监听替换、整模块卸载/装载 [implemented]（截至 2026-12-06 构建与测试实测）

`wang run -w <file>.wanglib` MUST 每 200ms 轮询归档 mtime；替换后重新 `open`：成功则把新工程发布到 `reload_slot`，VM 语句边界换装、重启 `main` 并保留 hot 全局；失败打印 `[wanglib] reload rejected: <message>`，**保留旧模块继续运行**。

装载语义 MUST 为“卸载旧模块 + 安装新模块”：

- 旧工程的函数表、类型表、非 hot 全局 MUST 整体丢弃；旧模块独有函数 MUST NOT 在新工程中继续可调用。
- 新工程的函数、类型、全局 MUST 全部装入，新代码完全接管。
- `hot var` 按 R2/R5 保留旧值；不保留旧模块同名类型供旧调用链共存（不做 C# partial 语义）。

- 依据：`crates/wang-cli/src/main.rs`（`cmd_run_lib`：`file_modified` 200ms 轮询、`publish_reload`、成功日志 `[wanglib] unload old + install new: <name> v<version> (<n> module(s)) in <ms> ms`、失败日志 `reload rejected`）、`interp.rs`（`reload_slot`/`publish_reload`/`take_pending_reload`、`load` 重建函数/结构/全局表）、`crates/wang-core/tests/language.rs::wanglib_reload_unloads_old_module_code`
- 探测命令：`target\debug\wang.exe run -w <dir>\tour.wanglib`（另一进程重建同名归档覆盖，观察成功/拒绝日志）。
- 回归证据：第一个 `.wanglib` 定义 `old_only` 与 `hot var generation = 1`，运行输出 `a:1:1`；第二个定义 `new_only` 与 `generation = 2`，替换后输出 `b:1:2`（hot 值保留 1、新代码执行 2）；断言 `old_only` 已从 `project.functions` 消失、`new_only` 存在。
- CLI 实测：`wang run app.wanglib -w` 先输出 `v1:1:1`；同路径替换为 v2 归档后 stderr 打印 `[wanglib] unload old + install new: v2 v0.1.0 ...`，stdout 切到 `v2:1:2`，旧函数不再执行。
- 约束：半写入窗口由打包侧 `.tmp`+rename 规避；`open` 失败（损坏/ABI 不符/类型诊断）只拒绝本次替换；保留范围同 R2/R5。
#### 场景
- **Given** watch 模式运行中的 `.wanglib`，**When** 被可装载新版覆盖，**Then** 出现 `[wanglib] unload old + install new`；**When** 覆盖为损坏/类型错误归档，**Then** 出现 `[wanglib] reload rejected:`，旧模块输出不受影响。

### R8-version-signature-closure — 版本签名与依赖闭包校验 [planned]

目标契约：归档 SHALL 提供包签名（来源/完整性）、版本兼容协商、依赖闭包完整性校验；`links` 记录的模块间引用 SHALL 在装载时验证闭环可用。

- 依据：`crates/wang-core/src/wanglib.rs`（当前仅比对 `abi == ABI_VERSION`；`links` 只记录引用、不做闭包校验；无签名/哈希字段）
- 约束：当前 `name`/`version` 仅展示用，不参与兼容裁决；篡改只能在类型检查阶段间接暴露，无独立完整性证据。
#### 场景（目标）
- **Given** 带签名的 `.wanglib`，**When** 装载，**Then** 校验签名与依赖闭包后才安装；当前只能被 ABI/格式/类型检查三类报错拦截。

### R9-module-incremental — 模块级增量热装卸 [planned]

目标契约：重载 SHALL 按模块粒度替换符号表，而非全量重解析 + VM 整体重装；需要模块 id、符号表版本、活跃帧保护与两阶段切换，验收为“只重载改动模块，其它模块活跃帧与状态不失效”。

- 依据：`crates/wang-core/src/loader.rs`（一次性装载全部模块）、`interp.rs::load`（整体替换函数/结构表）
- 约束：`.wanglib` 整包模块卸载/装载已实现（R7）；当前源码轮询与 `.wanglib` 替换仍以整包 programme 为单位，按单 module 粒度的增量换入与活跃帧保护尚未实现，设计稿在 changes 冻结。
#### 场景（目标）
- **Given** 模块 `a.wang`/`b.wang`，**When** 仅改 `a.wang` 触发重载，**Then** `b` 已解析定义与存活对象不被重建；当前两者随全量重装刷新。

### R10-aot-hot-reload — AOT / wasm 侧热更 [planned]

目标契约：AOT 产物与 wasm 包 SHALL 具备进程内热更（AOT 原生代码替换、wasm 模块实例替换），复用同一套 `hot var` 保留语义。

- 依据：`crates/wang-core/src/codegen.rs`（AOT 无模块集重载接口）、`crates/wang-wasm/src/lib.rs`（单实例 VM，无重装入口）
- 约束：当前热更只在解释器进程内生效；AOT `.wanglib` 装载与 wasm 包替换未实现，见 [`../aot-wang2cpp/spec.md`](../aot-wang2cpp/spec.md) R5 与 [`../wasm-target/spec.md`](../wasm-target/spec.md) R6。
#### 场景（目标）
- **Given** 运行中的 AOT 可执行文件，**When** 替换补丁包，**Then** 不重启进程换装并保留 hot 状态；当前必须重启。

### R11-use-cases — 后端 / 客户端热修场景 API [planned]

目标契约：热更模型 SHALL 支撑后端战斗逻辑热修、配置热更、客户端 UI 脚本刷新；可变状态 MUST 显式声明 `hot var`；提供补丁包、版本回执、回滚等场景化 API。

- 依据：`interp.rs`（hot 保留链路）、`main.rs`（源码 watch 与 `.wanglib` watch 循环）
- 约束：当前只在解释器进程内生效；补丁包格式、版本回执与回滚协议尚未定义。
#### 场景（目标）
- **Given** 运行中的后端服务把数值配置声明为 `hot var`，**When** 配置脚本重载，**Then** 配置值保留并按新逻辑重读；战斗函数定义替换为新版本。
