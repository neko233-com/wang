# aot-plugin-host — AOT 宿主内嵌 VM 与 `.wanglib` 插件槽

## Purpose

> 状态：`[partial]`。桌面宿主运行时已实现（`crates/wang-host` + AOT bootstrap），Cranelift `build-bin` 默认把宿主嵌入可执行文件；移动端与签名仍为 `[planned]`。
> 背景：当前 AOT（wang2cpp）产物是独立原生程序；`.wanglib` 装载/替换只在解释器与宿主嵌入路径可用。要实现“发布 AOT，同时热更业务模块”，AOT 宿主必须内嵌一个与 AOT 语义一致的 VM 插件加载器。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-slot | AOT 宿主模块槽与 `.wanglib` 装载 | `[implemented]`（桌面 cdylib） |
| R2-state | `hot var` 状态迁移 | `[implemented]`（VM 语句边界） |
| R3-integrity | 包 ABI 版本、签名/校验和 | `[partial]` |
| R4-safety | 活跃帧保护、两阶段切换与失败回滚 | `[partial]` |
| R5-platform | 桌面/移动端可用面与合规 | `[planned]` |

## 已实现（桌面）

- `crates/wang-host` 是 `cdylib`，导出 `wang_host_run` / `wang_host_run_watch` / `wang_host_abi_version`；使用 `wang-core` 的 `Vm`、`StdHost`、`wanglib::open`。
- `wang-aot` 生成的 AOT `main` 在入口检查 `WANG_PLUGIN`：默认把 `wang_host` 字节数组嵌入可执行文件，启动时按需解压并通过 `LoadLibraryA`（Unix `dlopen`）加载，校验 ABI，然后安装并运行 `.wanglib`；`WANG_PLUGIN_ONCE=1` 只跑一次，默认 watch。未设置 `WANG_PLUGIN` 时不解压、不加载宿主。
- wang2cpp 的 `build_native_mode` 仍把 `wang_host.dll` / `libwang_host.so` / `.dylib` 复制到 AOT 输出目录（可用 `WANG_HOST_RUNTIME` 覆盖来源）。
- 实测：`build-bin` 默认产出单文件 `hello.exe`（约 3.6 MiB，无伴随 DLL）+ `WANG_PLUGIN=tour.wanglib WANG_PLUGIN_ONCE=1` 输出了 tour 的 7 行，退出码 0；未设置插件时仍执行 hello。`--no-plugins` 约 140 KiB。

## Requirements

### Requirement: R1-slot — AOT 宿主模块槽 [implemented]（桌面）

AOT 宿主 SHALL 在启动时通过 `WANG_PLUGIN` 安装 `.wanglib`，并通过 `wang_host_run_watch` 监听整包替换；`WANG_PLUGIN_ONCE=1` 只安装一次。`.wanglib` MUST 在装载前完成 ABI/目标检查；不兼容必须拒绝并返回诊断。显式 `install/replace/uninstall/list` C ABI 为后续扩展。 目标匹配规则和线程回收见 [移动宿主 R6](../mobile-hot-update/spec.md)。

- 依据（目标）：`crates/wang-core/src/codegen.rs`、`crates/wang-core/src/wanglib.rs`、未来的 `aot_host` crate
- 约束：AOT 产物不得依赖外部 `wang` CLI 才能热更。
- 约束：模块槽至少支持一个业务模块；多模块隔离为后续扩展。

#### Scenario: R1-slot 场景
- **Given** AOT 服务进程已启动，**When** 设置 `WANG_PLUGIN=room.wanglib` 启动，**Then** 模块入口被执行并输出 `room-42`。
- **Given** 同一槽已装载 v1，**When** 把 `room.wanglib` 替换为 v2，**Then** watcher 装载 v2，旧模块函数不可再调用。

### Requirement: R2-state — `hot var` 状态迁移 [implemented]（VM）

替换时 SHALL 按名称与类型迁移 `hot var` 全局；类型不匹配 MUST 报错并保持旧模块运行（回滚），不得半切换。

- 依据（目标）：`interp.rs` 的 hot global 保留逻辑；AOT 侧状态表
- 约束：只迁移显式 `hot var`；普通全局重置。
- 约束：对象/容器跨模块引用需要稳定句柄或序列化迁移，首版可拒绝并报错。

#### Scenario: R2-state 场景
- **Given** v1 的 `hot var generation: i32 = 7`，**When** 装载 v2，**Then** v2 读到 `generation=7`。
- **Given** v2 把 `generation` 改成 `string`，**When** 替换，**Then** 返回类型不匹配诊断，v1 继续服务。

### Requirement: R3-integrity — 包 ABI 与完整性 [partial]

`.wanglib` header SHALL 带 `abi_version`、`target`、`package`、`version`、`sha256`；装载器 MUST 校验这些字段。未知 ABI / 目标不匹配 / 校验失败 MUST 拒绝。

- 依据（目标）：`wanglib.rs` 归档头
- 约束：签名可选，但校验和必须默认开启。
- 约束：不得静默忽略损坏包。

#### Scenario: R3-integrity 场景
- **Given** 一个被截断的 `.wanglib`，**When** 装载，**Then** 返回 `checksum mismatch`，进程不崩溃。
- **Given** `target=android` 的包在 Windows AOT 宿主装载，**Then** 返回 `target mismatch`。

### Requirement: R4-safety — 活跃帧保护与两阶段切换 [partial]

替换 SHALL 采用两阶段：先发布“待切换”，等当前活跃帧到达安全点；再原子切换符号表。切换失败 MUST 回滚到旧模块；旧模块内存只能在无活跃帧后释放。

- 依据（目标）：`interp.rs` 的语句安全点；AOT 侧帧计数
- 约束：不得在任意指令中途替换。
- 约束：不得在切换过程中让请求看到半新半旧的符号表。

#### Scenario: R4-safety 场景
- **Given** 一个长请求正在执行 v1，**When** 发布 v2，**Then** 请求继续用 v1 完成，后续请求用 v2。
- **Given** v2 装载失败，**When** 切换，**Then** 旧模块继续服务，错误写入 `wang analysis` 错误通道。

### Requirement: R5-platform — 平台与合规 [planned]

桌面（Windows/macOS/Linux）SHALL 优先支持；Android 在平台政策允许范围内支持动态模块；iOS MUST 遵守无 JIT、下载代码限制，默认只允许随包/签名模块。

- 依据（目标）：`docs/mobile-hot-update.md`、App Store 规则
- 约束：不得提供绕过平台签名的加载路径。
- 约束：移动端宿主必须显式选择“仅本地模块”或“允许远程模块”，后者需要产品/法务评审。

#### Scenario: R5-platform 场景
- **Given** iOS 宿主配置为 `local-only`，**When** 尝试装载远程下载的 `.wanglib`，**Then** 拒绝并给出合规诊断。
