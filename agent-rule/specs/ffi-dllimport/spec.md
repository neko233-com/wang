# ffi-dllimport — 外部 DLL 绑定与 C ABI 类型映射

> 范围：`extern "xxx.dll" { ... }` 绑定、C ABI 类型映射、调用约定、加载策略、AOT 导入表生成、unsafe 边界。
> 不含：内置平台库本身（`stdlib-platform`）、插件宿主（`aot-plugin-host`）。
> 实现：`extern` 声明与 AOT 符号声明已有基础；DLL 绑定、类型映射、导入表生成 [planned]。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| D1-syntax | `extern "<dll>" { fn ... }` 与单函数形式 | [planned] |
| D2-type-map | Wang 类型 ↔ C ABI（LPCWSTR/LPCSTR/HANDLE/回调） | [planned] |
| D3-repr-c | `@repr(c)` 结构体布局与对齐 | [planned] |
| D4-calling | x64 默认 ABI、`@stdcall`/`@cdecl`、ARM64 | [planned] |
| D5-loading | 惰性 `LoadLibraryW`+`GetProcAddress`，`@static` 生成导入表 | [planned] |
| D6-parity | 解释器与 AOT 同语义、同错误文本 | [planned] |
| D7-unsafe | `extern` 默认 unsafe，裁切下未声明 DLL 不得加载 | [planned] |

## 约束

- **D2** `string` 默认按 UTF-16 传 `LPCWSTR`；`@ansi` 按 UTF-8→ACP 传 `LPCSTR`；转换失败 MUST 返回错误而非空指针。
- **D3** 结构体字段按 C ABI 对齐，`sizeof/alignof` 必须与 MSVC 一致（用 `@repr(c)` 校验测试）。
- **D5** 缺函数 MUST 在首次调用时报 `E_DLL_SYMBOL`（含 DLL 与符号名），不得启动期崩溃；`@static` 模式下由自研链接器写 PE 导入表。
- **D6** 解释器走动态加载、AOT 走导入表，同一测试文件两边输出一致。
- **桌面宠物验收**：`examples/desktop_pet.wang` MUST 覆盖分层窗口透明、点击穿透、置顶、托盘、全局热键、DWM 阴影、Per-Monitor DPI 七项。
