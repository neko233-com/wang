# aot-wang2cpp — 原生编译（wang2cpp）、内嵌运行时与语义对齐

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
| R10-cranelift-hex | Cranelift build-bin 子集内 `crypto.hex_encode` / `crypto.hex_decode` | [partial]（2026-12-08 本机实测标量往返；解码器对非法 hex 静默跳过字节对，与解释器报错有差异） |
| R11-in-tree-linker | wang 自研静态链接器：合并目标文件、解析符号、应用重定位、自写 PE32+/ELF64/Mach-O 头，零宿主链接器 | [partial]（2026-12-08：Win x64 可重定位 PE32+ hello 切片端到端跑通；N obj / 多 DLL 导入 / COMDAT 去重 / 长符号名 / `.reloc` 可重定位；Linux x86_64 静态 ELF 演示云主机实跑 `statically linked`；Mach-O x64 骨架结构识别。ELF obj 读取与重定位、ARM64、macOS 执行仍 `[blocked]`。详见 `docs/aot-cranelift.md` §8.5） |
| R12-freestanding-runtime | 运行时去 CRT：平台原语堆/IO/线程/TLS + 自写启动桩，不链接 libc/CRT/导入库 | [partial]（`runtime.c` 的 `WANG_FREESTANDING` 分支：`VirtualAlloc` bump 堆、`WriteFile` 输出、手写 `memcpy/memset/strlen`、自写 `mainCRTStartup` 启动桩；channel/task/now 与 `wang_plugin_bootstrap`（返回 -1，交回 main）为 no-op 桩；freestanding obj 已内嵌资产并被自链接 exe 端到端验证。Linux/macOS 启动与线程仍 `[blocked]`） |

---

### R1-aot-pipeline — native 构建链路：源码生成 + 宿主编译器出可执行文件 [implemented]（截至 2026-12-06 22:10 构建实测）

`wang build-cpp <path>` 与 `wang build <path> --target native` MUST 走同一链路：从已检查工程生成 C++17 源码，并调用宿主 C++ 编译器（Windows 走 MSVC `cl`，其它平台走 `$CXX`，默认 `c++`）产出原生可执行文件；`--emit-cpp` MUST 仅落盘 `.cpp`，不调用编译器。`wang build-bin` MUST NOT 进入本链路。

- 依据：`crates/wang-cli/src/main.rs`（`Command::BuildCpp` 与 `Command::Build` 的 `"native"` 分支均调 `cmd_build(&path, "native", ...)`）、`crates/wang-core/src/codegen.rs`（`build_native`：`generate` → 写 `.cpp` → 非 `emit_cpp` 时写 `.build.bat`/调用编译器 → 输出可执行文件）
- 探测命令（包根执行）：
  ```
  target\debug\wang.exe build-cpp examples\hello.wang -o build-aot
  target\debug\wang.exe build-cpp examples\hello.wang --emit-cpp -o build-aot
  ```
  `build-cpp` 与 `build --target native` 等价，产出 `hello.exe`（退出码 `0`）；`--emit-cpp` 仅产出 `hello.cpp`，不产生可执行文件。
- 约束：`-o` 缺省包内 `build/`；找不到 vcvars 报 `cannot find Visual Studio vcvars64.bat; install MSVC Build Tools or use --emit-cpp`；编译器失败经 `C++ compilation failed:` 包裹。当前为本地工具链打通状态，MUST NOT 表述为“生产可用/稳定”，跨平台编译器覆盖度仍需逐个验证。
#### 场景
- **Given** `examples\hello.wang`，**When** 执行 `wang build-cpp examples\hello.wang -o build-aot`，**Then** 产出 `hello.exe`，运行输出 `hello wang, total = 10`；带 `--emit-cpp` 时不产生可执行文件。

### R2-target-pipeline — CheckedProject → C++17 + 内嵌运行时 → 编译器 → 可执行文件 [implemented]（截至 2026-12-06 22:10 构建实测）

真实链路：`driver::Build`（`Arc<CheckedProject>` + 文件列表 + 根目录 + 包名）→ `codegen::generate` 生成 C++17 源码，头部内嵌 `wang2cpp_runtime.hpp`（`wang_rt`：动态值 `WValue`、容器包装、JSON/YAML、反射元数据、线程表）→ 宿主编译器把运行时内联实现一并编进可执行文件 → 原生可执行文件。

- 依据：`crates/wang-core/src/driver.rs`（`Build`）、`crates/wang-core/src/codegen.rs`（`RUNTIME` 内嵌头、`metadata` 生成 `w_meta_*` 注册表、`main_wrapper`）、`crates/wang-core/src/wang2cpp_runtime.hpp`（`WValue`、`w_meta_kind/w_meta_fields`、`w_spawn`、内置分派）；`crates/wang-core/runtime/` 为预留运行时目录，当前无独立运行时库文件；探测命令 `target\debug\wang.exe build examples\class.wang --target native -o build-aot`（含反射的 class 工程，产物可运行）。
- 约束：`wang_rt` 以头文件内联方式随 `.cpp` 编译，不依赖外部预编译库；Host 注入点与解释器 [`../interpreter/spec.md`](../interpreter/spec.md) R5 对齐。`extern fn` 当前生成 `throw std::runtime_error("extern function ... is not supported by wang2cpp")`，未绑定宿主函数。
#### 场景
- **Given** `examples\class.wang`（字段、方法、注解、`reflect.*`），**When** 经本链路构建并运行产物，**Then** 反射读取结果与解释器一致（`kind`、`priority`、字段/方法注解均可读出）。

### R3-mapping — 语言构造到 C++ 的完整映射契约 [planned]

映射规则 SHALL 如下；表中基础项已在生成器落地，模块级拆分（独立 `.h`、命名空间划分）等完整契约仍在补齐：

| Wang 构造 | C++ 目标 |
|---|---|
| 模块 | 一组 `.cpp` / `.h`，命名按模块路径 |
| `class` / `struct` / 方法 | C++ class + 成员函数，`self` 为参数向量第 0 位，元数据进静态注册表 |
| 函数 | 文件内 `static WValue fn_<key>(std::vector<WValue>)` |
| 注解 | 编译期写入静态注解注册表，供反射查询 |
| 容器 / `json` / `yaml` | `wang_rt` 包装类型与动态值 |
| 原始类型 | 固定位宽整型 / `float` / `double` / `std::string` |

- 依据：`crates/wang-core/src/checker.rs`（`FnDef`、`StructDef`、`GlobalDef`、`Reflection`）、`crates/wang-core/src/codegen.rs`（`function` / `expr` / `metadata` 分支）；结构体全限定键（`m0::Vec2`）映射为生成函数名的 sanitize 段，注解参数字符串化规则见 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md) R1。
#### 场景（目标）
- **Given** `class Player { name: string, hp: i32, }`，**When** 生成 C++，**Then** 得到含 `name` / `hp` 成员的类定义，类注解与字段注解进静态注册表（class 示例已实测通过；独立头文件拆分仍属规划项）。

### R4-semantic-parity — 解释器/AOT 输出逐值一致与 diff 验收 [implemented]（有验收方式）

同一 `.wang` 在解释器与 AOT 产物下，确定性 stdout、退出码 MUST 逐字节一致；回绕规则、容器插入序、字符串插值、JSON/YAML 序列化文本、浮点显示格式 MUST 对齐解释器 `value.rs::display` / `format_float`。

- 依据：`crates/wang-core/src/interp.rs`（语义基准）、`crates/wang-core/src/codegen.rs` + `wang2cpp_runtime.hpp`（AOT 对齐实现）、`crates/wang-cli/src/main.rs`（`wang run` / `wang build` 入口）
- 探测命令对（包根执行）：
  ```
  target\debug\wang.exe run examples\tour.wang > tour.interp.txt
  target\debug\wang.exe build examples\tour.wang --target native -o build-aot
  build-aot\tour.exe > tour.aot.txt
  diff tour.interp.txt tour.aot.txt
  ```
- 约束：时序输出（`time.now_ms`、随机数）与 `go` 协程行序（线程调度）不参与逐字节 diff；wang2cpp AOT 与解释器一致为引用计数 + 显式 `gc.collect()` 循环回收（AOT 无自动阈值），不得再按“无循环 GC”登记。

> **后端区分（GC 语义）**：本 spec 的“GC 循环回收 / trial-deletion”结论只适用于 **wang2cpp（C++17 内嵌运行时）** 后端。**Cranelift `wang-aot` 后端**走 bump arena / 所有权模型，**没有 tracing GC**：不扫描引用、不做 mark-sweep、不移动存活对象；其 `gc.collect()` 是**空操作**，环引用（cycle）回收语义在该后端**不适用**。因此 `examples\gc.wang` 中 `cycle collected` 在 Cranelift 下恒为 0/空，属**设计差异（by-design）**，不是未实现的 GC 功能，也不计为 `unsupported`；tracing GC 行为须以解释器（`--backend vm`）为准。
#### 场景
- **Given** `examples\tour.wang`（List/Map/Set/Queue/json/yaml）与 `hello.wang`、`class.wang`，**When** 两端各跑一次并 `diff`，**Then** 输出逐行一致、退出码 `0`（本机实测 MATCH）。

### R5-feature-matrix — AOT 特性支持子集 [implemented]（子集实测；未落地项见表内标注）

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
| GC 循环回收 | [implemented]（仅 wang2cpp，显式）C++ 运行时 trial-deletion；`gc.collect()` 实测 `examples\gc.wang` 与解释器输出一致；AOT 无自动阈值。**Cranelift `wang-aot` 后端无 tracing GC，`gc.collect()` 为空操作、环回收不适用（见上“后端区分”）** |
| 进程内热更 / AOT 侧 `.wanglib` 补丁 | [partial] Cranelift `build-bin` 默认把 `wang_host` 嵌入可执行文件并装载/监听 `.wanglib`；wang2cpp 路径仍使用伴随 `wang_host` 运行时。签名/活跃帧保护待补（解释器侧见 [`../hot-reload-modules/spec.md`](../hot-reload-modules/spec.md) R6/R7） |
| async/await | [implemented]（语法 + 确定性同步求值）；无分配状态机/调度器 [planned] |
| Wasm 目标 | [implemented] 见 [`../wasm-target/spec.md`](../wasm-target/spec.md) |
| net / ws / fs | [implemented] `fs` 部分绑定宿主文件系统；`net.*` / `ws.*` 已内置 C++ socket 与 WebSocket（`ws://`）；`wss://`/TLS 显式报错，不静默成功 |
| http / uuid / crypto / compress | [implemented]（TLS 边界）`http://` GET/POST、字面量端口 `http.serve`、UUID、SHA-256/512、HMAC、Base64/Hex、stored DEFLATE；`https://` 显式拒绝 |
| `extern fn` 宿主绑定 | [planned] 当前生成抛 `extern function ... is not supported by wang2cpp` |

- 依据：`crates/wang-core/src/value.rs`、`builtins.rs`、`codegen.rs`、`wang2cpp_runtime.hpp`；表中 `[planned]` 项 MUST 显式标注，禁止默认静默跳过。
#### 场景
- **Given** 调用 `reflect.fields("Player")` 的 `examples\class.wang`，**When** AOT 运行，**Then** 经静态注册表返回与解释器相同的字段名数组。

### R6-acceptance — 七示例 AOT 验收命令清单 [implemented]（截至 2026-12-06 23:05 构建实测）

验收 MUST 可命令行复现：七个基线示例各做一次 AOT 构建并运行产物，与解释器输出对比；hello/class/tour/gc/interface/logging 逐字节一致、coroutine 仅校验确定性部分即为通过。`wang build-cpp <path> -o <dir>` 与 `wang build <path> --target native -o <dir>` 等价，命令清单二选一。`wang build-bin` 的运行时内嵌包不参与本验收。

- 依据：`crates/wang-cli/src/main.rs`（`build-cpp` / `build` 参数：`--target`、`-o`、`--emit-cpp`）；探测命令清单（包根执行；每行一个示例：解释器 → AOT 构建并运行产物）：
  ```
  target\debug\wang.exe run examples\hello.wang; target\debug\wang.exe build-cpp examples\hello.wang -o build-aot; build-aot\hello.exe
  target\debug\wang.exe run examples\class.wang; target\debug\wang.exe build-cpp examples\class.wang -o build-aot; build-aot\class.exe
  target\debug\wang.exe run examples\coroutine.wang; target\debug\wang.exe build-cpp examples\coroutine.wang -o build-aot; build-aot\coroutine.exe
  target\debug\wang.exe run examples\tour.wang; target\debug\wang.exe build-cpp examples\tour.wang -o build-aot; build-aot\tour.exe
  ```
- 约束：不得以“编译通过”作为唯一标准，MUST 双跑对比输出。本机 22:10 前实测：tour 的 `tour.exe` 输出与解释器 7 行一致；hello/class/tour 逐字节一致、coroutine 两端跑通，行序随调度变化。
#### 场景
- **Given** 上述四个示例，**When** 各自构建 AOT 产物并与 `wang run` 对比，**Then** hello/class/tour 逐字节一致、退出码 `0`；coroutine 退出码 `0`，输出内容集合一致。

### R7-aot-gate — AOT 构建纳入 CI 门禁 [implemented]

CI 流水线 MUST 对基线集执行 AOT 构建，并把 AOT 产物输出与解释器输出做 diff，diff 为空才通过。

- 依据：`.github\workflows\ci.yml` 的 `aot` 作业；release CLI 构建后跑 hello/class/tour/gc/interface/logging，coroutine 做排序集合比对。
- 约束：CI 需具备 C++ 编译器（ubuntu `g++`）；logging 去掉 ISO 时间戳后 diff；协程行序不确定，MUST 排除调度相关输出。
#### 场景
- **Given** 推送触发 CI，**When** `aot` 作业运行，**Then** 七个样例均构建 AOT 产物；六个确定性样例 stdout 逐字节一致，coroutine 事件集合一致；任一差异作业失败。

### R8-build-bin-backend — `build-bin` 双后端、结构化错误与禁止静默降级 [implemented]（2026-12-07 本机实测）

`wang build-bin` MUST 提供两条互斥后端：**native**（Cranelift 发射目标文件 + 宿主工具链链接原生可执行文件）与 **vm**（当前运行时副本 + 尾部 `.wanglib` 载荷 + 固定 trailer，解释执行）。后端选择经 `--backend auto|native|vm`，默认 `auto`。

- 错误分类：`wang-aot` MUST 返回结构化 `AotError`（`AotErrorKind`：`UnsupportedFeature` / `ToolchainMissing` / `ToolchainFailure` / `Config`），MUST 提供 `is_degradable_to_vm()`、`kind()`、`suggestion()`；分类基于类型而非错误文本匹配。
- 降级规则：只有 `ToolchainMissing` / `ToolchainFailure` 允许在 `auto` 后端下降级到 vm bundle；`UnsupportedFeature` 与 `Config` MUST 显式失败，禁止藏进解释器包。`--backend native` 一律不降级；`--backend vm` 跳过 native 直接打包。
- 工具链探测（Windows）：`WANG_MSVC` 环境变量（`vcvars64.bat` 或 VS 根目录）→ vswhere → 默认 VS 2022/2019 安装根；缺失时错误文本 MUST 给出可执行修复（安装「Desktop development with C++」工作负载，或设置 `WANG_MSVC` 的具体命令）。
- vm bundle MUST 独立于工具链：构建与运行都不调用编译器/链接器，不依赖同目录运行时文件；`bundle.rs` 单测覆盖载荷往返、损坏/零长度 trailer、bundle 套 bundle、同路径拒绝。
- 依据：`crates/wang-aot/src/lib.rs`（`build_bin` / `AotError` / `find_vcvars`）、`crates/wang-cli/src/bundle.rs`（`write_bundle` / `read_payload`）、`crates/wang-cli/src/main.rs`（`--backend` 分流，CLI 车道所有权）。
- 实测：本机 VS2022 已装、`cl` 不在 PATH；`hello.wang` native 产物 stdout 与解释器逐字节一致（`hello wang, total = 10`，diff 为空）；`tour.wang` 在 native 报 `UnsupportedFeature` 且不产出 bundle；假 `CXX`/`CC` 下 `--backend vm` 打包并运行正常。
#### 场景
- **Given** 一个仅用 native 子集的 `.wang`，**When** `wang build-bin <file>`（默认 auto），**Then** 产出 native 可执行文件，stdout 与 `wang run` 逐字节一致。
- **Given** 源码使用 native 不支持的特性（如 `class`/容器），**When** native 构建，**Then** 返回 `UnsupportedFeature`，`is_degradable_to_vm() == false`，CLI 显式报错且不生成 vm bundle。
- **Given** 机器上找不到 C 工具链，**When** `auto` 后端构建，**Then** 报 `ToolchainMissing` 并带修复建议；仅此类错误允许降级 vm bundle。

### R9-native-link-no-cc — 不经 C 编译器的 native 链接路径 [blocked]

目标是在没有 MSVC/`cl` 的机器上链接出 native 产物。三条候选路径均已评估，本轮均未落地，MUST NOT 写成已支持：

1. **发布期预编译 `runtime_<target>.o` 内嵌**（`include_bytes!`）：基础运行时目标文件本机实测 0.05 MB，体积可行；但任务 thunk 为每程序生成的 C 胶水，无法预编译；且需为全部发布目标携带预编译对象并对齐 ABI。阻塞：thunk 重构 + 二进制资产入库责任。
2. **自带 `lld-link`**：rustup 内 `gcc-ld/lld-link.exe` 0.32 MB 实测为 wrapper shim，脱离 `rust-lld.exe`（116.91 MB）即启动失败；独立 LLVM `lld-link` 需另行 vendoring。残留依赖：MSVC CRT 与 Windows SDK 导入库仍须在 `LIB` 路径上。阻塞：vendoring 决策 + SDK 依赖未消。
3. **复用 rustc 自带 `rust-lld`**：实测 116.91 MB（122,592,768 字节），不可内嵌；同样依赖 MSVC/SDK 导入库。体积不可接受，排除。

- 降级方案：保持现状（用户机 C 编译器编译 runtime，缓存复用）；无工具链需求时走 vm bundle。重新启用本路线前，须先解决 thunk 发射方式与跨目标对象分发，并补实测体积与链接验证。

### R10-cranelift-hex — Cranelift 子集内的 hex 编解码 [partial]（2026-12-08 本机实测）

Cranelift `build-bin` / `build_test_bin` 后端 MUST 支持纯标量字符串内建 `crypto.hex_encode(string) -> string`（小写 hex）与 `crypto.hex_decode(string) -> string`；二者经 `runtime.c` 的 `wang_hex_encode` / `wang_hex_decode` 实现，不引入类型系统改动。

- 依据：`crates/wang-aot/src/lib.rs`（`Runtime.hex_encode/hex_decode` 声明与 `builtin_call` 分支）、`crates/wang-aot/src/runtime.c`（`wang_hex_nibble` / `wang_hex_encode` / `wang_hex_decode`）。
- 实测：`crypto.hex_encode("foobar") == "666f6f626172"`、`crypto.hex_decode("666f6f626172") == "foobar"`、`hex_encode("") == ""`，native 测试二进制退出 0。
- 已知差异（`[partial]` 原因）：native 解码器遇到非法 hex 字符时跳过该字节对；解释器 `crypto.hex_decode` 对非法输入返回诊断错误。标量合法输入两端一致。
- 边界：仅字符串入参；非字符串参数构建期报 `UnsupportedFeature`。其余 crypto 内建（sha/hmac/base64/pbkdf2 等）在 Cranelift 子集内仍未支持。
#### 场景
- **Given** 一个仅调用 `crypto.hex_encode` / `crypto.hex_decode` 的 `@test`，**When** 经 `wang test --native` 构建运行，**Then** 标量往返结果与解释器一致，退出码 0。

### R11-in-tree-linker — wang 自研静态链接器 [partial]（Win x64 hello 切片已跑通；其余目标 blocked）

目标：目标机不装 MSVC / cc / Rust，产物不含 cgo / C++ / Rust 依赖；可执行文件由 wang 自己链接，覆盖 Windows x64/ARM64、Linux x64/ARM64（musl）、macOS x64/ARM64。链接器 MUST 不 shell out 到 `cl`/`cc`/`lld`/`link`，不得静默降级；内部缺陷归 `AotErrorKind::LinkerInternal`，**不可降级 VM**。

- 依据：`crates/wang-aot/src/linker/mod.rs`（`self_link(code_obj, exe, target)` 入口；Win X86_64 → COFF，Linux X86_64 → ELF 写出器，其余 `UnsupportedFeature`；`WANG_AOT_CC=1` 保留旧 cl 调试开关）；`coff.rs`（N 个 COFF obj 列表、节映射 `.text/.rdata/.data/.pdata/.xdata/.reloc/.idata`、COMDAT 同名去重、长名字符串表、按 DLL 分组导入 kernel32/ws2_32/user32、`ADDR64/ADDR32NB/REL32/REL32_1..5/SECREL/SECTION` 重定位、`.reloc` DIR64、PE32+ 头合成、内建 libcall 本地桩）；`elf.rs`（ELF64 静态写出器 + 直 syscall 演示）；`macho.rs`（Mach-O 64 x86_64 骨架）；`crates/wang-aot/src/lib.rs`（`LinkerInternal` 变体与 `linker_internal()` 构造器；`link()` 顶部按环境与目标路由 `self_link`）。
- 链接正确性不变量（2026-12-08 修复并回归）：输入节声明的 `IMAGE_SCN_ALIGN_*` 必须落在合并后的 chunk 边界上（否则 MSVC `.text$mn` / `.rdata` 贡献错位，运行期 AV）；折叠进 `.data` 的 `.bss` 贡献各自保留自己的 span，不得共用同一偏移；`.reloc` 每块的 `SizeOfBlock` 必须包含 4 字节尾部填充（loader 按它前进，漏算会让后续块全部失步、静默丢弃剩余基址重定位）；COFF 把 addend 写在被重定位字段里，`ADDR64/ADDR32/ADDR32NB/REL32*/SECREL` 都必须把它折进符号值（`.pdata` 的 `EndAddress = func + size`、静态数组元素 `sym + index * stride` 都依赖它）；`REL32_N` 从字段末尾再过 N 字节起算（`cmp byte ptr [rip+d], imm8` 到 P+5、`mov qword ptr [rip+d], imm32` 到 P+8）；`.pdata` 必须按 `BeginAddress` 升序（OS 二分查找）。以上各有 `crates/wang-aot/src/linker/coff.rs` 的 `reloc_fixup_test` 单测覆盖。
- 已验证（2026-12-08）：Win x64 干净 PATH 下自链 hello 输出 `hello wang, total = 10`、退出 0；多 obj 列表（code + runtime + 重复 runtime 去重）运行通过；`cargo test -p wang-aot` 12 passed（含 4 个链接器回归单测）；`build-bin` 三段 probe（纯输出 / 无循环 / 带循环）× plugins on/off 共 6 个产物各连跑 25 次全绿、输出逐次一致；产物结构校验 `build/peverify.py` 确认 `.reloc` 块按 `SizeOfBlock` 恰好走完整个目录且页有序、`.pdata` 全部 `BeginAddress < EndAddress` 且升序。Linux x86_64 静态 ELF 演示在云主机实跑 `wang elf static ok`、退出 0，`file` 标 `statically linked`；Mach-O x64 骨架被 `file` 识别为 64-bit x86_64 executable（未执行）。
- 两种 PE 镜像策略：默认 relocatable（基址重定位目录 + `DYNAMIC_BASE`）；`WANG_AOT_RELOC=off` 出 stripped 镜像（`RELOCS_STRIPPED`、关 `DYNAMIC_BASE`、锁首选基址 `0x140000000`）。遗留：stripped 镜像在本机启动返回 193，未隔离是基址预留占用还是头字段问题；relocatable 默认路径已验证。
- 切片边界：`tour.wang`/`gc.wang`/`interface.wang`/`logging.wang` 在 native **代码生成阶段**即被类型系统拒绝（struct/class/List/Map 等），不是链接器阻塞；链接器当前只覆盖标量 + 字符串的 hello 子集。plugins-on 产物的 `wang_plugin_bootstrap` 由 freestanding 桩返回 -1 交回 main，宿主提取/加载未实现。
- 待实现组件：Cranelift ELF 对象读取与 `R_X86_64_PC32/PLT32/64`、AArch64 对应项；Mach-O `X86_64_RELOC_*` / `ARM64_RELOC_*` 与真实装载段校验；Linux freestanding syscall 运行时 obj；ARM64 PE/ELF/Mach-O。
- 落地顺序：Windows x64 relocatable 切片已跑通；Linux x86_64 ELF 写出器 + syscall 演示已实跑；ARM64 与 macOS 按阻塞清单逐项补。本机/云主机无 macOS、无 ARM64 硬件与 qemu-aarch64，跨目标结论须以 CI 实测为准，禁止伪造。
- 关联阻塞：每程序生成的 C thunk 须改由 Cranelift 直接发射成第二个目标文件（见 R9 阻塞点 1），否则 `task.launch` 程序仍需 C 编译。
#### 场景（目标）
- **Given** 干净 PATH（无 `cl/cc/rustc/lld`）与一个 native 子集 `.wang`，**When** `wang build-bin <file> --backend native --no-plugins`，**Then** wang 自链接产出原生 exe；`hello` 已逐字节一致；`tour/gc` 待类型系统放开后验证。

### R12-freestanding-runtime — 运行时去 CRT [partial]（Win x64 hello 子集，已端到端验证）

原生运行时 MUST 不链接任何 libc/CRT/导入库：内存走平台原语（Windows `VirtualAlloc/VirtualFree`；Linux `mmap/munmap`；macOS `mmap`）；IO 走 `WriteFile` / `write` 系统调用；线程与同步在 Linux 用 `clone`+`futex`（macOS 方案待补）；入口自写启动桩（`mainCRTStartup` / `_start`），不依赖 CRT 启动代码。运行时源文件不得出现 `<stdio.h>`/`<stdlib.h>`/`<pthread.h>`/`<dlfcn.h>` 等 CRT 头。

- 现状：`crates/wang-aot/src/runtime.c` 以 `WANG_FREESTANDING` 编译开关分两支；freestanding 分支不 include 任何 CRT 头，含 `VirtualAlloc` bump/arena 分配（替换 hello 所需字符串/装箱/列表头分配路径，未覆盖路径须显式报错）、`GetStdHandle`+`WriteFile` 的 `io.println/print`、手写 `memcpy/memset/strlen`、自写 `mainCRTStartup`（调 `main` 后 `ExitProcess`）；channel/task/token/now/sleep/test_run/hex 为 no-op 桩；`wang_plugin_bootstrap` 返回 -1（无宿主处理，交回 main）。CRT 分支（`!WANG_FREESTANDING`）保留原 `malloc/stdio/mem*/pthread` 实现供旧 cl 链路。
- 已验证：freestanding obj 由 `scripts/build-aot-runtime.ps1` 固定参数可复现编译（`/Brepro`，两次构建 SHA256 一致），构建期经 `build.rs` 扫描 `assets/` 内嵌；obj 不入库（`git rm --cached` + `.gitignore`），缺失时链接期报修复命令、不回退 link.exe/VM。经 R11 自研链接器产出的 hello exe 端到端运行输出 `hello wang, total = 10`、退出 0。
- 边界：插件段（`dlopen`/`GetProcAddress`/自解析 trailer）随链接器二期；Linux `mmap` 堆 / `write` syscall / `clone`+`futex`、macOS 方案尚未落地；跨目标 obj 须 CI 按 target 分表预编译。
#### 场景（目标）
- **Given** 自链接产出的 native exe，**When** 检查其导入依赖，**Then** Windows 仅导入 kernel32/ntdll 若干函数；Linux/macOS 无动态库依赖；运行时不调用任何 CRT 启动例程。
