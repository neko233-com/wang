# AOT：wang2cpp 原生编译

> 现状 **[implemented]（截至 2026-12-06 构建实测）**：`wang build --target native` 一条命令产出可执行文件；`--emit-cpp` 只输出 C++ 源码供审阅。本文记录现状、架构、支持子集、语义对齐与验收门禁。
> 解释器现状见 [`./embedding.md`](./embedding.md)；Wasm 目标见 [`./wasm.md`](./wasm.md)；规格归属 `openspec/specs/aot-wang2cpp/spec.md`（规划路径）。

## 1. 现状 [implemented]（截至 2026-12-06 构建实测）

- **代码生成**：`crates/wang-core/src/codegen.rs` 遍历 `CheckedProject` 产出 C++17 源码；`build_native` 先落 `<name>.cpp`，`--emit-cpp` 到此返回，否则在 Windows 下定位 `vcvars64.bat` 调 `cl.exe` 编译链接。
- **运行时**：`crates/wang-core/runtime/` 的 C++ 运行时随 AOT 打通；待办为运行时接口稳定化与补测试。
- CLI 参数接线见 `crates/wang-cli/src/main.rs` `cmd_build`（`--target native|wasm`、`-o`、`--emit-cpp`）。

探测命令：

```powershell
# 只生成 C++ 源码（审阅用，不调用编译器）
.\target\debug\wang.exe build examples\hello.wang --target native --emit-cpp -o <dir>

# 一条命令产出原生可执行文件
.\target\debug\wang.exe build examples\tour.wang --target native -o dist
```

本机实测（2026-12-06）：

- emit-cpp 输出 `wang2cpp: generated <dir>\hello.cpp`，退出码 0，cpp 非空；
- `hello` / `class`（含反射）/ `coroutine` / `tour`（含 JSON/YAML）四个样例 `--target native` 均产出 `.exe`，构建退出码 0；
- 产物运行输出与 `wang run <样例>` 逐行一致（tour 7 行、class 10 行；判空方法见第 5 节）。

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
| 原始类型 `i8/i16/i32/i64/u8/../f32/f64/bool/string` | 对应固定宽度整型、`float`/`double`、`bool`、`wang_rt::String` |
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
| 方法调用（隐式 self） | 已可用 | 解释器侧方法参数参与算术已修复；AOT 方法生成为包装函数；方法算术回归测试待入库 |
| 字符串插值 `"{expr}"` | 已可用 | 编译期展开为逐段拼接，调用运行时字符串格式化；raw string `r"..."` 原样落盘 |
| `json` 动态类型 / JSON / YAML | 已可用 | 动态节点经 `wang_rt::Json` 包装；动态字段访问走运行时分派，不能全部静态消除；tour 的 json/yaml 两行产物与解释器一致 |
| `List` / `Map` / `Set` / `Queue` | 已可用 | 容器包装类型；泛型参数在检查期已确定，按具体类型实例化 |
| 反射 `reflect.*` | 已可用 | 类型/字段/注解元数据来自静态注册表；`class.wang` 反射样例产物与解释器一致；运行期动态反射覆盖面有限 |
| 注解 | 已可用 | 写入静态反射表，不参与运行时代码生成 |
| `extern fn` | `[partial]` | 解析与检查保留声明；AOT 代码生成遇到 `extern` 当前显式报错，不静默生成 |
| `go` 协程 | 已可用 | `coroutine.wang` 产物跑通；1:1 线程级调度，无 join/取消；AOT 线程池与生命周期映射待做 |
| GC / 内存回收 | 受限 | 解释器当前为 `Rc<RefCell<..>>` 引用计数，无循环回收；AOT 沿用同一模型（智能指针 + 循环检测策略），不引入第二套内存模型 |
| `expr as Type` 强转 | `[implemented]` | `7 as f64` → `7.0`、`3.9 as i32` → `3`；解释器与 AOT 产物实测一致 |
| Wasm 目标 | `[implemented]` | `--target wasm` 独立产出 web bundle（`index.html` / `wang_wasm.wasm` / `bundle.json`）；见 [`./wasm.md`](./wasm.md) |
| `.wanglib` 热更包 | `[implemented]` | `wang build-lib <file>.wang -o <pkg>.wanglib` 产出热更包；`wang run <pkg>.wanglib` 装载运行（实测 tour 7 行）。包版本/签名校验与模块级替换协议仍在收敛；见第 6 节与 [`./hot-reload.md`](./hot-reload.md) |
| async/await | `[implemented]`（语法 + 确定性求值） | `async fn` / `await` 可解析并同步求值（实测 `async.wang` 输出 `player = Neko, score = 427`）；无分配的状态机与调度器仍 `[planned]`。AOT 侧随解释器语义跟进 |
| 用户自定义泛型 `class Box<T>` | 不支持 | 解释器解析期即不支持；AOT 不单独补齐 |

## 4. 与解释器的语义对齐

- **唯一语义源**：语法、类型规则、内置函数行为以 `openspec/specs/**` 规格为准；解释器与 AOT 都是规格的实现，不允许 AOT 自行定义一套差异语义。
- **差异测试**：同一组 `.wang` 样例分别经 `wang run`（解释器）与 AOT 产物执行，标准输出、退出码、报错诊断做 diff；样例覆盖算术、容器、字符串插值、JSON/YAML、反射调用。
- **错误一致性**：类型检查错误由共享 checker 产出，两条路径一致；运行期错误（除零、越界、未知符号、外部绑定失败）的消息文本与位置信息要求对齐，AOT 不得只抛原生 C++ 异常而丢失 Wang 侧位置。
- **数值一致性**：整型溢出按解释器的 wrapping 规则；浮点 NaN / Inf 展示与 `display()` 对齐。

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
- **平台覆盖**：首期目标 Windows（MSVC）；`clang`、macOS/Linux 支持随直连编译器路径补齐。
- **残余风险**：方法算术缺回归测试；复杂容器 / JSON / 外部绑定样例覆盖待补；运行时接口尚未稳定化。

## 7. 剩余验收项（v0.5）[planned]

> native 出包、样例逐值一致、`build-lib` 出包与 `run *.wanglib` 装载已在当前基线达成；本节列 v0.5 仍未完成的项。

1. **体积基线**：同功能 AOT 产物与 Go 对照记录字节数比值，后续版本不得无依据上涨。
2. **async 状态机/调度器**：`async fn` / `await` 的无分配状态机、续接与调度；当前仅语法 + 确定性求值。
3. **`.wanglib` 版本/签名**：包 ABI 版本与校验和；装载前校验，不兼容则拒绝并报诊断；模块级替换的新旧帧保护。
4. **差异测试套件**：覆盖核心内置函数；错误诊断在两条路径一致。
