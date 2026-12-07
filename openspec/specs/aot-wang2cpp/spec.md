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
- 约束：时序输出（`time.now_ms`、随机数）与 `go` 协程行序（线程调度）不参与逐字节 diff；解释器与 AOT 的 GC 均为引用计数 + 显式 `gc.collect()` 循环回收（AOT 无自动阈值），不得再按“无循环 GC”登记。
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
| `go` 协程 | [implemented]（基础）`std::thread` 线程表，无 join/取消（coroutine 实测） |
| GC 循环回收 | [implemented]（显式）C++ 运行时 trial-deletion；`gc.collect()` 实测 `examples\gc.wang` 与解释器输出一致；AOT 无自动阈值 |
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
