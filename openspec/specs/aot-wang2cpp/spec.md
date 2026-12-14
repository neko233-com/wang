# aot-wang2cpp — 原生编译（wang2cpp）、内嵌运行时与语义对齐

> 正式维护。下文日期记录仅代表对应快照，当前候选以最终集中验收为准。

## Purpose

> 范围：`wang build-cpp` 工具链、CheckedProject → C++17 → 可执行文件链路、Wang 到 C++ 的映射子集、解释器/AOT 一致性验收、CI 门禁。`wang build --target native` 保留为兼容别名。
> 不含：`wang build-bin` 的运行时内嵌包（见 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md)）、解释器执行细节（见 [`../interpreter/spec.md`](../interpreter/spec.md)）、Wasm 路线（见 [`../wasm-target/spec.md`](../wasm-target/spec.md)）、类型检查（见 [`../type-system-generics/spec.md`](../type-system-generics/spec.md)）。
> 实现：`crates/wang-core/src/codegen.rs`、`crates/wang-core/src/wang2cpp_runtime.hpp`、`crates/wang-cli/src/main.rs`（`build-cpp` 与 `build` 的 native 分支）。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-aot-pipeline | native 构建链路：`build-cpp` / `build --target native` 入口，源码生成 + 宿主编译器出可执行文件 | [implemented]（截至 2026-12-07 构建实测） |
| R2-target-pipeline | CheckedProject → C++17 + 内嵌运行时 → 编译器 → 可执行文件 | [implemented]（截至 2026-12-06 22:10 构建实测） |
| R3-mapping | 语言构造到 C++ 的完整映射契约 | [planned] |
| R4-semantic-parity | 解释器/AOT 输出逐值一致与 diff 验收 | [implemented]（有验收方式） |
| R5-feature-matrix | AOT 特性支持子集 | [implemented]（子集实测；未落地项见表内标注） |
| R6-acceptance | 四示例 AOT 验收命令清单 | [implemented]（截至 2026-12-06 22:10 构建实测） |
| R7-aot-gate | AOT 构建纳入 CI 门禁 | [planned] |
| R8-build-bin-backend | `build-bin` 双后端选择、结构化错误分类与禁止静默降级 | [implemented]（2026-12-07 本机实测；错误分类在 `wang-aot`，后端分流在 CLI） |
| R9-native-link-no-cc | 不经 C 编译器的 native 链接路径 | [blocked]（三条路径评估完毕，均未落地；降级方案为 vm bundle） |
| R10-cranelift-hex | Cranelift build-bin 子集内 `Crypto.HexEncode` / `Crypto.HexDecode` | [partial]（2026-12-08 本机实测标量往返；解码器对非法 hex 静默跳过字节对，与解释器报错有差异） |
| R11-in-tree-linker | wang 自研静态链接器：合并目标文件、解析符号、应用重定位、自写 PE32+/ELF64/Mach-O 头，零宿主链接器 | [partial]（2026-12-08：Win x64 可重定位 PE32+ hello 切片端到端跑通；N obj / 多 DLL 导入 / COMDAT 去重 / 长符号名 / `.reloc` 可重定位；Linux x86_64 静态 ELF 演示云主机实跑 `statically linked`；Mach-O x64 骨架结构识别。ELF obj 读取与重定位、ARM64、macOS 执行仍 `[blocked]`。详见 `docs/aot-cranelift.md` §8.5） |
| R12-freestanding-runtime | 运行时去 CRT：平台原语堆/IO/线程/TLS + 自写启动桩，不链接 libc/CRT/导入库 | [partial]（`runtime.c` 的 `WANG_FREESTANDING` 分支：`VirtualAlloc` bump 堆、`WriteFile` 输出、手写 `memcpy/memset/strlen`、自写 `mainCRTStartup` 启动桩；channel/task/now 与 `wang_plugin_bootstrap`（返回 -1，交回 main）为 no-op 桩；freestanding obj 已内嵌资产并被自链接 exe 端到端验证。Linux/macOS 启动与线程仍 `[blocked]`） |
| R14-native-args | Cranelift build-bin native 产物 `Os.Args()` 命令行透传：解释器 `skip(2)`，native `skip(1)` | [implemented]（2026-12-10 Windows x64 本机实测；Linux/macOS freestanding 命令行捕获未接线，native 返回空列表） |
| R15-extern-unbound | 未绑定 `extern fn` native 编译期显式报错（带函数名），禁止零值桩 | [implemented]（2026-12-10 Windows x64 本机实测；FnRef 传参路径未单独拦截） |
| R16-task-join | native `Task.Join()` 完成才返回 true，共享状态可见 | [implemented]（2026-12-10 Windows x64 本机实测；取消轮询为既有部分实现） |
| R17-module-globals | native 顶层 `var`/`let` 模块级全局：装载时一次性求值入槽，跨函数持久，持有对象共享同一实例 | [implemented]（2026-12-10 Windows x64 本机实测；不支持懒初始化，重载 hot 保留见解释器语义） |
| R18-ffi-dll-import | `extern "dll" { fn ... }` 库绑定：native 装载期 `LoadLibraryW`/`GetProcAddress` 解析符号并按 Win64 ABI thunk 调用；配套 `ptr` 类型与 `ptr.*` 内置 | [partial]（2026-12-10：语法 / `Type::Ptr` / `Value::Ptr` / 跨面 dll 字段 / 两侧 `ptr.*` 内置 / 解释器 DLL 绑定已落地，解释器 kernel32 + 两个反例实测通过；Cranelift thunk 代码已接线，native 端到端被并发车道在途的 `sync_runtime.c` 缺 obj 阻塞。详见 `docs/ffi.md` §8） |

---

## Requirements

### Requirement: wang2cpp 正式后端及游戏宿主契约

wang2cpp 与 Cranelift MUST 同步维护并分别对照解释器。CLI 保留 build-cpp 和 build --target native，常规 CI 必须覆盖 C++ 编译、执行和输出对照，不以生成源码代替运行。BlackEngine 使用的 `--emit-cpp --mode app --no-plugins` MUST 生成单个自包含 C++17 翻译单元，保留 `fn_m0__player_geometry`、`fn_m0__player_step` 等用户入口、WArgs / WValue 调用方式、注册函数与全局初始化入口。不得将此路径重定向到 Cranelift、VM 或 Wasm。

#### Scenario: 宿主替换默认入口并使用快照查询
- **WHEN** 宿主需要替换导出源码的默认入口
- **THEN** 默认入口必须以独立行 `int main(int argc, char** argv)` 开始；截去该入口及尾部后不得留下悬空的条件编译、半个函数或重命名 main 的宏。宿主以同一翻译单元调用注册、全局初始化及 player_geometry / player_yaw / player_step。即使 Wang 代码本身不查询反射，导出源码仍需提供 w_meta_kind / w_meta_fields / w_meta_field_type 等快照查询入口。

#### Scenario: 向生成文件追加宿主
- **WHEN** 用户入口包含两个 player 函数，宿主追加平台包装代码并调用它们
- **THEN** 同一翻译单元能被宿主编译器编译，参数与返回值正确；移动端工具链打包与真机执行须另验。

#### Scenario: 语言能力对齐
- **WHEN** 使用注解查询、扩展方法别名与有副作用的实参
- **THEN** C++ 编译产物和 VM 的输出、求值次数、顺序及退出码一致，不能以回退解释执行掩盖缺口。

### Requirement: R1-aot-pipeline — native 构建链路：源码生成 + 宿主编译器出可执行文件 [implemented]（截至 2026-12-06 22:10 构建实测）

`wang build-cpp <path>` 与 `wang build <path> --target native` MUST 走同一链路：从已检查工程生成 C++17 源码，并调用宿主 C++ 编译器（Windows 走 MSVC `cl`，其它平台走 `$CXX`，默认 `c++`）产出原生可执行文件；`--emit-cpp` MUST 仅落盘 `.cpp`，不调用编译器。`wang build-bin` MUST NOT 进入本链路。

#### Scenario: R1-aot-pipeline 场景
- **Given** `examples\hello.wang`，**When** 执行 `wang build-cpp examples\hello.wang -o build-aot`，**Then** 产出 `hello.exe`，运行输出 `hello wang, total = 10`；带 `--emit-cpp` 时不产生可执行文件。

**R1-aot-pipeline 约束与验证依据**

- 依据：`crates/wang-cli/src/main.rs`（`Command::BuildCpp` 与 `Command::Build` 的 `"native"` 分支均调 `cmd_build(&path, "native", ...)`）、`crates/wang-core/src/codegen.rs`（`build_native`：`generate` → 写 `.cpp` → 非 `emit_cpp` 时写 `.build.bat`/调用编译器 → 输出可执行文件）
- 探测命令（包根执行）：
  ```
  target\debug\wang.exe build-cpp examples\hello.wang -o build-aot
  target\debug\wang.exe build-cpp examples\hello.wang --emit-cpp -o build-aot
  ```
  `build-cpp` 与 `build --target native` 等价，产出 `hello.exe`（退出码 `0`）；`--emit-cpp` 仅产出 `hello.cpp`，不产生可执行文件。
- 约束：`-o` 缺省包内 `build/`；找不到 vcvars 报 `cannot find Visual Studio vcvars64.bat; install MSVC Build Tools or use --emit-cpp`；编译器失败经 `C++ compilation failed:` 包裹。当前为本地工具链打通状态，MUST NOT 表述为“生产可用/稳定”，跨平台编译器覆盖度仍需逐个验证。

### Requirement: R2-target-pipeline — CheckedProject → C++17 + 内嵌运行时 → 编译器 → 可执行文件 [implemented]（截至 2026-12-06 22:10 构建实测）

原生构建 MUST 将已检查的工程转换成 C++17，连同内嵌运行时交给目标编译器。

#### Scenario: R2-target-pipeline 场景
- **Given** `examples\class.wang`（字段、方法、注解、`reflect.*`），**When** 经本链路构建并运行产物，**Then** 反射读取结果与解释器一致（`kind`、`priority`、字段/方法注解均可读出）。

**R2-target-pipeline 约束与验证依据**

真实链路：`driver::Build`（`Arc<CheckedProject>` + 文件列表 + 根目录 + 包名）→ `codegen::generate` 生成 C++17 源码，头部内嵌 `wang2cpp_runtime.hpp`（`wang_rt`：动态值 `WValue`、容器包装、JSON/YAML、反射元数据、线程表）→ 宿主编译器把运行时内联实现一并编进可执行文件 → 原生可执行文件。

- 依据：`crates/wang-core/src/driver.rs`（`Build`）、`crates/wang-core/src/codegen.rs`（`RUNTIME` 内嵌头、`metadata` 生成 `w_meta_*` 注册表、`main_wrapper`）、`crates/wang-core/src/wang2cpp_runtime.hpp`（`WValue`、`w_meta_kind/w_meta_fields`、`w_spawn`、内置分派）；`crates/wang-core/runtime/` 为预留运行时目录，当前无独立运行时库文件；探测命令 `target\debug\wang.exe build examples\class.wang --target native -o build-aot`（含反射的 class 工程，产物可运行）。
- 约束：`wang_rt` 以头文件内联方式随 `.cpp` 编译，不依赖外部预编译库；Host 注入点与解释器 [`../interpreter/spec.md`](../interpreter/spec.md) R5 对齐。`extern fn` 当前生成 `throw std::runtime_error("extern function ... is not supported by wang2cpp")`，未绑定宿主函数。

### Requirement: R3-mapping — 语言构造到 C++ 的完整映射契约 [planned]

映射规则 SHALL 如下；表中基础项已在生成器落地，模块级拆分（独立 `.h`、命名空间划分）等完整契约仍在补齐：

#### Scenario: R3-mapping 场景（目标）
- **Given** `class Player { name: string, hp: i32, }`，**When** 生成 C++，**Then** 得到含 `name` / `hp` 成员的类定义，类注解与字段注解进静态注册表（class 示例已实测通过；独立头文件拆分仍属规划项）。

**R3-mapping 约束与验证依据**

| Wang 构造 | C++ 目标 |
|---|---|
| 模块 | 一组 `.cpp` / `.h`，命名按模块路径 |
| `class` / `struct` / 方法 | C++ class + 成员函数，`self` 为参数向量第 0 位，元数据进静态注册表 |
| 函数 | 文件内 `static WValue fn_<key>(std::vector<WValue>)` |
| 注解 | 编译期写入静态注解注册表，供反射查询 |
| 容器 / `json` / `yaml` | `wang_rt` 包装类型与动态值 |
| 原始类型 | 固定位宽整型 / `float` / `double` / `std::string` |

- 依据：`crates/wang-core/src/checker.rs`（`FnDef`、`StructDef`、`GlobalDef`、`Reflection`）、`crates/wang-core/src/codegen.rs`（`function` / `expr` / `metadata` 分支）；结构体全限定键（`m0::Vec2`）映射为生成函数名的 sanitize 段，注解参数字符串化规则见 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md) R1。

### Requirement: R4-semantic-parity — 解释器/AOT 输出逐值一致与 diff 验收 [implemented]（有验收方式）

同一 `.wang` 在解释器与 AOT 产物下，确定性 stdout、退出码 MUST 逐字节一致；回绕规则、容器插入序、字符串插值、JSON/YAML 序列化文本、浮点显示格式 MUST 对齐解释器 `value.rs::display` / `format_float`。

#### Scenario: R4-semantic-parity 场景
- **Given** `examples\tour.wang`（List/Map/Set/Queue/json/yaml）与 `hello.wang`、`class.wang`，**When** 两端各跑一次并 `diff`，**Then** 输出逐行一致、退出码 `0`（本机实测 MATCH）。

**R4-semantic-parity 约束与验证依据**

- 依据：`crates/wang-core/src/interp.rs`（语义基准）、`crates/wang-core/src/codegen.rs` + `wang2cpp_runtime.hpp`（AOT 对齐实现）、`crates/wang-cli/src/main.rs`（`wang run` / `wang build` 入口）
- 探测命令对（包根执行）：
  ```
  target\debug\wang.exe run examples\tour.wang > tour.interp.txt
  target\debug\wang.exe build examples\tour.wang --target native -o build-aot
  build-aot\tour.exe > tour.aot.txt
  diff tour.interp.txt tour.aot.txt
  ```
- 约束：时序输出（`Time.NowMs`、随机数）与 `go` 协程行序（线程调度）不参与逐字节 diff。GC 口径见下“后端区分”：解释器 S0 已拆除收集器，wang2cpp 遗留 trial-deletion 待对齐拆除，Cranelift 无 GC 符号。

> **后端区分（GC 语义，S0 后）**：
> - **解释器（`--backend vm`）**：引用计数即时回收无环垃圾；trial-deletion 循环收集器、4096 分配阈值自动清扫、`gc.collect` 内置函数均已移除；环引用为设计内泄漏。
> - **wang2cpp（C++17 内嵌运行时）**：仍保留旧 `w_gc_collect` trial-deletion 实现，属 **`[blocked]` 待对齐遗留**，本轮未改动其行为；不得再登记为“与解释器一致的循环回收”，待后续切片拆除。
> - **Cranelift `wang-aot`**：走 bump arena / 所有权模型，**没有 tracing GC**，不扫描引用、不做 mark-sweep、不移动存活对象；`wang_gc_collect` 桩与 Runtime 接线已删除，产物中不出现 collector 符号；环回收语义不适用。
> - `examples\gc.wang` 新口径只打印可达对象字段数与无环容器长度，不再打印收集槽位数；旧 `cycle collected` 输出已废弃。

### Requirement: R5-feature-matrix — AOT 特性支持子集 [implemented]（子集实测；未落地项见表内标注）

AOT MUST 按下表区分已实现与未支持的特性，不得把解释器独有功能宣称为原生支持。

#### Scenario: R5-feature-matrix 场景
- **Given** 调用 `Reflect.Fields("Player")` 的 `examples\class.wang`，**When** AOT 运行，**Then** 经静态注册表返回与解释器相同的字段名数组。

**R5-feature-matrix 约束与验证依据**

| 特性 | AOT 状态与处理 |
|---|---|
| 原始类型 / 算术 / 控制流 / 字符串插值 | [implemented] 原生代码 + `w_concat`（hello/class/tour 实测） |
| 容器 `List/Map/Set/Queue` | [implemented] `wang_rt` 包装类型（tour 实测） |
| `json` / `yaml` 动态值 | [implemented] `wang_rt` 动态值，保留动态访问（tour 实测） |
| 注解与 `reflect.*`（kind/fields/annotations/has/get/field_*） | [implemented] 静态注册表 + 内嵌运行时（class 实测） |
| class 字段与方法（隐式 `self`） | [implemented] 成员函数（class 实测） |
| `interface` / `implements` | [implemented] 每接口方法生成 `if (recv.cls == ...)` 分派助手；`examples\interface.wang` AOT 输出与解释器一致 |
| 官方日志 `log.*` | [implemented] console + file + 滚动 + JSON Lines；`examples\logging.wang` AOT 输出与解释器一致 |
| `wang func` 协程 | [implemented]（基础）固定 M:N 工作线程池，无取消（coroutine 实测） |
| GC 循环回收 | **解释器 [removed]**：收集器/阈值/`gc.collect` 已拆，环为设计内泄漏。**wang2cpp [blocked]**：遗留 `w_gc_collect` trial-deletion 待对齐拆除。**Cranelift `wang-aot` [removed]**：无 collector 符号、无 `wang_gc_collect` 桩，环回收不适用（见上“后端区分”） |
| 进程内热更 / AOT 侧 `.wanglib` 补丁 | [partial] Cranelift `build-bin` 默认把 `wang_host` 嵌入可执行文件并装载/监听 `.wanglib`；wang2cpp 路径仍使用伴随 `wang_host` 运行时。签名/活跃帧保护待补（解释器侧见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R6/R7） |
| async/await | [implemented]（语法 + 确定性同步求值）；无分配状态机/调度器 [planned] |
| Wasm 目标 | [implemented] 见 [`../wasm-target/spec.md`](../wasm-target/spec.md) |
| net / ws / fs | [implemented] `fs` 部分绑定宿主文件系统；`net.*` / `ws.*` 已内置 C++ socket 与 WebSocket（`ws://`）；`wss://`/TLS 显式报错，不静默成功 |
| http / uuid / crypto / compress | [implemented]（TLS 边界）`http://` GET/POST、字面量端口 `Http.Serve`、UUID、SHA-256/512、HMAC、Base64/Hex、stored DEFLATE；`https://` 显式拒绝 |
| `extern fn` 宿主绑定 | [planned] 当前生成抛 `extern function ... is not supported by wang2cpp` |

- 依据：`crates/wang-core/src/value.rs`、`builtins.rs`、`codegen.rs`、`wang2cpp_runtime.hpp`；表中 `[planned]` 项 MUST 显式标注，禁止默认静默跳过。

### Requirement: R6-acceptance — 七示例 AOT 验收命令清单 [implemented]（截至 2026-12-06 23:05 构建实测）

验收 MUST 可命令行复现：七个基线示例各做一次 AOT 构建并运行产物，与解释器输出对比；hello/class/tour/gc/interface/logging 逐字节一致、coroutine 仅校验确定性部分即为通过。`wang build-cpp <path> -o <dir>` 与 `wang build <path> --target native -o <dir>` 等价，命令清单二选一。`wang build-bin` 的运行时内嵌包不参与本验收。

#### Scenario: R6-acceptance 场景
- **Given** 上述四个示例，**When** 各自构建 AOT 产物并与 `wang run` 对比，**Then** hello/class/tour 逐字节一致、退出码 `0`；coroutine 退出码 `0`，输出内容集合一致。

**R6-acceptance 约束与验证依据**

- 依据：`crates/wang-cli/src/main.rs`（`build-cpp` / `build` 参数：`--target`、`-o`、`--emit-cpp`）；探测命令清单（包根执行；每行一个示例：解释器 → AOT 构建并运行产物）：
  ```
  target\debug\wang.exe run examples\hello.wang; target\debug\wang.exe build-cpp examples\hello.wang -o build-aot; build-aot\hello.exe
  target\debug\wang.exe run examples\class.wang; target\debug\wang.exe build-cpp examples\class.wang -o build-aot; build-aot\class.exe
  target\debug\wang.exe run examples\coroutine.wang; target\debug\wang.exe build-cpp examples\coroutine.wang -o build-aot; build-aot\coroutine.exe
  target\debug\wang.exe run examples\tour.wang; target\debug\wang.exe build-cpp examples\tour.wang -o build-aot; build-aot\tour.exe
  ```
- 约束：不得以“编译通过”作为唯一标准，MUST 双跑对比输出。本机 22:10 前实测：tour 的 `tour.exe` 输出与解释器 7 行一致；hello/class/tour 逐字节一致、coroutine 两端跑通，行序随调度变化。

### Requirement: R7-aot-gate — AOT 构建纳入 CI 门禁 [implemented]

CI 流水线 MUST 对基线集执行 AOT 构建，并把 AOT 产物输出与解释器输出做 diff，diff 为空才通过。

- 依据：`.github\workflows\ci.yml` 的 `aot` 作业；release CLI 构建后跑 hello/class/tour/gc/interface/logging，coroutine 做排序集合比对。
- 约束：CI 需具备 C++ 编译器（ubuntu `g++`）；logging 去掉 ISO 时间戳后 diff；协程行序不确定，MUST 排除调度相关输出。
#### Scenario: R7-aot-gate 场景
- **Given** 推送触发 CI，**When** `aot` 作业运行，**Then** 七个样例均构建 AOT 产物；六个确定性样例 stdout 逐字节一致，coroutine 事件集合一致；任一差异作业失败。

### Requirement: R8-build-bin-backend — `build-bin` 双后端、结构化错误与禁止静默降级 [implemented]（2026-12-07 本机实测）

`wang build-bin` MUST 提供两条互斥后端：**native**（Cranelift 发射目标文件 + 宿主工具链链接原生可执行文件）与 **vm**（当前运行时副本 + 尾部 `.wanglib` 载荷 + 固定 trailer，解释执行）。后端选择经 `--backend auto|native|vm`，默认 `auto`。

#### Scenario: R8-build-bin-backend 场景
- **Given** 一个仅用 native 子集的 `.wang`，**When** `wang build-bin <file>`（默认 auto），**Then** 产出 native 可执行文件，stdout 与 `wang run` 逐字节一致。
- **Given** 源码使用 native 不支持的特性（如 `class`/容器），**When** native 构建，**Then** 返回 `UnsupportedFeature`，`is_degradable_to_vm() == false`，CLI 显式报错且不生成 vm bundle。
- **Given** 机器上找不到 C 工具链，**When** `auto` 后端构建，**Then** 报 `ToolchainMissing` 并带修复建议；仅此类错误允许降级 vm bundle。

**R8-build-bin-backend 约束与验证依据**

- 错误分类：`wang-aot` MUST 返回结构化 `AotError`（`AotErrorKind`：`UnsupportedFeature` / `ToolchainMissing` / `ToolchainFailure` / `Config`），MUST 提供 `is_degradable_to_vm()`、`kind()`、`suggestion()`；分类基于类型而非错误文本匹配。
- 降级规则：只有 `ToolchainMissing` / `ToolchainFailure` 允许在 `auto` 后端下降级到 vm bundle；`UnsupportedFeature` 与 `Config` MUST 显式失败，禁止藏进解释器包。`--backend native` 一律不降级；`--backend vm` 跳过 native 直接打包。
- 工具链探测（Windows）：`WANG_MSVC` 环境变量（`vcvars64.bat` 或 VS 根目录）→ vswhere → 默认 VS 2022/2019 安装根；缺失时错误文本 MUST 给出可执行修复（安装「Desktop development with C++」工作负载，或设置 `WANG_MSVC` 的具体命令）。
- vm bundle MUST 独立于工具链：构建与运行都不调用编译器/链接器，不依赖同目录运行时文件；`bundle.rs` 单测覆盖载荷往返、损坏/零长度 trailer、bundle 套 bundle、同路径拒绝。
- 依据：`crates/wang-aot/src/lib.rs`（`build_bin` / `AotError` / `find_vcvars`）、`crates/wang-cli/src/bundle.rs`（`write_bundle` / `read_payload`）、`crates/wang-cli/src/main.rs`（`--backend` 分流，CLI 车道所有权）。
- 实测：本机 VS2022 已装、`cl` 不在 PATH；`hello.wang` native 产物 stdout 与解释器逐字节一致（`hello wang, total = 10`，diff 为空）；`tour.wang` 在 native 报 `UnsupportedFeature` 且不产出 bundle；假 `CXX`/`CC` 下 `--backend vm` 打包并运行正常。

### Requirement: R9-native-link-no-cc — 不经 C 编译器的 native 链接路径 [blocked]

目标是在没有 MSVC/`cl` 的机器上链接出 native 产物。三条候选路径均已评估，本轮均未落地，MUST NOT 写成已支持：

#### Scenario: 评审未落地的链接方案

- **WHEN** 评审未落地的链接方案
- **THEN** 不把候选方案标记为已支持。

**R9-native-link-no-cc 约束与验证依据**

1. **发布期预编译 `runtime_<target>.o` 内嵌**（`include_bytes!`）：基础运行时目标文件本机实测 0.05 MB，体积可行；但任务 thunk 为每程序生成的 C 胶水，无法预编译；且需为全部发布目标携带预编译对象并对齐 ABI。阻塞：thunk 重构 + 二进制资产入库责任。
2. **自带 `lld-link`**：rustup 内 `gcc-ld/lld-link.exe` 0.32 MB 实测为 wrapper shim，脱离 `rust-lld.exe`（116.91 MB）即启动失败；独立 LLVM `lld-link` 需另行 vendoring。残留依赖：MSVC CRT 与 Windows SDK 导入库仍须在 `LIB` 路径上。阻塞：vendoring 决策 + SDK 依赖未消。
3. **复用 rustc 自带 `rust-lld`**：实测 116.91 MB（122,592,768 字节），不可内嵌；同样依赖 MSVC/SDK 导入库。体积不可接受，排除。

- 降级方案：保持现状（用户机 C 编译器编译 runtime，缓存复用）；无工具链需求时走 vm bundle。重新启用本路线前，须先解决 thunk 发射方式与跨目标对象分发，并补实测体积与链接验证。

### Requirement: R10-cranelift-hex — Cranelift 子集内的 hex 编解码 [partial]（2026-12-08 本机实测）

Cranelift `build-bin` / `build_test_bin` 后端 MUST 支持纯标量字符串内建 `Crypto.HexEncode(string) -> string`（小写 hex）与 `Crypto.HexDecode(string) -> string`；二者经 `runtime.c` 的 `wang_hex_encode` / `wang_hex_decode` 实现，不引入类型系统改动。

#### Scenario: R10-cranelift-hex 场景
- **Given** 一个仅调用 `Crypto.HexEncode` / `Crypto.HexDecode` 的 `@test`，**When** 经 `wang test --native` 构建运行，**Then** 标量往返结果与解释器一致，退出码 0。

**R10-cranelift-hex 约束与验证依据**

- 依据：`crates/wang-aot/src/lib.rs`（`Runtime.hex_encode/hex_decode` 声明与 `builtin_call` 分支）、`crates/wang-aot/src/runtime.c`（`wang_hex_nibble` / `wang_hex_encode` / `wang_hex_decode`）。
- 实测：`Crypto.HexEncode("foobar") == "666f6f626172"`、`Crypto.HexDecode("666f6f626172") == "foobar"`、`hex_encode("") == ""`，native 测试二进制退出 0。
- 已知差异（`[partial]` 原因）：native 解码器遇到非法 hex 字符时跳过该字节对；解释器 `Crypto.HexDecode` 对非法输入返回诊断错误。标量合法输入两端一致。
- 边界：仅字符串入参；非字符串参数构建期报 `UnsupportedFeature`。其余 crypto 内建（sha/hmac/base64/pbkdf2 等）在 Cranelift 子集内仍未支持。

### Requirement: R11-in-tree-linker — wang 自研静态链接器 [partial]（Win x64 hello 切片已跑通；其余目标 blocked）

目标：目标机不装 MSVC / cc / Rust，产物不含 cgo / C++ / Rust 依赖；可执行文件由 wang 自己链接，覆盖 Windows x64/ARM64、Linux x64/ARM64（musl）、macOS x64/ARM64。链接器 MUST 不 shell out 到 `cl`/`cc`/`lld`/`link`，不得静默降级；内部缺陷归 `AotErrorKind::LinkerInternal`，**不可降级 VM**。

#### Scenario: R11-in-tree-linker 场景（目标）
- **Given** 干净 PATH（无 `cl/cc/rustc/lld`）与一个 native 子集 `.wang`，**When** `wang build-bin <file> --backend native --no-plugins`，**Then** wang 自链接产出原生 exe；`hello` 已逐字节一致；`tour/gc` 待类型系统放开后验证。

**R11-in-tree-linker 约束与验证依据**

- 依据：`crates/wang-aot/src/linker/mod.rs`（`self_link(code_obj, exe, target)` 入口；Win X86_64 → COFF，Linux X86_64 → ELF 写出器，其余 `UnsupportedFeature`；`WANG_AOT_CC=1` 保留旧 cl 调试开关）；`coff.rs`（N 个 COFF obj 列表、节映射 `.text/.rdata/.data/.pdata/.xdata/.reloc/.idata`、COMDAT 同名去重、长名字符串表、按 DLL 分组导入 kernel32/ws2_32/user32、`ADDR64/ADDR32NB/REL32/REL32_1..5/SECREL/SECTION` 重定位、`.reloc` DIR64、PE32+ 头合成、内建 libcall 本地桩）；`elf.rs`（ELF64 静态写出器 + 直 syscall 演示）；`macho.rs`（Mach-O 64 x86_64 骨架）；`crates/wang-aot/src/lib.rs`（`LinkerInternal` 变体与 `linker_internal()` 构造器；`link()` 顶部按环境与目标路由 `self_link`）。
- 链接正确性不变量（2026-12-08 修复并回归）：输入节声明的 `IMAGE_SCN_ALIGN_*` 必须落在合并后的 chunk 边界上（否则 MSVC `.text$mn` / `.rdata` 贡献错位，运行期 AV）；折叠进 `.data` 的 `.bss` 贡献各自保留自己的 span，不得共用同一偏移；`.reloc` 每块的 `SizeOfBlock` 必须包含 4 字节尾部填充（loader 按它前进，漏算会让后续块全部失步、静默丢弃剩余基址重定位）；COFF 把 addend 写在被重定位字段里，`ADDR64/ADDR32/ADDR32NB/REL32*/SECREL` 都必须把它折进符号值（`.pdata` 的 `EndAddress = func + size`、静态数组元素 `sym + index * stride` 都依赖它）；`REL32_N` 从字段末尾再过 N 字节起算（`cmp byte ptr [rip+d], imm8` 到 P+5、`mov qword ptr [rip+d], imm32` 到 P+8）；`.pdata` 必须按 `BeginAddress` 升序（OS 二分查找）。以上各有 `crates/wang-aot/src/linker/coff.rs` 的 `reloc_fixup_test` 单测覆盖。
- 已验证（2026-12-08）：Win x64 干净 PATH 下自链 hello 输出 `hello wang, total = 10`、退出 0；多 obj 列表（code + runtime + 重复 runtime 去重）运行通过；`cargo test -p wang-aot` 12 passed（含 4 个链接器回归单测）；`build-bin` 三段 probe（纯输出 / 无循环 / 带循环）× plugins on/off 共 6 个产物各连跑 25 次全绿、输出逐次一致；产物结构校验 `build/peverify.py` 确认 `.reloc` 块按 `SizeOfBlock` 恰好走完整个目录且页有序、`.pdata` 全部 `BeginAddress < EndAddress` 且升序。Linux x86_64 静态 ELF 演示在云主机实跑 `wang elf static ok`、退出 0，`file` 标 `statically linked`；Mach-O x64 骨架被 `file` 识别为 64-bit x86_64 executable（未执行）。
- Windows x64 PE 镜像策略：固定 `0x400000` + `RELOCS_STRIPPED`，不设置 `DYNAMIC_BASE`。默认保留 ADDR64 目录记录（不覆盖 ADDR32，不能依赖其重定位），`WANG_AOT_RELOC=off` 关闭目录。生成目录时按实际内容设置节长，不得与导入表重叠。
- 切片边界：`tour.wang`/`gc.wang`/`interface.wang`/`logging.wang` 在 native **代码生成阶段**即被类型系统拒绝（struct/class/List/Map 等），不是链接器阻塞；链接器当前只覆盖标量 + 字符串的 hello 子集。plugins-on 产物的 `wang_plugin_bootstrap` 由 freestanding 桩返回 -1 交回 main，宿主提取/加载未实现。
- 待实现组件：Cranelift ELF 对象读取与 `R_X86_64_PC32/PLT32/64`、AArch64 对应项；Mach-O `X86_64_RELOC_*` / `ARM64_RELOC_*` 与真实装载段校验；Linux freestanding syscall 运行时 obj；ARM64 PE/ELF/Mach-O。
- 落地顺序：Windows x64 固定基址切片已跑通；Linux x86_64 ELF 写出器 + syscall 演示已实跑；ARM64 与 macOS 按阻塞清单逐项补。本机/云主机无 macOS、无 ARM64 硬件与 qemu-aarch64，跨目标结论须以 CI 实测为准，禁止伪造。
- 关联阻塞：每程序生成的 C thunk 须改由 Cranelift 直接发射成第二个目标文件（见 R9 阻塞点 1），否则 `Task.Launch` 程序仍需 C 编译。

### Requirement: R12-freestanding-runtime — 运行时去 CRT [partial]（Win x64 hello 子集，已端到端验证）

原生运行时 MUST 不链接任何 libc/CRT/导入库：内存走平台原语（Windows `VirtualAlloc/VirtualFree`；Linux `mmap/munmap`；macOS `mmap`）；IO 走 `WriteFile` / `write` 系统调用；线程与同步在 Linux 用 `clone`+`futex`（macOS 方案待补）；入口自写启动桩（`mainCRTStartup` / `_start`），不依赖 CRT 启动代码。运行时源文件不得出现 `<stdio.h>`/`<stdlib.h>`/`<pthread.h>`/`<dlfcn.h>` 等 CRT 头。

#### Scenario: R12-freestanding-runtime 场景（目标）
- **Given** 自链接产出的 native exe，**When** 检查其导入依赖，**Then** Windows 仅导入 kernel32/ntdll 若干函数与 msvcrt 数学入口（`sqrt/sin/cos/...`，见 R13）；Linux/macOS 无动态库依赖；运行时不调用任何 CRT 启动例程。

**R12-freestanding-runtime 约束与验证依据**

- 现状：`crates/wang-aot/src/runtime.c` 以 `WANG_FREESTANDING` 编译开关分两支；freestanding 分支不 include 任何 CRT 头，含 `VirtualAlloc` bump/arena 分配（替换 hello 所需字符串/装箱/列表头分配路径，未覆盖路径须显式报错）、`GetStdHandle`+`WriteFile` 的 `Io.Println/print`、手写 `memcpy/memset/strlen`、自写 `mainCRTStartup`（调 `main` 后 `ExitProcess`）；channel/task/token/now/sleep/test_run/hex 为 no-op 桩；`wang_plugin_bootstrap` 返回 -1（无宿主处理，交回 main）。CRT 分支（`!WANG_FREESTANDING`）保留原 `malloc/stdio/mem*/pthread` 实现供旧 cl 链路。
- 已验证：freestanding obj 由 `scripts/build-aot-runtime.ps1` 固定参数可复现编译（`/Brepro`，两次构建 SHA256 一致），构建期经 `build.rs` 扫描 `assets/` 内嵌；obj 不入库（`git rm --cached` + `.gitignore`），缺失时链接期报修复命令、不回退 link.exe/VM。经 R11 自研链接器产出的 hello exe 端到端运行输出 `hello wang, total = 10`、退出 0。
- 边界：插件段（`dlopen`/`GetProcAddress`/自解析 trailer）随链接器二期；Linux `mmap` 堆 / `write` syscall / `clone`+`futex`、macOS 方案尚未落地；跨目标 obj 须 CI 按 target 分表预编译。

### Requirement: R13-cranelift-math-list-join — Cranelift 子集内 `math.*` 浮点函数与 `List<string>.join` [implemented]（2026-12-10 本机实测）

Cranelift `build-bin` / `build_test_bin` 后端 MUST 支持解释器已暴露的 `math.*` 浮点函数：`Math.Abs` / `Math.Sqrt` / `Math.Floor` / `Math.Ceil` / `Math.Round` / `Math.Sin` / `Math.Cos` / `Math.Tan` / `Math.Exp` / `Math.Log` / `Math.Atan2` / `Math.Pow` / `Math.Min` / `Math.Max`；入参按解释器口径转 double，返回浮点。`List<string>.join(sep)` MUST 用分隔符拼接元素。

#### Scenario: Player 投影矩阵与布尔槽位

- **WHEN** 原生玩家使用 Math.Pi()、Math.Tan 和整数字面量构建投影，比较从容器读出的 bool 与字面量
- **THEN** Cranelift MUST 返回与解释器一致的双精度常量、数值及布尔结果；布尔比较不得因 i64/i8 槽位宽度不同而无法验证。

#### Scenario: R13-cranelift-math-list-join 场景
- **Given** 一个调用上述 `math.*` 与 `parts.join(", ")` 的 `@test`，**When** 经 `wang test --native` 构建运行，**Then** 结果与解释器一致，退出码 0。
- **Given** 调用 `Math.Random` 的程序，**When** native 构建，**Then** 返回 `UnsupportedFeature`，不产出 VM 包。

**R13-cranelift-math-list-join 约束与验证依据**

- 依据：`crates/wang-aot/src/lib.rs`（`Runtime` 字段声明、`builtin_call` 浮点分派与 IR 实参类型转换、`list_method` 的 `join` 分支）；`crates/wang-aot/src/runtime_types.c`（`wang_math_*` 包装、`wang_list_join` 一次性预分配线性构造）；`crates/wang-aot/src/linker/coff.rs`（math 符号映射 `msvcrt.dll`）。
- 实测：同一份 `.wang` 解释器与 `build-bin --backend native` 产物 stdout 逐字节一致；`math.test.wang` 两个用例在解释器与 `--native` 均通过。解释器套件 `230 passed, 1 skipped, 0 failed, 231 total`；native 套件 `230 passed, 0 failed, 0 unsupported, 39 file(s)`。
- 性能：640×360 级（691200 字节对）：预热后稳态直拼 `"00"` ×691200（约 1.38 MB）native 约 124–168 ms，list+join 拼 1.32 MB hex 约 458–494 ms（debug CLI；冷启动首跑偏高），线性无 O(n²) 退化；join 一次性预分配总长度，不做反复增长拼接。
- 边界（仍显式报错，不静默回退解释器）：`Math.Random` 在 Cranelift 子集内不支持；`Math.Asin` / `Math.Acos` / `Math.Hypot` 解释器未暴露，AOT 显式报 unsupported。整数内建 `Math.Iabs` / `Math.Imin` / `Math.Imax` 由整数比较/取绝对值代码生成分支支持。非 `List<string>` 元素的 display 拼接不在本 R 范围。

### Requirement: R14-native-args — native 产物 `Os.Args()` 命令行透传 [implemented]（2026-12-10 Windows x64 本机实测）

`Os.Args()` MUST 暴露传给脚本/产物的参数，不含启动器可执行文件。解释器进程 argv 为 `[wang.exe, script.wang, ...]`，`Os.Args()` 取 `skip(2)`；native AOT 产物进程 argv 为 `[product.exe, ...]`，`Os.Args()` 取 `skip(1)`。两条口径都排除启动器，剩余参数个数与内容一致。

#### Scenario: R14-native-args 场景
- **Given** `examples/args_smoke.wang` 以 `--mode bench` 启动，**When** 分别经解释器与 native 产物运行，**Then** 两边 `argc` 与每个 `argv[i]` 逐值一致。
- **Given** 一个不转发任何参数的 `@test` 调 `Os.Args()`，**When** 经 `wang test --native` 构建运行，**Then** 不 panic，返回空或元素为 string 的 List。

**R14-native-args 约束与验证依据**

- 依据：`crates/wang-core/src/host.rs`（`StdHost::new()` 收集 `std::env::args().skip(2)`）；`crates/wang-aot/src/runtime_types.c`（`wang_os_args`：Windows freestanding 经 `GetCommandLineA` 引号感知重解析命令行、丢弃 token 0；其余 lane 返回空列表）；`crates/wang-aot/src/lib.rs`（`Sys.OsArgs` 路由到 `wang_os_args`）。
- 实测：`examples/args_smoke.wang` 解释器 `wang run -- --mode bench` 与 `build-bin --backend native` 产物 `args_smoke.exe --mode bench` 均输出 `argc=2`、`argv[0]=--mode`、`argv[1]=bench`；裸跑均 `argc=0`。`os.test.wang::args_is_string_list` 在解释器与 `--native` 下只断言“返回 List、元素可读为 string”，不依赖外部传参。
- 边界：Windows freestanding 命令行经 ANSI 命令行重解析，非 ASCII 参数按 ANSI 基线处理；Linux/macOS freestanding 命令行捕获未接线，native 产物此时返回空列表，随对应启动链路落地。CLI 侧 `wang run script.wang --mode x` 仍须写 `-- --mode x` 透传（parity gap，见 `docs/os.md`）。

### Requirement: R15-extern-unbound — 未绑定 `extern fn` 显式报错，禁止零值桩 [implemented]（2026-12-10 Windows x64 本机实测）

native 后端遇到一个未被宿主绑定的 `extern fn` MUST 在编译期（调用点）显式报错，错误文本携带函数名；不得把该声明编译成返回 `0`/空值的桩，也不得在运行期静默给零值兜底。这与解释器（`extern function `<name>` is not bound by the host`）和 wang2cpp（调用时抛异常）对齐。

#### Scenario: R15-extern-unbound 场景
- **Given** 一个声明未绑定 extern 并在 `main` 中调用它的程序，**When** native 构建，**Then** 构建失败，错误信息含该 extern 函数名，不生成零值兜底产物。

**R15-extern-unbound 约束与验证依据**

- 依据：`crates/wang-aot/src/lib.rs` 调用分派 `Res::Fn { is_extern }` 分支先判 `is_extern` 并返回 `extern function `<name>` is not bound by the host`；`declare_functions` / `compile` 跳过 extern 声明，避免零返回桩。
- 实测：`build/parity/src/r02_extern.wang`（声明 `extern fn native_add` 并直接调用）`build-bin --backend native` 退出码 1，输出 `native AOT backend failed: extern function `native_add` is not bound by the host`，不产出可执行桩。Rust 回归用例 `extern_unbound_fails_with_function_name` 断言错误文本含函数名与未绑定原因。
- 边界：仅覆盖直接调用；以函数值（`FnRef`）形式传递未绑定 extern 的路径尚未单独拦截。

### Requirement: R16-task-join — native `Task.Join()` 完成语义与解释器对齐 [implemented]（2026-12-10 Windows x64 本机实测）

`Task.Join()` MUST 阻塞到任务结束，然后按“完成且未取消”返回 `true`，被取消才返回 `false`；不得恒返 `false`。join 返回后主任务读到的共享状态（经通道传递）必须可见。

#### Scenario: R16-task-join 场景
- **Given** 一个 spawn 后向通道发送共享值的任务，**When** 主任务 `receive` 后 `join()`，**Then** join 返回 `true`，通道收到的值与解释器一致。

**R16-task-join 约束与验证依据**

- 依据：`crates/wang-aot/src/runtime.c` `wang_task_join`：`WaitForSingleObject` 等待线程结束后，返回 `done && !cancelled && !token-cancelled` ? 1 : 0；解释器 `builtins.rs::task_join` 等待 `done` 后返回 `!flag`（取消标志）。
- 实测：`build/parity/src/p15_channel.wang` 与 `crates/wang-core/stdlib/tests/task.test.wang::launch_join_completes_and_state_visible`：worker 经通道发送 41，join 后 `value=41 joined=true`，native 复测 3/3 一致，解释器同值。
- 边界：取消语义（token 轮询）在 freestanding 段为既有部分实现；join 不复制任务返回值，只报告完成状态。

### Requirement: R17-module-globals — native 顶层 `var`/`let` 模块级全局对齐解释器 [implemented]（2026-12-10 Windows x64 本机实测）

native MUST 在入口前初始化模块全局槽，函数间共享顶层变量及对象。

#### Scenario: R17-module-globals 场景
- **Given** 顶层 `var counter = 0` 与 `fn bump() { counter += 1 }`，**When** main 连续调用 3 次后读取，**Then** native 与解释器都得到 `3`。
- **Given** 顶层 `var table = List.New()`，一个函数 push、另一个函数读长度，**When** 两端运行，**Then** 长度一致且读到的是同一容器。

**R17-module-globals 约束与验证依据**

顶层 `var` 是模块级可变全局，跨函数调用持久；顶层 `let` 持有的对象在 native 下与解释器一致地共享同一实例（可对其调用可变方法）。native 必须为每个全局分配一个 8 字节槽位，在**装载期**按解释器排序口径（key 排序）一次性求值 initializer 并落槽；用户代码（`main` / 测试用例）运行前初始化完成。禁止首次访问时懒初始化——那会让两个执行面在“初始化副作用顺序 / 容器是否每次重建”上分叉。

- 依据：`crates/wang-aot/src/lib.rs`：`global_slots`/`global_defs`/`global_data` 收集全局并声明可写数据块；`emit_global_init` 生成 `__wang_global_init`，在 main 与测试入口之前调用；`global_load`/`global_store` 经槽位读写；`Stmt::Assign` 的 Ident 分支识别 `Res::Global` 并写槽。解释器侧 `interp.rs` 装载期按排序求值 initializer 写入 `globals` map，读/写均查该 map。
- 实测：
  - 计数器：`var counter = 0`，`bump()` 内 `counter += 1`，main 调 3 次，解释器与 native 均输出 `3`。
  - 容器：`var table = List.New()`，一个函数 push、另一个函数读 `Len()`，两端均为 `2`；槽位持有同一容器句柄，访问不重建容器。
  - 性能：256 项查表、100 万次 `table.get(k % 256)`，debug 构建解释器 `acc=127500000 ms=4274`，native `acc=127500000 ms=4`（同一 acc 证明读到的是持久表，不是每次新建空容器）。
- 回归：`crates/wang-core/stdlib/tests/global.test.wang::mutable_global_persists_across_calls`、`container_global_shared_across_functions`，解释器与 `--native` 均通过。
- 边界：`hot` 全局在模块重载时保留旧值的语义属解释器热更路径；native 单进程一次性装载，未实现按模块增量替换。initializer 引用尚未求值的后置全局时，顺序与解释器排序口径一致。

### Requirement: Windows-cpp-paths — MSVC 产物路径
编译器 MUST 将 -o 中的正斜杠转为 Windows 路径分隔符，再启动批处理。不得破坏 UNC 或把扩展路径前缀传给工具链。

#### Scenario: 相对输出目录
- **WHEN** 在 Windows 执行 build-cpp examples/hello.wang -o build/app
- **THEN** 生成 build/app/hello.exe，不把 build 作为命令解析。

### Requirement: R18-signed-boundaries — 有符号 64 位整数边界
原生后端 MUST 对 int/int64 表达式按解释器的 64 位补码回绕，使用精确整数比较，不得触发宿主除法异常。

#### Scenario: 溢出与精确比较
- **WHEN** m 为 -9223372036854775808
- **THEN** m / -1、-m 和 m * -1 均为 m，m % -1 为 0，且 m < m + 1，m != m + 1。

#### Scenario: 除数为零
- **WHEN** 执行整数除法或取余且除数为零
- **THEN** 报告 division by zero；独立程序输出诊断到 stderr 并退出 1，native 测试记录失败而非终止整个测试进程。

### Requirement: R-bootstrap-parity — 缓冲消费者的 AOT 一致性
宿主 Cranelift 与 wang2cpp MUST 与 VM 一致：普通字段及下标赋值先求右侧值，再按顺序求接收者和下标；方法调用先求接收者再求实参。wang2cpp 的字符串 Len、Substr、IndexOf 与空分隔符 Split 按 Unicode 标量而非 UTF-8 字节处理。

#### Scenario: 有副作用的下标和多字节文本
- **WHEN** 以记录调用次序的方法作为缓冲区、下标、右侧值，并在汉字、补充平面字符之后取子串和索引
- **THEN** 普通赋值记录 312，显式 Set 记录 123，第三个字符的索引为 2，所有后端结果一致。

#### Scenario: 子串参数无效
- **WHEN** 宿主执行 Substr 且起点或长度为负数，或起点大于字符总数
- **THEN** VM、Cranelift、wang2cpp MUST 报相同原因并以非零码退出，不得返回自动纠正的子串；起点等于字符总数合法，超长截到末尾。

### Requirement: R-array-parity — 数组、列表与自举消费者
Cranelift 与 wang2cpp MUST 支持字符串数组 Join 操作，浮点和布尔元素的 Pop 与 Remove 恢复实际类型。数组和列表的越界读写、Insert、Remove 及空 Pop 不得用零值或无操作代替运行时错误。

#### Scenario: 删除元素与数组连接
- **WHEN** 字符串 Split 后 Join，或取出浮点数及布尔元素
- **THEN** native 及 C++ 产物与解释器一致，不退回 VM。

#### Scenario: 无效索引拒绝
- **WHEN** 下标越界、在长度以外插入、取空集合尾项
- **THEN** 各后端非零退出，并报告越界或空集合。

### Requirement: Native UTF-8 string ordering
Freestanding Windows native comparisons SHALL order strings lexicographically by unsigned UTF-8 bytes and then length, including embedded zero bytes, like the interpreter and hosted runtime.

#### Scenario: Comparing multilingual strings
- **WHEN** a native program compares "本" with "z", a prefix with a longer string, and two strings differing after an embedded zero
- **THEN** all three comparisons agree with the interpreter

### Requirement: Empty string replacement parity
The native and C++ backends MUST follow the interpreter for string.Replace with an empty search string: insert the replacement at both ends and between Unicode scalars without a second pass over inserted text.

#### Scenario: Supplementary character and empty source
- **WHEN** replacing the empty string with ":" in "中🙂" or in an empty string
- **THEN** the results are ":中:🙂:" and ":", respectively.

### Requirement: C++ JSON strings and removal
The C++ backend MUST reject malformed escapes, isolated UTF-16 surrogates, incomplete numbers, trailing input and excessive nesting. It MUST decode Unicode escapes to UTF-8, escape control characters on serialization, preserve the difference between missing keys and explicit null, and implement Json.Remove on paths containing object keys or array positions.

#### Scenario: Escaped key and array removal
- **WHEN** a program reads a string containing a BMP escape and a surrogate pair, removes the preceding null element and looks it up again
- **THEN** the value matches the VM at its new position and no placeholder is substituted.

### Requirement: R12-pe-unwind — 运行时可达性与异常表
Windows 自链 MUST 识别 COFF 关联 COMDAT，保留存活代码所属的 .pdata 与所引用的 .xdata。不得将未使用函数的展开记录作为独立的代码根。保留记录按 BeginAddress 排序并由 PE 异常目录指向有效字节，不含对齐填充。关联节索引越界或有效重定位引用无效节时拒绝链接。

#### Scenario: 死代码在存活代码之前
- **WHEN** 两个分节函数各有展开记录，但前一个不可达
- **THEN** 后一个的展开信息仍指向布局后的正确代码与数据，表中无前一个函数记录。

### Requirement: Extended relocation counts in Windows x64 COFF
The native linker SHALL consume COFF input sections with more than 65,535 relocations without truncation, without interpreting the overflow marker as a symbol reference, and without changing project source, API or the PE image base.

#### Scenario: Large section
- **WHEN** a section sets IMAGE_SCN_LNK_NRELOC_OVFL and NumberOfRelocations is 0xffff
- **THEN** read the 32-bit total record count from the first record, skip that record and retain every real relocation in order

#### Scenario: Legacy section
- **WHEN** the flag is clear
- **THEN** use the ordinary count, including 0xffff, without skipping the first record

#### Scenario: Invalid extended table
- **WHEN** the marker is truncated, inconsistent or extends past the object
- **THEN** fail with an object and section diagnostic before allocating the claimed relocation vector

### Requirement: Ordered binary operands and assignment destinations
Both wang2cpp and Cranelift MUST preserve VM evaluation order and respect resolved module global slots without treating module aliases as object receivers.

#### Scenario: Side effects and short circuiting
- **WHEN** a binary expression calls two functions that mutate the same global
- **THEN** the left result is captured before evaluating the right; a short-circuited boolean expression never calls the skipped operand

#### Scenario: Compound field or index assignment
- **WHEN** executing `base()[index()] += rhs()`
- **THEN** read the old value through base and index, evaluate rhs once, then resolve base and index again in that order for the write; plain assignment only performs the latter two stages

#### Scenario: Imported mutable variable
- **WHEN** an import alias qualifies a public mutable global in a read, assignment or compound assignment
- **THEN** use the checker-resolved module slot, even when a local variable has the same name as that global
