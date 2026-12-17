# ffi-dllimport — 外部动态库绑定与 C ABI 类型映射

## Purpose

> 范围：`extern "<lib>" { ... }` 绑定、C ABI 类型映射、调用约定、加载策略、AOT 导入表生成、unsafe 边界。
> 不含：内置平台库本身（`stdlib-platform`）、插件宿主（`aot-plugin-host`）。
> 实现：解释器侧跨平台加载抽象（`ffi_loader.rs`）与三套 ABI 槽位模型（`ffi_abi.rs`）已落地；
> Win64 已在 Windows x64 实跑；SysV AMD64 / AAPCS64 仅槽位单测覆盖，未在目标平台实跑。

## Requirements

### Requirement: ffi-dllimport 约束

外部库声明 MUST 遵循下列 ABI 和类型限制；不支持的声明必须显式报错。

#### Scenario: 动态库缺少指定导出

- **WHEN** 动态库缺少指定导出
- **THEN** 首次调用明确报告库名和符号。

**ffi-dllimport 约束与验证依据**

**总览**

| 需求 | 主题 | 状态 |
|---|---|---|
| D1-syntax | `extern "<lib>" { fn ... }`、单函数形式与 `Lib.Open/sym/close` | [implemented] |
| D2-type-map | Wang 类型 ↔ C ABI（标量 / 指针 / 出参缓冲） | [partial] |
| D3-repr-c | `@repr(c)` 结构体布局与对齐 | [planned] |
| D4-calling | Win64 / SysV AMD64 / AAPCS64 三套约定与槽位分配 | [partial] |
| D5-loading | 惰性 `LoadLibraryW`/`dlopen`+`GetProcAddress`/`dlsym`，`@static` 生成导入表 | [partial] |
| D6-parity | 解释器与 AOT 同语义、同错误文本 | [partial] |
| D7-unsafe | `extern` 默认 unsafe，裁切下未声明库不得加载 | [planned] |
| D8-raw-call | 裸函数指针间接调用 `Ptr.Resolve` + `Ptr.CallI32/i64/ptr/f64/void`、`Ptr.ReadCstr` / `Ptr.ToCstr` / `Ptr.LoadU8` | [implemented] |

**约束**

- **D2** 支持按值传递的标量：`int*` / `uint*` / `ptr` / `byte[]` / `memview`（指针位）、`float64` / `float32`。结构体 / 枚举按值传参 / 返回 MUST 显式报错，出参一律 `ptr` 指向调用方缓冲。
- **D4** 三套约定的寄存器文件、溢出栈规则、shadow space 与返回寄存器以 `docs/ffi.md` §2 槽位表为准；槽位分配必须有可断言的单测（0..10 参、混整型/浮点）。Win64 为唯一已目标平台实跑的约定；SysV AMD64（Linux x86_64）与 AAPCS64（Android/Linux/macOS ARM64）未在目标机器实跑前，文档 MUST 标注“未在目标平台实跑”，不得写成已端到端支持。
- **D5** 缺库 / 缺符号 MUST 在首次调用时报错（含库名、符号名与平台明细），不得启动期崩溃或静默返回 `0`；错误文本见 `docs/ffi.md` §5，是可被测试断言的接口。`@static` 模式下由自研链接器写 PE 导入表仍为 `[planned]`。
- **D6** 解释器走动态加载、AOT 走运行时解析器 `wang_ffi_resolve`，同一测试文件两边输出一致；非 Windows hosted 解析器走 `dlopen`/`dlsym`，freestanding（自研 PE 链接器）分支仅服务 Windows x64。
- **D7** `extern` 默认 unsafe；模块裁切（`wang.project.toml [modules]`）下未声明库的 `import` / 内置 / 反射入口在 check 阶段拒绝。
- **D8** `Ptr.Resolve` 解析导出到裸地址；`Ptr.Call*` 经 `call_indirect` 按 Win64 约定调用。空指针被调地址 MUST 显式 `wang_fail` 退出 1，不得落到访问冲突。`Ptr.Alloc` 返回的缓冲 MUST 零初始化（两侧一致）；`Ptr.ReadWide` 在 VM 和 Cranelift 中 MUST 按 UTF-16LE 解码至首个零码元，最多 256 个码元，孤立代理项替换为 U+FFFD。`Ptr.ReadWide` 和 `Ptr.ReadCstr` 对空指针 MUST 报错，从已知分配内起读 MUST 在缓冲末尾停止，不读残缺码元。`Ptr.ToCstr` 接受字符串表达式，复制到调用方须释放的独立缓冲。`Ptr.Store*` 第二参数保留实参类型，不把负常量或指针强制标为 any。裸调用由 checker 限制为最多 14 个实参（浮点最多 8 个），不含函数地址。

**显式拒绝（遇到必须显式报错，不得静默截断）**

- 结构体 / 枚举按值传参、按值返回。
- 变参 / 可变参数函数。
- 函数回调指针（Wang 闭包 / 函数转 C 回调地址）。
- 浮点参数 > 8；标参总数 > 14。
- 整型 / 浮点混类不整体拒绝；Win64 原生调用按参数位置分配槽位。Windows x64 MSVC 的普通解释器在 0 或 1 个参数时允许整数、指针和浮点槽；固定两个参数时，每槽限 `int32` / `uint32` / `int64` / `uint64` / `float32` / `float64`，结果限同一类型集合或 `void`。声明、实际参数数量与两个实际值全部通过后才解析导出，使用确切的 ABI 位宽，不填充位置。其他双参数形状、Win64 VM 至少三个参数、其他平台 VM 浮点或双参数调用在解析前拒绝；不扩大回调、变参、裸指针调用或静态导入。已有 Windows 0／1 参数局部实机证据，固定双参数新增范围待验。

### Requirement: Hosted native 指针与 ABI
64 位 Linux hosted Cranelift MUST 支持零初始化分配、按地址偏移的整数与浮点读写、指针槽、独立 UTF-8 C 字符串和释放，空地址、在已知缓冲内起始的越界访问与重复释放必须明确失败。标量调用使用目标约定，不得把 Windows API 当作 POSIX 接口；缺库或符号不得静默返回零。

#### Scenario: 独立缓冲
- **WHEN** 指针存入对象或列表、按宽度读写，或构造临时表达式的 C 字符串
- **THEN** 字节精确，字符串结尾为零，对非分配基址的释放显式报错。

#### Scenario: UTF-16LE 指针读取
- **WHEN** `Ptr.ReadWide` 读取包含代理对的缓冲或未对齐、末尾仅余单字节的已分配缓冲
- **THEN** 合法代理对合成一个 Unicode 字符，末尾单字节不解码，且不访问分配范围以外的字节。
