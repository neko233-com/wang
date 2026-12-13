# wang2cpp：正式 C++17 编译与宿主导出

> wang2cpp 与 [Cranelift](aot-cranelift.md) 都是正式维护后端。日期和样本只说明当时结果；主线要求两个后端分别对照 VM，另验收引擎平台编译、运行和热更。

> 现状 **[implemented]（截至 2026-12-06 构建实测）**：`wang build-cpp` 一条命令产出可执行文件；`--emit-cpp` 只输出 C++ 源码供审阅。`wang build --target native` 保留为兼容别名。本文记录 wang2cpp 路径、架构、支持子集、语义对齐与验收门禁。
> `wang build-bin` 自 2026-12-07 起默认走 Cranelift AOT，不再内嵌 `.wanglib`；旧行为保留为 `--vm`。Cranelift 后端见 [`./aot-cranelift.md`](./aot-cranelift.md)。
> 解释器现状见 [`./embedding.md`](./embedding.md)；Wasm 目标见 [`./wasm.md`](./wasm.md)；规格归属 `openspec/specs/aot-wang2cpp/spec.md`（规划路径）。

<a id="consumers"></a>
## 仍在使用的调用方（2026-12-13 源码记录，非实机验收）

**导出契约（已写待验）**：`--emit-cpp` 输出单一 C++17 翻译单元，默认入口前的标记为 `// WANG_HOST_ENTRY_V1`。现有宿主也可继续在最后一个 `int main(int argc, char** argv)` 处截断；前缀内条件编译已经闭合。保留 `w_register_interfaces`、`w_register_readonly_fields`、`w_init_globals` 与 `fn_m0__*`。若不截断，MSVC 导出入口用系统宽字符命令行转换，普通本机构建仍用 wmain。

**反射**：两端由同一检查器投影生成只读元数据。C++ 通过排序的只读表查找，列表每次独立构造。普通 C++ 编译只保留生成的 Wang 调用能查询的行；显式导出保留完整查询表，供宿主在源码之外调用，例如快照需要 `w_meta_kind`、`w_meta_fields`、`w_meta_field_type`。未调用的函数体是否移除由独立的可达性和链接规则决定。

同级 BlackEngine 仓库有脚本依赖 `build-cpp --emit-cpp` 生成单个翻译单元，还会追加宿主代码。保留命令名、生成入口与现有文件结构。不要把 `build-bin` 的独立可执行文件直接当作可嵌入的替代品。

| 场景 | 入口 | 用途 |
|---|---|---|
| BlackEngine Android 游戏 APK | `tools/pack-apk.wang.ps1` | 游戏入口转 C++，追加平台适配后用 NDK 编成各 ABI 的 `libblackengine.so`。可选变体另编 `libbevariant.so`。使用 `--no-plugins`，不是 Wang VM 热更。 |
| BlackEngine iOS / Windows | `tools/pack-ios.ps1`、`tools/windows/build.ps1` | 生成玩家程序源码，接入各自宿主。 |
| BlackEngine Web / 重载和回归 | `web/compile-game.ps1`、`tools/build-reload.ps1`、`tools/test-game-snapshot.ps1`、`tools/test-game-budget.ps1` | 编译游戏翻译单元，供后续工具链和测试使用。 |
| Wang 离线 Playground APK | [build-apk.ps1](../scripts/build-apk.ps1) | **不用 wang2cpp**。生成或复用网页和 Wasm，由 WebView 加载。 |

两个后端都需分别验收原生游戏循环、渲染、输入、平台 ABI 和业务脚本热更。VM + `.wanglib` 可承担脚本替换，不自动提供游戏宿主、原生导出或打包流程。

### 独立宿主门禁（已写待验）

```powershell
wang task cpp-host
# 在相应平台附加移动工具链；使用同一候选。
pwsh -NoProfile -File scripts/verify-cpp-host.ps1 -Wang ./target/release/wang.exe -AndroidNdk $env:ANDROID_NDK_HOME
pwsh -NoProfile -File scripts/verify-cpp-host.ps1 -Wang ./target/release/wang -AppleMobile
```

[脚本](../scripts/verify-cpp-host.ps1)要求两条 CLI 路径导出的源码一致，以 [player 样例](../examples/host_player.wang)分别构建独立程序、截断后接管入口的程序、包含完整源码的动态库。独立程序对照 VM；另两种由独立宿主连续初始化并读取几何数据、旋转、八参数调用及反射快照，检查实际返回值。工件和输出在 `build/cpp-host/<唯一编号>/`。

NDK 额外链接 arm64 和 x86_64 共享库；Xcode 构建 iOS 设备及模拟器 arm64 静态库。两者都是工具链证据，不是可安装包、真机执行或实际 BlackEngine 工程通过。后者仍必须在对应仓库用真实玩家和游戏工程验收。

## 1. 现状 [implemented]（截至 2026-12-06 构建实测）

- **代码生成**：`crates/wang-core/src/codegen.rs` 遍历 `CheckedProject` 产出单文件 C++17 源码；`build_native` 先落 `<name>.cpp`，`--emit-cpp` 到此返回，否则在 Windows 下定位 `vcvars64.bat` 调 `cl.exe` 编译链接，Unix 下用 `CXX`（默认 `c++`）。
- **运行时**：`crates/wang-core/src/wang2cpp_runtime.hpp` 随生成的翻译单元一起编译，产物不依赖 Wang 工具链。
- CLI 参数接线见 `crates/wang-cli/src/main.rs` `cmd_build` / `Command::BuildCpp`（`--emit-cpp`、`-o`、`--mode`）；`wang build --target native` 复用同一路径。

探测命令：

```powershell
# 只生成 C++ 源码（审阅用，不调用编译器）
.\target\debug\wang.exe build-cpp examples\hello.wang --emit-cpp -o <dir>

# 一条命令产出原生可执行文件
.\target\debug\wang.exe build-cpp examples\tour.wang -o dist
```

本机实测（2026-12-06）：

- emit-cpp 输出 `wang2cpp: generated <dir>\hello.cpp`，退出码 0，cpp 非空；
- `hello` / `class`（含反射）/ `coroutine` / `tour`（含 JSON/YAML）/ `gc` / `interface` / `logging` 七个样例 `build-cpp` 均产出 `.exe`，构建退出码 0；
- 产物运行输出与 `wang run <样例>` 逐行一致（tour 7 行、class 10 行、interface 2 行、logging 3 行；判空方法见第 5 节）。`coroutine` 允许线程交错顺序不同，按每个 worker 的事件序列与事件集合比对。
- Windows 路径修复：`cl` 不再接收 `\\?\` 前缀，`/Fo` 指向具体 `.obj`；此前会报 `The system cannot find the path specified`。

口径：native 后端已打通；不写"生产可用 / 稳定"，样例之外的行为以差异测试为准。当前覆盖最完整的可执行后端仍是解释器 `wang run`。

## 2. 目标架构

### 2.1 流水线

```text
CheckedProject（checker.rs 产出）
  ├─ modules / functions / structs / globals
  ├─ types（类型表）/ resolutions（符号解析）
  └─ reflection（MetaType / MetaFn / MetaGlobal 元数据）
        │  wang2cpp 生成
        ▼
  C++17 源码树（每模块一个 .h + .cpp）
        │  链接 wang_rt 运行时库
        ▼
  cl.exe / clang → 可执行文件 / 动态库
```

输入直接复用 `CheckedProject`，不从源码二次解析：类型表、符号解析结果与反射元数据都已在检查期确定。`CheckedProject.reflection`（`Reflection { types, functions, globals }`）是 AOT 反射注册表的数据来源。

### 2.2 语言构造到 C++ 的映射

| Wang 构造 | C++17 映射 |
|---|---|
| `struct` / `class` 声明 | 一个 C++ `class`，字段对应成员变量，注解进入静态注册表 |
| 方法（隐式 `self`） | 类成员函数；`self` 对应 `this` |
| 顶层函数 | 命名空间内自由函数 |
| 全局 `var` / `let` | 命名空间级变量；hot 全局由运行时表托管以支持热更 |
| 内置容器 `List<T>` / `Map<K,V>` / `Set<T>` / `Queue<T>` | `wang_rt` 提供的包装类型，内部用智能指针持有 |
| 原始类型 `int8/int16/int32/int64/uint8/../float32/float64/bool/string` | 对应固定宽度整型、`float`/`double`、`bool`、`wang_rt::String` |
| `json` 动态值 | `wang_rt::Json`（包装 JSON 动态节点） |
| 注解 `@name(k = v)` | 编译期写入静态反射表，运行期经 `reflect.*` 读取 |
| `extern fn` | 声明为 C++ 外部链接函数，由宿主侧绑定实现 |

### 2.3 运行时库 `wang_rt`

AOT 产物链接 `crates/wang-core/runtime/` 的薄运行时：值表示、容器、部分内建分派已有。职责目标：

- 值表示：字符串、`json` 节点、容器（List/Map/Set/Queue）与结构体对象的存储与拷贝；
- 序列化：JSON / YAML 解析与输出；
- 内存管理：与解释器对齐的回收模型（见第 3 节 GC 行）；
- Host 桥：把 `print` / `eprint` / `now_ms` / `sleep_ms` / `read_line` / `args` / `env` / `call_extern` 接到宿主实现，对应解释器的 `Host` trait；
- 反射查询：承载注解、字段、函数元数据，供 `reflect.*` 内置函数使用。

待办：运行时接口稳定化、Host 桥补全、补测试。

### 2.4 编译接入

- 直连模式：`wang build` 在 Windows 下调 `cl.exe`（MSVC），后续补 `clang` 路径；产物落到 `-o` 指定目录；
- `--emit-cpp`：只落 C++ 源码树，不调用编译器，便于人工审查或接入外部构建；
- CMake 生成留作后续接入方式。

## 3. 支持子集

状态口径：**已可用** = 实测样例覆盖；**受限** = 可生成但有明确约束；**[planned]** = 尚未支持。

| 语言特性 | AOT 状态 | 处理方式与约束 |
|---|---|---|
| 顶层函数、`if` / `while` / `for in 0..n` / `break` / `continue` / `return` | 已可用 | 直接映射为对应的 C++ 控制流 |
| 原始算术与比较运算 | 已可用 | 整型按宽度包装/截断，除零行为与解释器对齐 |
| `struct` / `class` 字段、构造字面量 | 已可用 | 字段映射成员；结构体对象由运行时表持有 |
| 方法调用（隐式 self） | 已可用 | 方法生成为接收 `std::vector<WValue>` 的包装函数；`interface.wang` 覆盖虚分派 |
| `interface` / `implements` | 已可用 | 每个接口方法生成 `if (recv.cls == "Class")` 分派助手，覆盖全部实现类；未知类抛运行期错误 |
| 官方日志 `log.*` | 已可用 | `WLoggerState` 提供级别过滤、文本/JSON Lines、滚动文件；`logging.wang` 产物与解释器输出一致 |
| `net.*` / `ws.*` | 已可用（`ws://`） | `wang2cpp_runtime.hpp` 内置 TCP/UDP socket 与 WebSocket 握手/帧编解码；`wss://` 与 TLS 仍显式拒绝 |
| `compress.*` | 支持（stored DEFLATE 往返） | `wang2cpp_runtime.hpp` 内置 gzip/zlib 头、CRC32、Adler32 与 stored block；不支持接收外部压缩的 deflate 数据 |
| `crypto.*` | 已可用 | `wang2cpp_runtime.hpp` 内置 SHA-256/512、HMAC-SHA-256、PBKDF2-HMAC-SHA-256、Base64、Hex；与解释器向量一致 |
| `Http.Get` / `Http.Post` | 支持 `http://`（AOT 内置 socket 客户端） | `https://` 仍在代码生成阶段显式拒绝；`Http.Serve` 支持整数字面量端口 + 同程序命名 handler 的阻塞 HTTP/1.1 服务端；`Http.Method/path/query/header/response` 路由 helper 已对齐解释器 |
| 字符串插值 `"{expr}"` | 已可用 | 编译期展开为逐段拼接，调用运行时字符串格式化；raw string `r"..."` 原样落盘 |
| `json` 动态类型 / JSON / YAML | 已可用 | 动态节点经 `wang_rt::Json` 包装；动态字段访问走运行时分派，不能全部静态消除；tour 的 json/yaml 两行产物与解释器一致。`Json.Get/has` 支持 `a.b` 与 `[0]` 路径，`Json.Push` / `Json.Put` 可变更数组与对象；`wang-redis` 的数组回复在 AOT 下已实跑 |
| `List` / `Map` / `Set` / `Queue` | 已可用 | 容器包装类型；泛型参数在检查期已确定，按具体类型实例化 |
| 反射 `reflect.*` | 已可用 | 类型/字段/注解元数据来自静态注册表；`class.wang` 反射样例产物与解释器一致；运行期动态反射覆盖面有限 |
| 注解 | 已可用 | 写入静态反射表，不参与运行时代码生成 |
| `extern fn` | `[partial]` | 解析与检查保留声明；AOT 代码生成遇到 `extern` 当前显式报错，不静默生成 |
| `wang func` 协程 | 已可用 | `coroutine.wang` / `mn.wang` 产物跑通；C++ 运行时固定工作线程池（M:N，运行到完成），退出前 `w_join_all`；无取消 / 抢占 |
| GC / 内存回收 | `[blocked]` 待对齐 | `WValue` 使用 `shared_ptr` 容器。解释器 S0 已拆除收集器与 `gc.collect`；本 wang2cpp 后端仍保留旧 `w_gc_collect` trial-deletion 遗留实现，本轮未改动，待后续切片拆除对齐。环引用在新口径下为设计内泄漏；不移动/压缩 |
| `expr as Type` 强转 | `[implemented]` | `7 as float64` → `7.0`、`3.9 as int32` → `3`；解释器与 AOT 产物实测一致 |
| Wasm 目标 | `[implemented]` | `--target wasm` 独立产出 web bundle（`index.html` / `wang_wasm.wasm` / `bundle.json`）；见 [`./wasm.md`](./wasm.md) |
| `.wanglib` 热更包 | `[implemented]` | `wang build-lib <file>.wang -o <pkg>.wanglib` 产出热更包；`wang run <pkg>.wanglib` 装载运行（实测 tour 7 行）。包版本/签名校验与模块级替换协议仍在收敛；见第 6 节与 [`./hot-reload.md`](./hot-reload.md) |
| async/await | `[implemented]`（语法 + 确定性求值） | `async fn` / `await` 可解析并同步求值（实测 `async.wang` 输出 `player = Neko, score = 427`）；无分配的状态机与调度器仍 `[planned]`。AOT 侧随解释器语义跟进 |
| 用户自定义泛型 | `[implemented]（擦除）` | `class Box<T>` 与泛型函数 `fn identity<T>(...)` 在解释器/AOT 按类型擦除运行；约束、单态化未实现 |

## 4. 与解释器的语义对齐

- **唯一语义源**：语法、类型规则、内置函数行为以 `openspec/specs/**` 规格为准；解释器与 AOT 都是规格的实现，不允许 AOT 自行定义一套差异语义。
- **差异测试**：同一组 `.wang` 样例分别经 `wang run`（解释器）与 AOT 产物执行，标准输出、退出码、报错诊断做 diff；样例覆盖算术、容器、字符串插值、JSON/YAML、反射调用。
- **错误一致性**：类型检查错误由共享 checker 产出，两条路径一致；运行期错误（除零、越界、未知符号、外部绑定失败）的消息文本与位置信息要求对齐，AOT 不得只抛原生 C++ 异常而丢失 Wang 侧位置。
- **数值一致性**：整型溢出按解释器的 wrapping 规则；浮点 NaN / Inf 展示与 `display()` 对齐。
- **`any` 下转一致性**：`any -> 具体类型` 在 AOT 走 `w_cast_checked`（原始/容器）、`w_cast_object`（class）、`w_cast_interface`(interface + 生成类的 `implements` 表）；失败消息与解释器同为 `cannot cast ...`。`Reflect.IsType` 在 AOT 读取同一张接口实现表，接口判断与解释器对齐。
- **只读与 readonly 边界**：`readonly` 字段、`ReadOnlyList/Map/Set` 的变异拒绝都在共享 checker 完成，AOT 不会拿到非法程序；运行时容器仍是原生 `List/Map/Set`，不增加包装层。


## 5. 验收：逐值一致（门禁标准）

> 该门禁已写入 AGENTS.md：同一 `.wang` 样例在解释器与 AOT 产物下，标准输出、退出码、诊断必须一致。

命令对：

```powershell
# 解释器输出
.\target\debug\wang.exe run examples\tour.wang | Out-File -Encoding utf8 interp.txt

# AOT 产物输出
.\target\debug\wang.exe build examples\tour.wang --target native -o dist
.\dist\tour.exe | Out-File -Encoding utf8 aot.txt
```

判空（PowerShell）：

```powershell
# 差异必须为空；无输出表示两边逐行一致
Compare-Object (Get-Content interp.txt) (Get-Content aot.txt)
```

bash 等价：

```bash
diff interp.txt aot.txt
```

门禁要求：退出码一致；运行期错误的消息文本与位置对齐；差异非空即视为该用例未通过 AOT 验收。

## 6. 限制与风险

- **编译期成本**：AOT 在构建期完成类型检查与代码生成；检查期发现的问题与解释器一致，但运行期动态分派（`json`、反射）仍保留运行时开销。
- **二进制体积**：每个模块生成 C++ 源码，模板化容器与运行时库链接后体积大于解释器单文件。体积目标"接近 Go"作为待测指标：同一功能 Wang AOT 产物与 Go 程序对照测量，靠简化语法实现，不靠砍泛型/反射；基线测量命令见 [`../PLAN.md`](../PLAN.md) v0.8 节。
- **热更形态不同**：解释器路径的进程内重载见 [`./hot-reload.md`](./hot-reload.md)。AOT 下函数体被编译进原生代码，不能像解释器那样替换符号表；热更只能是**模块级动态库 / `.wanglib` 替换**：兼容变更（函数体修改、新增函数）以重编译模块替换，旧模块在途帧退出后卸载；签名变更、字段增删属于不兼容变更，需重启进程。`.wanglib` 打包与装载已可用（`build-lib` + `run *.wanglib` 实测通过）；包版本/签名校验、ABI 兼容拒绝与模块级替换协议仍在收敛，规格见 `../openspec/specs/wanglib-packaging/spec.md`（规划路径）；模块标识、符号表版本、活跃帧保护设计见 [`./hot-reload.md`](./hot-reload.md) 第 4 节。
- **平台覆盖**：Windows 用 MSVC（`vcvars64.bat` + `cl`）；Linux/macOS 用 `CXX` 或默认 `c++`，需要本机 C++17 编译器。交叉编译 AOT 产物尚未编排；发布二进制本身由 Rust musl 工具链交叉构建，不依赖 AOT。
- **残余风险**：方法算术缺回归测试；复杂容器 / JSON / 外部绑定样例覆盖待补；运行时接口尚未稳定化。

## 7. 剩余验收项（v0.5）[planned]

> native 出包、样例逐值一致、`build-lib` 出包与 `run *.wanglib` 装载已在当前基线达成；本节列 v0.5 仍未完成的项。

1. **体积基线**：同功能 AOT 产物与 Go 对照记录字节数比值，后续版本不得无依据上涨。
2. **async 状态机/调度器**：`async fn` / `await` 的无分配状态机、续接与调度；当前仅语法 + 确定性求值。
3. **`.wanglib` 版本/签名**：包 ABI 版本与校验和；装载前校验，不兼容则拒绝并报诊断；模块级替换的新旧帧保护。
4. **差异测试套件**：覆盖核心内置函数；错误诊断在两条路径一致。

## `--fast-compile`（2026-12-11）

`wang build-bin <src> --backend native --no-plugins --fast-compile` 关闭 Cranelift 优化器与 verifier（`opt_level=none`、`enable_verifier=false`），以运行期性能换取编译速度。默认仍为完整优化。

实测（本机 debug CLI，`selfhost/parse_only.wang`，5 模块）：普通 298/265/259 ms，fast 239/236/226 ms，约 **16% 编译提速**；两份产物对 `lexer.wang` / `main.wang` 的摘要输出逐字节一致（SHA256 `D49445…` / `0F2E1F…`）。

阶段计时设 `WANG_AOT_TIMING=1` 输出：front-end ≈25 ms，aot-new ≈3 ms，codegen ≈176 ms（fast ≈143 ms），write-obj <1 ms，link ≈26 ms。codegen 是主要瓶颈。

注意：fast 产物运行更慢，只适合迭代调试；发布构建不要开。
### 嵌套对象字段

`ctx.stats.culled += 1;` 通过内层对象句柄写回同一实例，与持有该实例的其他引用共享值。wang2cpp 的受检 setter 接受临时句柄，不可绕过 readonly 约束。可运行 `wang run tests/nested-field.test.wang`，再用 `wang build-cpp tests/nested-field.test.wang -o build/fields` 比较输出。跨编译使用重新构建的 CLI，不能复用旧的已生成翻译单元。

同步程序在 main 退出时仅检查待完成任务，不为等待空队列启动线程。实际调度或查询工作线程数时仍按原逻辑启动线程池；这不代表无线程平台支持并发。Windows 对照门禁：`pwsh -NoProfile -File scripts/verify-aot.ps1`，比较 7 个基准和嵌套字段样例的返回码及输出。

## 固定参数调用与逐帧成本（2026-12-12）

wang2cpp 在一次同步调用中使用只读 WArgs 视图，花括号中各表达式依序求值。普通函数、扩展、内置方法、具名 LINQ 谓词等不再为了传参额外创建 std::vector。Wang 的形参仍为独立 WValue，列表、类对象保留原有共享语义。接口分派动态拼接接收者时仍有向量；容器扩容、字符串、业务对象也仍可能分配，**并非无分配运行时**。

WArgs 不可复制，不能保存或跨线程传递。临时参数的有效期截至完整调用表达式结束。生成任务或服务器回调时，在回调内部构造参数视图；需要保存的值必须先复制到自身拥有的 WValue。对外的 C ABI 不暴露视图，使用内部 C++ 符号的宿主需要和生成单元一起重建。

`pwsh -NoProfile -File scripts/verify-aot.ps1` 对照 10 个样例，含函数嵌套、列表别名、长字符串、接口、LINQ 与协程；`cargo test -p wang-core --test cpp_arguments` 检查生成代码。真实项目对照见相邻 BlackEngine 的 tools/test-game-budget.ps1，参数包含旧版和新版 Wang CLI，数字只适用于所用模板与该 C++ 编译器。
