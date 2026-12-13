# build-profiles — server / app / lib 打包模式

## Purpose

> 范围：`wang build --mode`、`wang build-cpp --mode`、`wang build-bin --mode`、`wang build-lib` 的产物形态、编译选项与 `wang.pack.json` 元数据。
> 不含：交叉编译目标矩阵（见 [`../distribution/spec.md`](../distribution/spec.md)）、`.wanglib` 装载语义（见 [`../wanglib-packaging/spec.md`](../wanglib-packaging/spec.md)）。
> 实现：`crates/wang-cli/src/main.rs::cmd_build` / `cmd_build_bin` / `cmd_build_lib`、`crates/wang-core/src/codegen.rs::BuildMode`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-modes | 三个打包模式与 CLI 入口 | [implemented] |
| R2-native-flags | server / app 的编译与链接选项 | [implemented]；app 窗口宿主 [planned] |
| R3-lib-archive | lib 模式写入 `.wanglib` | [implemented] |
| R4-manifest | `wang.pack.json` 元数据 | [implemented] |
| R5-boundaries | 模式边界与禁止事项 | [implemented] |

---

## Requirements

### Requirement: R1-modes — 三个打包模式与 CLI 入口 [implemented]

`wang build` MUST 接受 `--mode server|app|lib`；`wang build-cpp` MUST 接受 `--mode server|app`；`wang build-bin` MUST 接受 `--mode server|app`，但当前只记录元数据、不产生 AOT 编译差异；`wang build-lib` MUST 继续作为 `.wanglib` 的专用入口。未知模式 MUST 报 `unknown build mode` 并以非 0 退出。

#### Scenario: R1-modes 场景
- **Given** `examples/hello.wang`，**When** `wang build-cpp examples/hello.wang --mode server -o build/server`，**Then** 生成 `build/server/hello.exe` 与 `build/server/wang.pack.json`。
- **Given** 同一文件，**When** `wang build-cpp examples/hello.wang --mode app -o build/app`，**Then** 生成 app 模式元数据，二进制可运行。
- **Given** `--mode nonsense`，**When** 构建，**Then** stderr 含 `unknown build mode`，退出码非 0。
- **Given** `--mode lib --target wasm`，**When** 构建，**Then** 报 `lib packaging writes a .wanglib; use --target native`。

**R1-modes 约束与验证依据**

- 依据：`main.rs` 的 `Command::Build` / `Command::BuildCpp` / `Command::BuildBin` / `Command::BuildLib`；`codegen::BuildMode::parse`
- 约束：模式名大小写不敏感，内部归一化为小写；`build --mode lib` 且 `--target` 非 `native` 时 MUST 报错，不得静默产出错误格式。
- 约束：`build-bin` 的默认模式是 `server`；`build-bin --mode lib` MUST 显式拒绝并提示 `build-lib`。

### Requirement: R2-native-flags — server / app 的编译与链接选项 [implemented]

`build-cpp`（以及 `build --target native`）的 native 构建 MUST 使用 C++17、`-O2`、`-DNDEBUG`，并按模式追加 `-DWANG_MODE_SERVER` 或 `-DWANG_MODE_APP`；MSVC MUST 追加 `/OPT:REF /OPT:ICF` 链接折叠；非 Windows 宿主 MUST 追加 `-s` 去除符号。`build-bin` MUST NOT 应用这些 C++ 编译选项，因为该路径不生成 C++。

#### Scenario: R2-native-flags 场景
- **Given** Windows + MSVC，**When** `wang build-cpp examples/hello.wang --mode server`，**Then** `.build.bat` 含 `-DWANG_MODE_SERVER` 与 `/OPT:REF`，产物运行输出 `hello wang, total = 10`。
- **Given** Unix 宿主与 `CXX=c++`，**When** app 构建，**Then** 编译参数含 `-DWANG_MODE_APP` 与 `-s`。

**R2-native-flags 约束与验证依据**

- 依据：`codegen.rs::build_native_mode` 的 MSVC `.build.bat` 与 Unix `c++` 分支
- 约束：Windows 路径 MUST 去掉 `\\?\` 前缀；`/Fo` MUST 指向具体 `.obj`，不得以反斜杠结尾。
- 约束：app 模式当前不链接窗口/GPU 宿主，`WANG_MODE_APP` 只是预留编译期开关；文档不得描述为已支持桌面窗口。
- 约束：`--emit-cpp` MUST 只写 `.cpp`，不调用编译器，也不写 `wang.pack.json`。

### Requirement: R3-lib-archive — lib 模式写入 `.wanglib` [implemented]

`lib` 模式 MUST 产出 `.wanglib` 源码归档，并 MUST 复用 `wanglib::pack_for` 的 target 校验（`server` / `android` / `ios`）。归档 MUST 可被 `wang run <file>.wanglib` 装载执行。

- 依据：`main.rs::cmd_build_lib`、`wanglib::pack_for`
- 约束：lib 模式不是原生静态库，不隐藏源码；不得在文档中写成 `.a` / `.so`。
- 约束：`.wanglib` 的 target 元数据不阻止服务端解释器执行，但移动端宿主桥接仍为 `[partial]`（见 mobile-hot-update）。

#### Scenario: R3-lib-archive 场景
- **Given** `examples/hotpatch`，**When** `wang build --mode lib -o build/hotpatch.wanglib`，**Then** 生成归档与 `hotpatch.pack.json`，`wang run` 输出 `server room-42 generation=1`。

### Requirement: R4-manifest — `wang.pack.json` 元数据 [implemented]

每次非 `--emit-cpp` 的 `build-cpp` / wasm 构建 MUST 在输出目录写 `wang.pack.json`；`build-bin` MUST 在输出目录写同名清单且 VM 为 `target = "bin"`、Cranelift 为 `target = "bin-aot"`；每次 `.wanglib` 构建 MUST 在归档旁写 `<stem>.pack.json`。文件 MUST 是 UTF-8 JSON，含 `format`、`package`、`mode`、`target`、`source_files`、`entry_module`。

- 依据：`main.rs::write_pack_manifest`；`serde_json` 序列化
- 约束：`format` 固定为 `wang-pack/1`；`target` 对 build-cpp 为 `native`，wasm 为 `wasm`，build-bin 按后端为 `bin` 或 `bin-aot`，lib 为 `wanglib-<target>`。
- 约束：元数据只用于构建追溯，不得被运行时读取为授权或安全边界。

#### Scenario: R4-manifest 场景
- **Given** 一次 server native 构建，**When** 读取 `wang.pack.json`，**Then** `"mode": "server"`、`"target": "native"`。
- **Given** 一次 `--target android` 的 lib 构建，**When** 读取 `<stem>.pack.json`，**Then** `"target": "wanglib-android"`。

#### Scenario: 原生保留证据
- **WHEN** Cranelift 成功构建或在同一目录随后改用 VM 成功构建
- **THEN** 仅前者 MUST 包含 `retention.format = "wang-retention/1"`，其他产物不得沿用旧报告。此增量已写待验。

### Requirement: R5-boundaries — 模式边界与禁止事项 [implemented]

模式差异 MUST 只影响构建产物、编译选项与元数据，不得改变语言语义；同一源码在 server / app 下的 stdout 与退出码 MUST 一致（窗口宿主接入后仍须保持）。

- 依据：`codegen.rs` 仅改变 define 与链接选项；解释器路径不读取模式
- 约束：不得用模式隐式开启未实现语法或改变类型检查。
- 约束：app 模式在窗口/GPU 宿主完成前 MUST 继续是可运行的控制台程序，不得产出无法启动的空壳。
- 约束：新增模式前 MUST 先补本规格、docs 与验收命令。

#### Scenario: R5-boundaries 场景
- **Given** 同一 `examples/hello.wang`，**When** 分别以 server / app 构建运行，**Then** 两者 stdout 均为 `hello wang, total = 10`，退出码 0。
