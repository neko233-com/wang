# Cranelift AOT：`wang build-bin`

> 状态：**[implemented: core subset]**。`wang build-bin` 默认走 Cranelift AOT，不再内嵌 `.wanglib`，不再启动 VM。旧行为保留为 `wang build-bin --vm`。
>
> `wang build-cpp`（wang2cpp → C++）仍是覆盖完整语言面的原生后端，见 [`./aot.md`](./aot.md)。本文只描述 `crates/wang-aot`。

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
| `crates/wang-aot/src/runtime.c` | `WangStr`、字符串拼接/格式化、`io.print*`、panic、插件 bootstrap |
| `crates/wang-cli/src/main.rs` | `build-bin` 参数与 AOT/`--vm` 分流 |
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
- 内建：`io.print`、`io.println`，支持 `string` / 整数 / 浮点 / `bool`。
- 递归调用与多层调用；只编译从 `main` 可达的函数。
- `wang func`、`task.launch`、`task.launch_with`、`Channel<T>`、`Task`、`Cancellation`；`send` / `receive` / `trySend` / `tryReceive` / `receiveOr` / `close` / `isClosed` / `len` / `capacity`。
- 协作取消：`cancel.token`、`token.cancel`、`task.cancel`、`task.join`、`isDone` / `isCompleted` / `isCancelled`；循环与阻塞通道等待会轮询取消标志。
- AOT 任务使用固定上限的 M:N 工作线程池（默认最多 32 个热线程，阻塞时按需增长到 1024），不再为每个 `wang func` 创建一条 OS 线程。
- 原生 `main(int argc, char** argv)` 包装器。

### 3.2 明确不支持（构建期报告原因）

- `class` / `struct` / `interface`、字段访问、方法调用、构造字面量。
- `List` / `Map` / `Set` / `Queue` / 数组 / 索引。
- `async` / `await`；`channel.select`、反射、注解读取。
- 全局可变变量。
- 除 `io.print*`、`time.*`、`channel.*`、`task.*`、`cancel.*` 外的多数内置库命名空间。
- `main(args: [string])`。

遇到不支持的特性时，编译器打印 `AOT does not support ...` 的具体原因。非交叉的 `build-bin` 随后回退到自包含 VM 包（stderr 明确提示）；`--target` 交叉构建直接失败；`--vm` 可在一开始就强制 bundle。`build-cpp` 仍是完整语言面的原生路径（需要 C++ 工具链）。

## 4. 命令

```powershell
# 默认：Cranelift AOT
wang build-bin examples\hello.wang -o build
.\build\hello.exe

# 高性能网关：编译掉插件 bootstrap
wang build-bin examples\hello.wang -o build\gateway --no-plugins

# 旧 VM 包（运行时 + 内嵌 .wanglib）
wang build-bin examples\tour.wang -o build\vm --vm

# 交叉编译（需要目标 C 工具链）
$env:TARGET_CC = "x86_64-linux-gnu-gcc"
wang build-bin examples\hello.wang -o build\linux --target x86_64-unknown-linux-gnu --no-plugins
```

`--mode server|app` 仍写入 `wang.pack.json`，AOT 目标标记为 `bin-aot`。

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

这适合高性能网关：没有 `dlopen`，没有宿主解压，二进制的启动路径只剩 AOT `main`。Windows hello-world 实测：默认内嵌宿主约 3.6 MiB，`--no-plugins` 约 140 KiB。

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

本机实测（Windows x64，release CLI，2026-12-07）：

| 产物 | 体积 |
|---|---|
| `build-bin` hello（内嵌插件宿主） | 约 3.6 MiB，单文件 |
| `build-bin` hello（`--no-plugins`） | 约 140 KiB，单文件 |
| `build-cpp` hello | 约 549 KiB |

体积会随程序、优化和链接器变化；这里只记录量级，不作为跨机器承诺。

## 8. 测试

`crates/wang-cli/tests/cli_tools.rs` 覆盖：

- `build-bin` 默认产出可执行文件并与解释器输出一致；
- 默认构建把插件宿主嵌进可执行文件，不产生 `wang_host` 伴随文件；
- 递归 + `for` + 字符串插值；
- 不支持的 `class` 会打印原因并回退到自包含 VM 包（非 `--target`）；
- `--vm` 仍能产出 VM 包并运行；
- `build-bin --mode lib` 拒绝；
- `build-cpp --no-plugins` 不复制宿主。

AOT 语义回归命令：

```powershell
cargo test -p wang-cli --test cli_tools
cargo test --workspace
```

新增 AOT 特性时，至少补一个“解释器输出 == AOT 输出”的用例；错误路径要断言构建失败，而不是只看退出码。

## 9. 后续

- `main(args: [string])` 与 `os.args()`；
- 类/字段/方法/容器；
- 字符串内存管理（当前 `WangStr` 由 C 运行时分配，长生命周期服务需要 arena 或引用计数）；
- 自动 GC 或所有权模型；
- 更多内置库；
- 原生函数级热插件与活跃帧安全；
- 更完整的交叉工具链探测与缓存键。
