# Cranelift AOT：`wang build-bin`

> 状态：**[implemented: core subset]**。`wang build-bin` 有两条互斥后端：**native**（Cranelift 发射目标文件 + 链接原生可执行文件）与 **vm**（运行时 + 内嵌 `.wanglib` 载荷，解释执行）。后端由 `--backend auto|native|vm` 选择，默认 `auto`。
>
> `wang build-cpp`（wang2cpp → C++）仍是覆盖完整语言面的原生后端，见 [`./aot.md`](./aot.md)。本文只描述 `crates/wang-aot` 与 `crates/wang-cli/src/bundle.rs`。

## 0. 两条后端路径与边界

| 维度 | native 后端（Cranelift AOT） | vm 后端（自包含 bundle） |
|---|---|---|
| 产物 | 单文件原生可执行文件 | 当前 `wang` 运行时副本 + 尾部 `.wanglib` 载荷 + 固定 trailer |
| 执行方式 | 机器码直跑，无解释器 | 启动时读 trailer，负载交给内置 VM 解释执行 |
| 工具链依赖 | 宿主 C/C++ 工具链：Windows 走 MSVC（`vcvars64.bat` → `cl`），其它平台走 `cc` / `$CC`，交叉走 `TARGET_CC` | **零工具链**：不调用任何编译器、链接器，也不依赖同目录运行时文件；只读取 `current_exe()` |
| 语言覆盖 | 本文 3.1 子集；3.2 特性构建期报错 | 完整语言面（与解释器一致） |
| 性能定位 | 接近原生；无解释器分派与堆值装箱成本 | 解释器级别；启动与内存成本等于运行时本身 |
| 产物体积（本机 debug，hello，见 §7） | 0.14 MB（`--no-plugins`）/ 8.91 MB（内嵌宿主） | 25.48 MB（内嵌整个 debug 运行时） |
| 失败语义 | 见 §3.2 与 §8：错误结构化分类；只有工具链问题允许降级，特性缺失/配置错误必须显式失败 | 不触发原生代码生成；打包失败按 IO/归档错误上报 |

**禁止静默降级**：native 失败后不会偷偷换成 vm bundle。CLI 依据 `wang_aot::AotError::is_degradable_to_vm()` 判定：

- `auto`：仅当错误属于工具链缺失/工具链执行失败时，才提示并降级到 vm bundle；特性缺失、目标无效、配置错误直接失败。
- `native`：native 失败一律显式报错，不降级。
- `vm`：跳过 native，直接打 bundle。

## 1. 为什么单独写 Cranelift 后端

Go 式 AOT 的核心不是“把源码塞进可执行文件”，而是：

- 构建期完成类型检查和机器码生成；
- 产物是单个原生二进制，启动不解析源码；
- 内存占用接近原生程序，不背负完整解释器；
- 可以用目标三元组交叉编译；
- 构建缓存只保留可复用的目标文件，不反复编译运行时。

旧的 `build-bin` 是 “wang 运行时 + 尾部 `.wanglib`”：启动时读 trailer，把负载交给 VM。它打包快、语言覆盖完整，但不是 AOT，内存和启动成本都是解释器成本。

Cranelift 后端把 `CheckedProject` 直接降到 Cranelift IR，发射 COFF / ELF / Mach-O 目标文件，再链接一个小型 C 运行时。没有 C++ 代码生成，没有 wang2cpp。

## 2. 流水线

```text
.wang source
  → lexer / parser
  → checker（CheckedProject：类型表、符号解析、函数体）
  → wang-aot：AST → Cranelift IR
  → cranelift-object：COFF / ELF / Mach-O
  → C 运行时 runtime.c（字符串、打印、插件 bootstrap）
  → 平台链接器（MSVC cl / cc / TARGET_CC）
  → 单文件原生二进制
```

关键文件：

| 文件 | 职责 |
|---|---|
| `crates/wang-aot/src/lib.rs` | 可达函数收集、签名、表达式/语句 lowering、`main` 包装、对象发射、链接 |
| `crates/wang-aot/src/runtime.c` | `WangStr`、字符串拼接/格式化、`Io.Print*`、panic、插件 bootstrap |
| `crates/wang-cli/src/main.rs` | `build-bin` 参数与 AOT/`--vm` 分流 |
| `crates/wang-cli/src/native_test.rs` | `wang test --native`：测试发现、`build_test_bin` 调用、结果解析与汇总 |
| `crates/wang-core/src/checker.rs` | 共享的 `CheckedProject`、`FnDef`、`Res` |

## 3. 当前支持子集

### 3.1 已实现

- `fn main()`，无参数；返回 `void`、`bool` 或整数时映射为进程退出码。
- 顶层普通函数：参数和返回值支持 `int` / `uint` / `bool` / `float` / `string`。
- `let` / `var`、局部变量、变量遮蔽、作用域。
- 赋值：`=`、`+=`、`-=`、`*=`、`/=`、`%=`。
- 控制流：`if` / `else`、`while`、`for i in start..end`、`break`、`continue`、`return`。
- 表达式：整数、浮点、布尔、字符串字面量、字符串插值 `"{expr}"`、变量、一元 `-` / `!`、算术、比较、`&&` / `||`、cast、函数调用。
- 字符串：`+`、`==` / `!=`、`<` / `<=` / `>` / `>=`；插值中的 `int` / `uint` / `float` / `bool` / `string` 会转字符串。
- 内建：`Io.Print`、`Io.Println`，支持 `string` / 整数 / 浮点 / `bool`。
- 断言：`Assert(cond)`、`AssertEq(a, b)`、`AssertNe(a, b)`，比较支持整数 / 浮点 / `bool` / `string`；失败时记录诊断并标记用例失败（语义见 §4.2）。`panic` 仍未支持。
- 编码：`Crypto.HexEncode(string) -> string`（小写 hex）、`Crypto.HexDecode(string) -> string`。解码器为切片实现：非法 hex 字符所在字节对跳过；解释器在非法输入上报错，native 不报错（差异见 §4.2 限制）。
- 内建 `math.*` 浮点函数（`Math.Pi()` 直接发出 float64 常量；整型数学实参按数值转换，不重解释位模式；布尔槽位比较统一宽度）：`Math.Abs` / `Math.Sqrt` / `Math.Floor` / `Math.Ceil` / `Math.Round` / `Math.Sin` / `Math.Cos` / `Math.Tan` / `Math.Exp` / `Math.Log` / `Math.Atan2` / `Math.Pow` / `Math.Min` / `Math.Max`；入参按解释器口径转 double，返回浮点。整数内建 `Math.Iabs` / `Math.Imin` / `Math.Imax` 亦可用（整数比较/取绝对值代码生成分支）。`Math.Random` 在 native 下仍显式报 unsupported。
- 容器：`List<string>.join(sep)` 用分隔符拼接元素，一次性预分配总长度、线性构造，不做反复增长拼接。
- 递归调用与多层调用；只编译从 `main` 可达的函数。
- `wang func`、`Task.Launch`、`Task.LaunchWith`、`Channel<T>`、`Task`、`Cancellation`；`send` / `receive` / `trySend` / `tryReceive` / `receiveOr` / `close` / `isClosed` / `len` / `capacity`。
- 协作取消：`Cancel.Token`、`token.cancel`、`Task.Cancel`、`Task.Join`、`isDone` / `isCompleted` / `isCancelled`；循环与阻塞通道等待会轮询取消标志。
- AOT 任务使用固定上限的 M:N 工作线程池（默认最多 32 个热线程，阻塞时按需增长到 1024），不再为每个 `wang func` 创建一条 OS 线程。
- 原生 `main(int argc, char** argv)` 包装器。

### 3.2 明确不支持（构建期报告原因）

- `class` / `struct` / `interface`、字段访问、方法调用、构造字面量。
- `List` / `Map` / `Set` / `Queue` / 数组 / 索引。
- `async` / `await`；`Channel.Select`、反射、注解读取。
- 全局可变变量。
- 除 `Io.Print*`、`time.*`、`channel.*`、`task.*`、`cancel.*`、`math.*`（浮点函数，见 §3.1）与 `List<string>.join` 外的多数内置库命名空间。
- `main(args: [string])`。

#### 3.2.1 GC 模型差异（by-design，不是 unsupported）

AOT（Cranelift）后端走 bump arena / 所有权模型，**没有可达性追踪（tracing）GC**：不扫描栈/堆引用、不做 mark-and-sweep、也不移动存活对象。S0 后解释器同样拆除了收集器与 `gc.collect`；native 产物中不存在 `wang_gc_collect` 等 collector 符号，环引用回收语义在两端都**不适用**（设计内泄漏）。

- 与解释器一致的部分：无环对象由引用计数即时释放；`reachable`/存活对象计数、子对象保留等断言在两端口径相同。
- 历史差异：旧 `cycle collected` 输出随收集器一并废弃；不再有“native 恒为 0”的并列口径。
- 测试口径：涉及旧环回收的用例已随收集器删除；若需 C++ 侧遗留 trial-deletion 行为，仅 wang2cpp 后端保留（`[blocked]` 待对齐）。

遇到不支持的特性时，native 后端在构建期返回 `UnsupportedFeature` 错误（消息形如 `AOT does not support ...`）。这类错误**不可降级**：CLI 不会把它藏进 VM bundle，直接失败；要跑该程序需显式 `--backend vm`，或走 `build-cpp`（wang2cpp，完整语言面，需要 C++ 工具链）。`--target` 交叉构建失败同样直接上报。

### 3.3 错误分类（供 CLI 判定是否降级）

`wang_aot::build_bin` 返回 [`AotError`](../crates/wang-aot/src/lib.rs)，结构化分类，不靠匹配错误字符串：

| `AotErrorKind` | 含义 | 可降级到 vm bundle | 附带修复建议 |
|---|---|---|---|
| `UnsupportedFeature` | 源码用了 native 后端不支持的语言特性 | 否 | 无 |
| `ToolchainMissing` | 找不到 C 编译器 / 链接器 / MSVC 环境 | 是 | 有（安装命令或环境变量设置） |
| `ToolchainFailure` | 工具链已找到，但编译/链接命令失败 | 是 | 转发工具链 stderr |
| `Config` | 目标三元组非法、路径/IO 等配置问题 | 否 | 无 |

判定方法：`error.is_degradable_to_vm()`；取分类：`error.kind()`；取可执行建议：`error.suggestion()`。CLI 侧禁止再用错误文本猜分类（旧的字符串匹配 `aot_error_kind` 已废弃）。

### 3.4 模块裁剪（`--prune` 与 `[modules].deny`）

`build-bin` 接受一份裁剪集合：清单 `[modules].deny`（含选中 `--profile` 的 `deny` 并集）自动汇入，CLI `--prune=<name>,...` 追加同名集合；二者 union 后存进 `Build.pruned_modules`，透传到 native 后端。

- 可达性扫描（`main` BFS）命中被裁模块的函数：编译期报错，不发射该函数体；
- 被裁模块的模块全局 / 静态数据从 `.wang.globals` 块与 load-time 初始化里剔除；
- 代码生成碰到被裁 builtin 命名空间（`json.*` / `math.*` …）调用：编译期报错，不生成 thunk 调用。

报错原文形如 `AOT: builtin module \`<ns>\` is pruned from the product; reference to \`<ns>.<fn>\` cannot be compiled` 或 `AOT: module \`<name>\` is pruned from the product; reachable function \`<key>\` cannot be linked`。这类错误属 `UnsupportedFeature` 级别，不可降级到 vm bundle。

裁剪只作用于 native 代码生成；`--backend vm` 的自包含包仍内嵌整份运行时与载荷，不做代码剔除。

**符号剔除边界**：当前运行时 thunk 注册表（`wang_<ns>_*` 导入符号）在 `Runtime::declare` 里一次性声明全量，尚未按命名空间裁掉未用绑定；这部分随 builtins 全量注册表一起落地（见 `module-gating` M6）。能从产物证明的是：Wang 侧被裁模块的函数符号、模块全局与初始化不进对象；被裁命名空间的调用在编译期被拒。产物核对方法：解析生成的 COFF/ELF 对象符号表，或对 `.obj` / `.exe` 做可打印字符串扫描，比对裁前 / 裁后对象中 `wang_m<id>_<fn>` 符号与模块名标识。

## 4. 命令

```powershell
# 默认（auto）：先试 native，仅工具链问题才提示并降级 vm bundle
wang build-bin examples\hello.wang -o build
.\build\hello.exe

# 只走 native：失败直接报错，不降级
wang build-bin examples\hello.wang --backend native -o build\native

# 直接打 vm bundle（零工具链，解释执行）
wang build-bin examples\tour.wang --backend vm -o build\vm

# 高性能网关：编译掉插件 bootstrap
wang build-bin examples\hello.wang -o build\gateway --no-plugins

# 交叉编译（需要目标 C 工具链）
$env:TARGET_CC = "x86_64-linux-gnu-gcc"
wang build-bin examples\hello.wang -o build\linux --target x86_64-unknown-linux-gnu --no-plugins
```

`--mode server|app` 仍写入 `wang.pack.json`，AOT 目标标记为 `bin-aot`，vm bundle 标记为 `bin`。

### 4.1 工具链探测（Windows）

native 链接/编译按以下顺序定位 MSVC 环境：

1. 环境变量 `WANG_MSVC`：可直接指向 `vcvars64.bat`，或指向 Visual Studio 安装根目录（自动拼接 `VC/Auxiliary/Build/vcvars64.bat`）；
2. `vswhere.exe`（`ProgramFiles(x86)\Microsoft Visual Studio\Installer\vswhere.exe`）取最新安装；
3. 默认 VS 2022/2019 安装根（Community / Professional / Enterprise / BuildTools）。

三者都找不到时返回 `ToolchainMissing`，建议文本给出安装「Desktop development with C++」工作负载或设置 `WANG_MSVC` 的具体命令。非 Windows 探测 `CC`（默认 `cc`）；交叉构建探测 `TARGET_CC` → `CC_<triple>` → `cc`。

### 4.2 `wang test --native`：用原生 AOT 二进制跑测试

解释器测试跑在 VM 里；`--native` 路径把每个 `*.test.wang` 编成**一个**原生测试可执行文件，`main` 依次调用选中的 `@test` 函数，不经过解释器，也不静默回退 VM。

库 API（`crates/wang-aot/src/lib.rs`）：

```rust
pub fn build_test_bin(
    build: &wang_core::driver::Build,
    out_dir: &std::path::Path,
) -> Result<std::path::PathBuf, AotError>
```

用例选择规则与解释器测试器一致：

- 注解 `@test` / `@Test`；`@skip` / `@ignore` 排除；
- 跳过带参数、`extern`、无函数体的函数；
- 按函数名排序，只编译从这些用例可达的函数（测试文件不需要 `main`）。

产物与输出：

- 每个文件一个原生 exe，落在系统临时目录 `<temp>/wang-native-tests/<stem>-<hash>/`（Windows 为 `%TEMP%\wang-native-tests\`，不依赖 CWD，不污染源码树）；子目录名含源文件绝对路径的 FNV 哈希，不同文件并发也不会写到同一目录；
- 构建失败时半成品 `.exe` / `.obj` / `.wang-aot` 缓存目录当场删除，不留半个产物；文件跑完后临时目录一并清理；
- 二进制逐用例打印 `test <name> ... ok` 或 `test <name> ... FAILED`，失败诊断写到 stderr；
- 退出码：全部通过 0；有用例失败 1。

断言与失败语义：

- `assert` / `assert_eq` / `assert_ne` 失败时，运行时记录诊断与失败标志并**正常返回**；native 模型没有异常展开，失败点之后的语句仍会执行（切片限制，不等同解释器的抛异常回退）。
- 非测试二进制里调用失败入口仍按历史行为 `abort()`。
- 文件用了后端不支持的特性时，`build_test_bin` 返回 `UnsupportedFeature`，**不产出可用二进制**；CLI 测试器把这类文件计入 `unsupported`，不算测试失败。

CLI 侧汇总（`crates/wang-cli/src/native_test.rs`，由 CLI 车道接线 `wang test --native`）：

```text
native: X passed, Y failed, Z unsupported, N file(s)
```

- `X` / `Y`：二进制输出里的 `ok` / `FAILED` 用例数；进程退出码非零也计失败；
- `Z`：解析检查失败或 `UnsupportedFeature` 的文件数；工具链缺失/链接失败属于真实构建错误，直接报错中止，不计入 `unsupported`；
- `filter` 按用例名子串过滤；`-v` 透传被测程序 stdout。

已知限制（本轮切片）：

- 用例在单个原生进程内**顺序**执行；`-j` 并行参数被接受但忽略；
- 断言比较只覆盖整数 / 浮点 / `bool` / `string`；容器、数组、类型相等不在支持面；
- `panic` 内建仍未支持；测试文件若 import 复杂内置包，整文件归为 `unsupported`。

## 原生测试覆盖率（2026-12-07 普查）

普查命令（仓库根，debug CLI）：

```powershell
.\target\debug\wang.exe test . --native -j 8
```

扫描范围：仓库内全部 `*.test.wang`（stdlib 测试 + examples + libraries 镜像）；每个文件在 native 后端独立构建并运行，首个不支持点即归类为 unsupported。

### 总体数字

| 口径 | 文件数 | passed | failed | unsupported |
|---|---|---|---|---|
| 普查基线（补 hex 之前） | 24 | 0 | 0 | 24 |
| 复测（补 `Crypto.HexEncode/hex_decode` 之后） | 24 | 0 | 0 | 24 |

### unsupported 原因归类（基线）

| 类别 | 数量 | 说明 |
|---|---|---|
| 类型缺失 | 22 | `cl_type` 拒绝非标量 / 非字符串类型（容器、JSON 值、具名结构体、数组） |
| builtin 缺失 | 2 | `Mock.Set`、`Crypto.HexEncode` |
| 构造缺失 | 0 | 本轮无此类首错 |
| 其它 | 0 | 本轮无此类首错 |

### 类型缺失 Top 榜

| 类型 / 原因 | 次数 | 代表文件 |
|---|---|---|
| `json` 动态值 | 5 | `test_csv`、`test_jwt`、`test_kafka`、`test_prometheus`、`test_redis` |
| `List<int64>` | 3 | `cron.test`、`test_bmsg`、`test_cron` |
| `DateTime` | 3 | `datetime.test`、`tests.test`、`test_datetime` |
| `[string]` 数组 | 2 | `test_guava`、`test_mysql` |
| `Progress` | 2 | `cli.test`、`test_cli` |
| 其它具名类型（`Stopwatch` / `LegacyPoint` / `Cache` / `Snowflake` / `Message` / `Dialect` / `Packet`） | 7 | 各 1 个文件 |

### builtin 缺失

| builtin | 次数 | 代表文件 | 复测状态 |
|---|---|---|---|
| `Mock.Set` | 1 | `mock.test.wang` | 未补：依赖 class/interface 与 VM 注册表，属类型系统面 |
| `Crypto.HexEncode` | 1 | `test_pg.test.wang` | 已补；复测该文件错误推进到下一层「mutable globals」 |

### 结论

当前 Cranelift native 后端能原生跑通的，是**只含标量算术 / 比较 / 字符串、`Io.Print*` 与断言、不碰容器/类/外部值类型**的程序；仓库内真实业务测试文件全部卡在类型系统面（容器、JSON 值、具名结构体、数组）。builtin 缺口是次要矛盾——补单个标量 builtin 不会翻转任何整文件，因为其后仍被类型缺口阻塞。类型系统面（容器 / JSON / 类 / 数组）是覆盖率的主要瓶颈。

### 原生测试覆盖率（2026-12-10 复测：sys.fs / sys.os 下沉）

> 上一节 2026-12-09 的“4 个 unsupported”仍是历史口径。本节为当前实测，命令 `wang test <file> --native`。

`sys.fs_*` / `sys.os_*` 已从“报 unsupported”改为在 `runtime_types.c` 里有实现（46 个 opcode 走
`wang_sys_dispatch`），逐文件结果：

| 文件 | 结果 | 说明 |
|---|---|---|
| `crates/wang-core/stdlib/tests/fs.test.wang` | 8 passed / 1 AV | `streaming_eight_megabytes_roundtrips` 崩在 `fs.open_writer` 的 Writer 类封装上（`Sys.FsOpenWriter` 直接调用正常，返回句柄 1） |
| `crates/wang-core/stdlib/tests/os.test.wang` | 5 passed / 1 AV | 剩余一项同样是包装层而非 opcode |
| `examples/tests.test.wang` | 0 passed / 1 次 `0xC0000139` | 该文件用 `task.*` 启动协程：`wang_task_thunk_N` 只存在于拼进 runtime 翻译单元的 C 文本里，自研链接器没有 C 编译步骤，于是变成未解析导入 |

本轮同时修掉的运行时/链接器缺陷：

- **PE 基址必须钉死**：生成代码里大量 ADDR32 绝对地址（静态变量、字符串字面量、数据），而 `.reloc` 只带 ADDR64
条目。原先带 `DYNAMIC_BASE` 且可重定位，加载器一旦改基址，所有 ADDR32 都指向旧基址 —— 表现为“写进未映射页”的
随机 AV（同一份源码不同构建崩在不同语句）。现在固定 `IMAGE_FILE_RELOCS_STRIPPED`、不开 `DYNAMIC_BASE`。
- **导入表按 DLL 分块**：所有 DLL 共用一条 thunk 数组时，kernel32 会解析到 ws2_32 的名字 → `0xC0000139`。
现在每个 DLL 各自一份 ILT/IAT，各自 8 字节 null 结尾；`IDATA_RESERVE` 提到 0x2000 且溢出直接报错。
- **`fs.append_text` / `fs.open_append`**：`GENERIC_WRITE + OPEN_ALWAYS` 从偏移 0 覆盖原内容（实测 `hello wang`
变 `!ello wang`），改用 `FILE_APPEND_DATA`（0x4）追加到 EOF。
- **`Sys.FsTempDir`**：与解释器对齐为 `<root>/.wang-tmp/<prefix>-<stamp>-<id>`，用堆缓冲 + 纯循环拼路径
（不再依赖 `t_sys_copy` 这类可能被 MSVC 内联掉、因而不进目标文件的小静态函数）。

已知边界（未完成，别写成已支持）：

- 自研链接器路径不支持 `task.spawn`（需把 thunk 改成 Cranelift 直接生成，或让自研路径也落 C 编译）。
- Writer / Reader 这类把句柄包进类实例的 stdlib 封装在 native 下仍 AV，`sys.*` 裸调用正常。
- `Net.TcpConnect` 仍无 AOT 实现（`test_orm.test.wang` 侧 unsupported）。
- 密集 `switch` 的 32 位跳转表仍不可用（链接器不重定位该表），新写 C 一律用 if 链。


### 原生测试覆盖率（2026-12-09 复测）

> 上面的 2026-12-07 普查与“结论”仅作历史基线，已过时。当前口径如下，命令 `wang test . --native -j 8`：**48 个文件，197 passed，0 failed，4 unsupported**。

本轮已落地（均实机跑通）：

- **JSON 数值 / 布尔 / 浮点**：槽字低两位打标（`10` 整数、`11` 布尔），浮点走 tag=6 的堆盒。旧实现用“地址落在用户空间就是指针”的启发式，任何 ≥ 65536 的 JSON 整数都会被当指针解引用，`{"iat":1700000000}` 直接 AV。
- **`Crypto.HmacSha256Hex` / `Crypto.Pbkdf2Sha256Hex`**：入参按十六进制解码，与解释器语义一致；此前把十六进制文本当原始字节，Postgres SCRAM 静默算错。
- **interface 动态派发**：构造对象时写入 FNV-1a 类型 tag（`WangObj.type_id`），调用点按所有实现类做 tag 比较链分派；`collect_calls_expr` 同步把所有实现方法纳入可达集。
- **`Http.Response`、`Sys.OsCwd`、`Mock.Set/get/has/clear`**（键按内容比较）、真实 `Time.NowMs` / `Time.SleepMs`。

仍为 unsupported（逐文件，首个缺口即整文件归类）：

| 文件 | 缺口 |
| --- | --- |
| `fs.test.wang` | `sys.fs_*` 整个沙箱文件系统面（读写、流式句柄、walk、能力位） |
| `os.test.wang` | `Sys.OsEnv` 等 os 面，且依赖 `fs.temp_dir` |
| `tests.test.wang` | `Reflect.New` / `Reflect.FieldSet` 需要运行期类型描述表 |
| `test_orm.test.wang` | `Net.TcpConnect`（ws2_32 客户端） |

镜像基址同时从 `0x1_4000_0000` 下移到 `0x0040_0000`：MSVC 把密集 `switch` 降级为 `.rdata` 跳转表（`IMAGE_REL_AMD64_ADDR32`，32 位绝对重定位），4 GiB 以上的基址无法编码，旧基址下首个间接跳转即 AV。`gc.collect` 接线与 `wang_gc_collect` 桩已从 native 侧移除，差异见 §3.2.1。


## 5. 插件：默认开启，可编译关闭

AOT 产物默认带 `wang_plugin_bootstrap()`：

1. 构建时读取 CLI 旁边的 `wang_host` 运行时，追加到可执行文件尾部（`[host][u64 长度]["WANGHOST"]`）；不生成巨型 C 数组，构建缓存仍然很小。
2. 启动时读 `WANG_PLUGIN`；未设置时直接执行 AOT `main`，不解压任何文件。
3. 设置后把内嵌宿主写到临时文件并加载（Unix 加载后立即 `unlink`；Windows 标记重启删除）。
4. 校验 `wang_host_abi_version == 1`。
5. 调 `wang_host_run_watch`（默认）或 `wang_host_run`（`WANG_PLUGIN_ONCE`）。
6. 宿主返回值 `>= 0` 时作为进程退出码，不再执行 AOT `main`。

`--no-plugins` 会：

- 不声明、不调用 `wang_plugin_bootstrap`；
- 不读取、不链接宿主字节数组；
- 用不带 `WANG_PLUGINS` 宏的 `runtime.c` 编译缓存；
- 不复制、不追加 `wang_host` 到可执行文件或输出目录。

这适合高性能网关：没有 `dlopen`，没有宿主解压，二进制的启动路径只剩 AOT `main`。本机 debug 实测：内嵌宿主 8.91 MB，`--no-plugins` 0.14 MB（见 §7）。

### 5.1 插件边界

`.wanglib` 是源码归档，由 `wang_host` 内的 VM 执行；它不能替换已经编译进 AOT 二进制的函数体。当前插件机制是“AOT 宿主 + 解释执行的业务模块”，不是原生函数级热补丁。要做到原生函数级热替换，需要模块级动态库、ABI 版本、活跃帧保护，仍在后续计划。

iOS 禁止原生动态库，因此 iOS 上只能走 `.wanglib` 解释模块；桌面/服务端可以在此之上再加 DLL/SO。

## 6. 交叉编译

目标 ISA 由 `target_lexicon::Triple` 决定，Cranelift 负责生成对应目标文件；C 运行时也必须用目标工具链编译。

设置顺序：

1. `TARGET_CC`（最高优先级）；
2. `CC_<sanitized-triple>`，例如 `CC_x86_64_unknown_linux_gnu`；
3. 默认 `cc`。

如果编译器名包含 `clang`，会额外传 `--target=<triple>`。Linux 目标追加 `-no-pie -lm -ldl -lpthread`，Windows 目标追加 `-lkernel32`。

当前限制：

- 交叉构建必须加 `--no-plugins`，因为 `wang_host` 是平台相关的；
- Windows 本机默认 MSVC，不负责跨目标链接；请提供 `TARGET_CC`；
- macOS 目标需要 macOS SDK 与对应 clang。

## 7. 构建缓存与体积

缓存目录：`<out>/.wang-aot/`。

- 运行时 C 源按 `runtime_<hash>.c` 写一次；hash 同时覆盖 `runtime.c` 与任务 thunk，改运行时或改签名会自动失效；
- 运行时目标文件按 `runtime_<triple>_<plugins|noplugins>[_appended]_<hash>.<obj|o>` 缓存，不会每次重编；
- 宿主以尾部载荷追加，不生成 `host_blob.c` / 巨型目标文件，`.wang-aot` 缓存保持很小；
- 用户程序每次重新发射 `.obj` / `.o`，再由链接器生成可执行文件；
- Windows 原生链接使用 MSVC，Unix 使用 `cc`；交叉使用 `TARGET_CC`。

本机实测（Windows x64，debug CLI，2026-12-07，`examples/hello.wang`）：

| 产物 | 体积 | 说明 |
|---|---|---|
| vm bundle `hello.exe` | 25.48 MB | 内嵌整个 debug `wang` 运行时 + `.wanglib` 载荷 |
| native `hello.exe`（plugins on） | 8.91 MB | 尾部追加 `wang_host.dll`（8.75 MB） |
| native `hello.exe`（`--no-plugins`） | 0.14 MB | 无宿主、无 CRT 动态依赖 |
| 缓存内 `runtime_*.obj` | 0.05 MB（53.94 KB） | 基础 C 运行时目标文件，按 hash 复用 |

体积会随程序、优化级别和链接器变化；debug 运行时本身远大于 release，这里只记录本机量级，不作为跨机器承诺。

## 8. 链接路径调研：native 能否不经 C 编译器

目标：在没有 MSVC/`cl` 的机器上也能链接出 native 产物。三条路径均已评估，结论如下。

### 8.1 发布期预编译 `runtime_<target>.o`，`include_bytes!` 内嵌，运行时只链接 —— `[blocked]`

- 思路：CI 发布时按目标三元组把 `runtime.c` 预编译成 `.obj/.o`，CLI 内嵌字节；用户机器省掉 C 编译，只剩链接。
- 实测基础运行时目标文件仅 0.05 MB（53.94 KB），体积可行。
- 阻塞点：
  1. 任务 thunk 是**每程序生成的 C 胶水**（`wang_task_thunk_N(void *raw)` 调 extern Cranelift 符号），签名随程序变，无法预编译；只要程序用 `Task.Launch`，仍需 C 编译器编 thunk，或把 thunk 改由 Cranelift 直接发射成第二个目标文件（较大重构）。
  2. 需要为每个发布目标（Windows x64/ARM64、Linux musl x64/aarch64、macOS arm64/x64）在产物中携带预编译对象，ABI 对齐与二进制资产入库责任增加；当前仓库纪律禁止把二进制资产直接提交主仓库。
- 降级方案：保持现状（用户机 C 编译器编 runtime，缓存复用）；无工具链时走 vm bundle。

### 8.2 自带 `lld-link` —— `[blocked]`

- rustup 工具链内 `gcc-ld/lld-link.exe` 仅 0.32 MB，但实测脱离 `rust-lld.exe` 启动即报错：`lld-wrapper: error running rust-lld child process: 系统找不到指定的文件`。它是 wrapper shim，不是独立链接器；独立 LLD 需另从 LLVM release 取并 vendoring 进 CLI（本机未安装，未测体积，不写数字）。
- 残留依赖：即便换成 LLD 链接，MSVC CRT 导入库（`libvcruntime`/`libcmt`）与 Windows SDK 导入库（`kernel32.lib` 等，位于 `Windows Kits\10\Lib\<sdk>\um\x64`）仍必须在 `LIB` 路径上；没有 VS/SDK 的机器链接照样失败。
- 降级方案：现状 vcvars → `cl` 链路；vm bundle。

### 8.3 复用 rustc 自带 `rust-lld` —— `[blocked]`

- 实测 `rust-lld.exe` 116.91 MB（122,592,768 字节），不可内嵌进 CLI；同样依赖 MSVC/SDK 导入库。体积不可接受，排除。

### 8.4 结论

当前 native 后端在 Windows 上仍要求本机存在 MSVC 工具链（VS Build Tools 或 SDK）；「零工具链出 native 二进制」三条路径本轮均未落地。零工具链可用的只有 vm bundle（§0）。正面自研路线见 §8.5。

### 8.5 自研静态链接器路线（目标机零工具链） `[partial]`

开发机修改 `crates/wang-aot/src/runtime_types.c` 后，须先用 `pwsh -NoProfile -File scripts/build-aot-runtime.ps1` 重新生成运行时对象，再构建 CLI。只重建 Rust 不能替换旧的内嵌对象。非空查找串的 `Replace` 先测算匹配长度，再写入最终字符串；用 `wang test examples/replace.test.wang` 和同命令加 `--native` 检查跨页源码改写、扩容、删除和原字符串保持。

目标：目标机不装 MSVC / cc / Rust；产物不含 cgo / C++ / Rust 依赖；可执行文件由 wang 自己链接。全目标覆盖：Windows x64/ARM64、Linux x64/ARM64（musl）、macOS x64/ARM64。

**现状（2026-12-08 本机实测）**：自研链接器模块 `crates/wang-aot/src/linker/{mod,coff,elf,macho}.rs`。Win x64 可重定位 PE32+ 切片在干净 PATH 下自链运行，输出 `hello wang, total = 10`、退出 0；Linux x86_64 静态 ELF 演示在云主机实跑 `wang elf static ok`、退出 0，`file` 标 `statically linked`；Mach-O x64 骨架可被 `file` 识别为 64-bit x86_64 executable（无 macOS 环境，未执行）。`cargo test -p wang-aot` 6 passed（hello 自链、多 obj 去重、缺运行时报修复提示、ELF/Mach-O 头结构校验）。内部链接器错误归类 `AotErrorKind::LinkerInternal`，**不可降级 VM**。

**目标状态表**：

| 目标 | 格式 | 自研链接 | 运行时 freestanding | 证据 / 阻塞 |
|---|---|---|---|---|
| Windows x64 | PE32+ | `[implemented: fixed base]` | `[implemented]` | 合并 COFF 对象、按 DLL 分组导入、COMDAT 去重。镜像固定 `0x400000`，设 `RELOCS_STRIPPED`，不开 `DYNAMIC_BASE`。默认在 `.idata` 之后按实际编码大小写 `.reloc`，同步计算 SizeOfImage；DIR64 记录不含 ADDR32，不能据此移动基址。`WANG_AOT_RELOC=off` 只用于调试目录生成。 |
| Windows ARM64 | PE32+ | `[blocked]` | `[blocked]` | 缺 ARM64 COFF 机器类型识别、`ARM64_RELOC_*` 重定位；本机无 ARM64 硬件 / ARM64 PE 验证环境。 |
| Linux x86_64-musl | ELF64 | `[partial: writer + syscall demo]` | `[blocked]` | 静态 ELF64 写出器已落地（ELF 头 / 3 个 PT_LOAD / `.text/.rodata/.data/.bss/.shstrtab`），直 `write`/`exit` syscall 演示在云主机 x86_64 Debian 实跑 `wang elf static ok`、退出 0，`file`：`ELF 64-bit LSB executable, x86-64, statically linked, stripped`。**阻塞**：Cranelift ELF 对象读取、`R_X86_64_PC32/PLT32/64` 重定位应用、Linux freestanding syscall 运行时 obj 尚未落地。 |
| Linux aarch64-musl | ELF64 | `[blocked]` | `[blocked]` | 缺 AArch64 ELF 头 / 程序头 / `R_AARCH64_*` 重定位；云主机无 `qemu-aarch64`，本机无 ARM64 硬件。 |
| macOS x64 | Mach-O 64 | `[partial: skeleton]` | `[blocked]` | 骨架写出器：MH_MAGIC_64、`LC_SEGMENT_64`（`__TEXT/__text`）、`LC_MAIN`；Linux `file` 识别 `Mach-O 64-bit x86_64 executable`。**未执行验证**：无 macOS 主机 / 交叉工具链；缺 `X86_64_RELOC_*`、真实装载段对齐与 dyld 校验。 |
| macOS ARM64 | Mach-O 64 | `[blocked]` | `[blocked]` | 缺 ARM64 Mach-O 头 / `ARM64_RELOC_*`；无 macOS 环境。 |

**A. 运行时去 CRT 清单（当前 `runtime.c` 依赖面）**：

- 堆：`malloc/calloc/free` → 平台原语（Windows `VirtualAlloc/VirtualFree`；Linux `mmap/munmap`；macOS `mmap`）自建 bump / 分区堆。
- IO：`stdout/stderr`、`fwrite/fputs/fputc/printf/snprintf/fflush`、文件 `fopen/fread/fwrite/fclose/fseek` → `WriteFile` / `write` 系统调用；数字转字符串手写。
- 字符串：`memcpy/memcmp/memset/strchr/strcmp/strerror` 手写内联。
- 线程 / 同步：Windows 已直接用 kernel32（`CreateThread` / `CRITICAL_SECTION` / `CONDITION_VARIABLE`）；非 Windows 去 pthread → Linux `clone` + `futex`（macOS 方案暂缺，阻塞）。
- TLS：`__declspec(thread)` / `_Thread_local` 在 freestanding 下由链接器分配 TLS 目录。
- 插件段（`dlopen` / `GetProcAddress` / 自解析 trailer）：`--no-plugins` 路径先裁掉；plugins 模式随链接器二期。
- 入口：自写启动桩（`mainCRTStartup` / `_start`），调生成的 `main` 后 `ExitProcess` / 退出 syscall；不依赖 CRT 启动代码。
- 约束：运行时源文件不得出现 `<stdio.h>` / `<stdlib.h>` / `<pthread.h>` / `<dlfcn.h>` 等 CRT 头。

**B. 链接器组件（每格式）**：

1. 读 Cranelift 目标文件 + 内嵌运行时目标文件（CI 预编译，按 target 分表 `include_bytes!`；目标机无编译器）。
2. 段合并（`.text/.rdata/.data/.bss`）、VA 分配、符号解析、重定位应用（PE `ADDR64/ADDR32NB/REL32/REL32_n/SECREL`；ELF `R_X86_64_PC32/PLT32/64` 及 AArch64 对应项；Mach-O `X86_64_RELOC_*` / `ARM64_RELOC_*`）。
3. 自写可执行头；Windows 生成导入表（仅 kernel32 / ntdll 若干函数）；Linux / macOS 直接 syscall，无动态依赖。
4. 运行时目标文件预编译：dev/CI 期由 `scripts/build-aot-runtime.ps1` 探测 vcvars，固定参数 `/nologo /O2 /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /c` 编译 `runtime.c`（存在时加 `runtime_types.c`）到 `crates/wang-aot/assets/`，打印每个 obj 的 SHA256 与体积；obj **不入库**（`git rm --cached` + `.gitignore`），构建期 `build.rs` 扫描 `assets/*.obj|*.o` 生成内嵌清单，缺失时链接期报修复命令，不回退 `link.exe`/VM。发布期 CI 按 target 分表 clang 预编译各目标 `.o`。

**C. 落地顺序**：

1. **Windows x64 纵向切片**：`hello.wang` 已在干净 PATH（无 `cl/cc/rustc/lld`）下自链运行、与解释器逐字节一致；`tour.wang`/`gc.wang` 待类型系统放开后同口径验证。
2. **Linux x86_64-musl 静态 ELF**：能产出，`file` 显示 `statically linked`；本机无 Linux，须 CI/容器验证。
3. **ARM64（Win/Linux/macOS）与 macOS x64**：先列确切阻塞（缺哪段重定位 / 哪段启动代码），再逐项补。

**D. 兼容**：

- 旧 `cl` / `cc` 路径保留为显式调试选项；默认路径切到自研链接器后不得再有静默降级。
- 内部链接器错误归类 `LinkerInternal`，不可降级 VM。

**阻塞点与降级**：

- Win x64 hello 切片已跑通；剩余阻塞：① 类型系统未放开 struct/容器/数组/DateTime 等，`tour`/`gc` 到不了链接阶段；② plugins-on 的宿主提取与 `LoadLibrary`/`dlopen` 绑定未在 freestanding 实现；③ ELF64/Mach-O/ARM64/macOS 未做，本机无对应验证环境。
- 降级：`WANG_AOT_CC=1` 走旧宿主 C 工具链 debug 路径；无工具链时显式 `--vm` 出 bundle。自研链接器缺陷归 `LinkerInternal`，不静默降级。
- thunk 问题延续 §8.1 阻塞点 1：每程序生成的 C thunk 需改由 Cranelift 直接发射成第二个目标文件，否则 `Task.Launch` 程序仍需 C 编译。

## 9. 测试

`crates/wang-cli/tests/cli_tools.rs` 覆盖：

- `build-bin` 默认产出可执行文件并与解释器输出一致；
- 默认构建把插件宿主嵌进可执行文件，不产生 `wang_host` 伴随文件；
- 递归 + `for` + 字符串插值；
- 不支持的 `class` 在 `native`/`auto` 后端显式失败，不静默降级出 VM 包；
- `--backend vm` 仍能产出 VM 包并运行；
- `build-bin --mode lib` 拒绝；
- `build-cpp --no-plugins` 不复制宿主。

`crates/wang-cli/src/bundle.rs` 单测覆盖：载荷逐字节往返（含非 UTF8/ NUL 二进制）、纯运行时无载荷、损坏 trailer 拒绝、零长度载荷拒绝、bundle 套 bundle 替换旧 trailer、trailer 单独存在不构成 bundle、运行时与产物同路径拒绝。

原生测试链路本机实测（2026-12-07，Windows x64，VS2022）：

- 通过用例：`test add_and_compare ... ok`、`test string_equal ... ok`，退出 0；
- 失败用例：stderr `assertion failed`，stdout `test fails_on_purpose ... FAILED`，退出 1；
- 不支持用例（数组）：`UnsupportedFeature: AOT does not support type `[int32]` yet`，不产出二进制；
- 目录汇总：`native: 2 passed, 1 failed, 1 unsupported, 3 file(s)`。

临时本机 harness（需 MSVC）在验证后已从 `crates/wang-aot/tests/` 移除，避免无工具链的 CI 被卡住；`wang-aot` 常驻单测只覆盖纯函数注解判定。

AOT 语义回归命令：

```powershell
cargo test -p wang-aot -p wang-cli
cargo check --workspace
```

新增 AOT 特性时，至少补一个“解释器输出 == AOT 输出”的用例；错误路径要断言构建失败与错误分类，而不是只看退出码。

## 9.5 自研 PE 链接器阶段的四个坑（2026-12-10 实测）

这一阶段的四条结论都是实测踩出来的，改动 `runtime.c` / `runtime_types.c` / `linker/coff.rs` 时不要回退。

1. **`task.spawn` 的 thunk 必须在模块内生成**。早先靠 C 侧导出 `wang_task_thunk_N`，自研链接器没有 C 编译步骤，这些符号变成未解析导入，link 直接失败；走 `cl` 又撞 `wang_rt_free_str` 的 LNK2001。正解是用 `Context` + `FunctionBuilder` 在模块里定义 `Linkage::Local` 的 thunk：从 `raw + 8*(i+1)` 取参数，按 `cl_type` 做 `ireduce(I8)` / `bitcast(F64)` 后调目标函数。注意 cranelift 0.138 里 `MemFlags` 是 interned handle，`load`/`bitcast` 要传 `MemFlagsData`。
2. **freestanding 段必须自带线程实现**。`runtime.c` 里真正的线程代码在 `#ifndef WANG_FREESTANDING` 分支，而自研链接器只吃 freestanding obj；不补就会静默走 no-op stub，协程一个 worker 都不跑。现在 freestanding 段用 Win32 `CreateThread`/`WaitForSingleObject` 实现 `wang_task_ctx_new`/`spawn`/`join`/`done`，`cancel` 仍为 0（无协作取消）。`Task.Join()` 等待线程结束后按 `done && !cancelled && !token-cancelled` 返回 true/false，不再恒返 0。
3. **多线程下堆必须加锁**。全局 bump arena + free list 无锁，两个 worker 并发分配会写坏堆（表现为第二 tick 就 AV）。`InterlockedCompareExchange` 作自旋锁在 x64 上不可行——MSVC 内联它、kernel32 不导出该名字，进程直接 `0xC0000139 STATUS_ENTRYPOINT_NOT_FOUND`。改用 `InitializeCriticalSection`/`EnterCriticalSection`/`LeaveCriticalSection` + 64 字节静态 `RTL_CRITICAL_SECTION` 缓冲，原函数改名 `*_unlocked` 再包锁。
4. **`__ImageBase` 必须解析为 RVA 0**。MSVC 对静态数组用 `lea reg,[rip+__ImageBase]` + `ADDR32NB`(RVA) 寻址；链接器若把 `__ImageBase` 当成 `runtime.c` 里那个同名 C 变量（`.data` 里的地址），`t_sys_handles[id-1]` 会算成 `基址 + 0x13B08 + id*8`，必然 AV。现象很有欺骗性：单独调 `Sys.FsClose(h)` 必崩，加两行打印又"自愈"。修法是在 `resolve_sym()` 开头特判 `__ImageBase → Defined(0)`。
5. **导入目录里 DLL 名必须整体先写**。原实现把 DLL 名字符串和 20 字节 descriptor 交错追加（name0, desc0, name1, desc1…），加载器按固定 20 字节步长遍历，第二个 DLL 的 descriptor 落到名字串中间 → 该 DLL 的导入永不解析，IAT 里留着链接期写的 name RVA，第一次 `call WSAStartup` 就跳到 `.idata` 里 AV。现在先写全部 DLL 名，再连续写描述符数组（4 字节对齐）+ 20 字节 NULL 终止符。

### 跳转表

MSVC 密集 `switch` 会生成 `.rdata` 里的 32 位绝对偏移跳转表，早先受高基址（`0x1_4000_0000`）截断影响不可用。现在基址固定 `0x400000` 且 ADDR32 按 VA 重定位，理论上已可用；`t_json_kind`/base64 等 4-case switch 路径在各 native 用例中未再崩溃。仍保守：新增 C 侧密集 switch 先用 if 链，等专门探针覆盖后再放开。

### 当前 native 覆盖面（2026-12-10）

- 基线 native 套件 228 passed / 0 failed / 38 file(s)；本车道 `math.test.wang` 新增 3 个用例（`math_float_builtins`、`list_join_strings`、`math_int_builtins`），解释器与 `--native` 均通过。当前共享工作树里 native 未过的用例集中在 io 门面文件句柄往返（`io.test.wang`、`tests.test.wang::test_io_handle_roundtrip`、watch/seek），属 io 车道进行中工作，与 math/join/字符串拼接无关。
- `wang test crates\wang-core\stdlib\tests --native`：除 io 门面往返用例外，既有 stdlib 用例 0 failed。
- `math.*` 浮点内建与 `List<string>.join` 落地：native 产物与解释器逐字节一致；大字符串构造实测 640×360 级（691200 个字节对）：预热后稳态直拼 `"00"` ×691200（约 1.38 MB）native 约 124–168 ms，list+join 拼 1.32 MB hex 约 458–494 ms（debug CLI；冷启动首跑含进程/杀软开销会偏高），线性无 O(n²) 退化；同程序解释器 list+join 路径 16947 ms。
- 有界 `channel`（create/send/try_send/receive/try_receive/receive_or/close/closed/len/capacity）在 freestanding 段落地：每通道独立临界区 + 1 ms 轮询，不需要 CRT 条件变量。
- `Task.Cancel` / `token.cancel` 从 no-op 变成真语义：token 是共享 arena 上的 64 位标志，任务在 `Time.SleepMs` 与通道阻塞点轮询；被取消的任务自行 `ExitThread` 并把 `done` 置位，`Task.Join()` 立刻返回，不再死锁（此前 `examples/tests.test.wang` 会挂在这里）。
- `Reflect.FieldSet` 对裸标识符接收者可用：checker 不给调用实参节点写类型时，回退到 `FnState` 记录的字面声明类型。
- `fs.open_writer` / `Writer.write_chunk` / `Reader.read_chunk` 等把句柄包进类实例的封装，native 与解释器输出一致。
- `net.*` 全量（TCP connect/listen/accept/send/recv + hex 变体、UDP、timeout、local/peer addr、close）本机回环 echo 端到端通过；仅 Windows/winsock2，交叉目标见 `docs/cross-compilation.md` 7.4。
- `task.spawn` 多线程在 `examples/coroutine.wang` native 下全部 worker 事件可达（交错顺序不保证）。
- **未绑定 `extern fn` 不再静默返 0**：native 编译在调用点显式报错 `extern function `<name>` is not bound by the host`（带函数名），extern 声明不会被编译成零返回桩；Rust 回归用例 `extern_unbound_fails_with_function_name` 锁定该行为。
- **`Task.Join()` 与解释器对齐**：等待任务完成后返回 `true`（被取消才返回 `false`），共享状态经通道在 join 后可见；`task.test.wang::launch_join_completes_and_state_visible` 双后端通过。
- **顶层 `var`/`let` 模块级全局落地**：native 为每个全局分配一个 8 字节可写槽位，在装载期（`main` / 测试入口之前）按解释器排序口径一次性求值 initializer 并落槽；可变全局跨函数持久，容器全局共享同一实例，不再在构建期拒绝（`cannot assign unknown variable`），也不再每次访问重建。`global.test.wang` 双后端通过；256 项查表 100 万次（debug 构建）native 4 ms vs 解释器 4274 ms，两端 `acc=127500000` 一致。初始化时机为装载期，禁止懒初始化。

### 内存与释放（2026-12-10 实测，`WANG_AOT_MEMSTATS=1`）

探针：`while i < 200000 { let s = "x" + "{i}"; total += s.len(); }`，native 构建。

| 状态 | alloc_bytes | free_bytes | cur_bytes | peak_bytes |
|---|---|---|---|---|
| 加临时串回收前 | 67,200,336 | 224 | 67,200,112 | 67,200,336 |
| 加临时串回收后 | 48,000,336 | 44,800,224 | 3,200,112 | 3,200,336 |

做法：`FnState.temps` 记录"本次语句 lowering 自己分配出来的字符串"（字面量、插值结果、concat 结果）。字符串 `a + b` 一定会拷进新缓冲区，所以两个操作数里属于本次 lowering 的那些在 call 返回后即可 `wang_rt_free_str`；`s = s + rhs` 的 in-place 路径同样释放 rhs 临时值。来自变量的操作数是借用，绝不释放。

**借用串绑定拷贝（2026-12-10 修复 prometheus native 红点）**：解释器字符串不可变、按 Rc 共享；AOT 的 `WangStr` 是显式所有权。把一个借用句柄（全局槽位、字段、容器元素、参数别名）的 `string` 绑进局部 `var` 时，codegen 先按非破坏拼接（`wang_str_concat_imm`）拷一份私有缓冲区再入槽，避免后续 in-place 拼接在扩容时释放/覆写源所有者。参数别名仍走非破坏拼接保护，不拷贝；`FnState.borrowed` 跟踪被借用的局部变量，借用 lhs 的复合 `+=` 一律走非破坏路径。已知边界：跨 `if` 分支 / 循环回边的局部句柄 SSA 合并仍依赖 Cranelift 前端变量机制，长生命周期字符串的槽值回收仍是 `[partial]`（见下）。

剩余 3.2 MB 是"每个迭代把新串存进同一个局部变量、旧值无人回收"的部分——`let` 重绑定的槽值回收需要逃逸分析/ARC，当前 `[partial]`，见 `PLAN-2.0.md`。

性能对照（Windows x64，debug CLI，同机同参）：

- 计算密集探针：native 96 ms vs 解释器 1,179 ms（约 12 倍）。
- `examples/tour.wang`：native 74–79 ms vs 解释器 75–98 ms——两者都被进程启动与容器/json/yaml 初始化主导，stdout 逐字节一致。

## 10. 后续

- `main(args: [string])`（任务入口参数装箱）；`Os.Args()` 已在 Windows x64 native 透传（`skip(1)`，见 `docs/os.md`），Linux/macOS freestanding 命令行捕获仍待接线；
- 类/字段/方法/容器；
- 字符串内存管理（当前 `WangStr` 由 C 运行时分配，长生命周期服务需要 arena 或引用计数）；
- 自动 GC 或所有权模型；
- 更多内置库；
- 原生函数级热插件与活跃帧安全；
- 更完整的交叉工具链探测与缓存键。
