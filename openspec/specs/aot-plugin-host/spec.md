# aot-plugin-host — AOT 宿主内嵌 VM 与 `.wanglib` 插件槽

## Purpose

> 状态：`[partial]`。宿主库 `crates/wang-host`、hosted AOT 和 Windows x64 自链接 PE 分别验收。构建时携带宿主不等于链接器接通了装载入口；移动端与签名仍为 `[planned]`。
> 背景：Cranelift 是唯一原生后端。原生程序的机器码与内嵌 VM 加载的 `.wanglib` 是两条独立的执行路径。替换模块不会改写原生机器码。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-slot | AOT 宿主模块槽与 `.wanglib` 装载 | `[partial]`（桌面 cdylib） |
| R2-state | `hot var` 状态迁移 | `[implemented]`（VM 语句边界） |
| R3-integrity | 包 ABI 版本、签名/校验和 | `[partial]` |
| R4-safety | 活跃帧保护、两阶段切换与失败回滚 | `[partial]` |
| R5-platform | 桌面/移动端可用面与合规 | `[planned]` |

## 已实现（桌面）

- `crates/wang-host` 是 `cdylib`，导出 `wang_host_run` / `wang_host_run_watch` / `wang_host_abi_version`；使用 `wang-core` 的 `Vm`、`StdHost` 与原生插件归档校验。
- hosted 运行时的 `wang_plugin_bootstrap` 检查 `WANG_PLUGIN`，按需通过 `LoadLibraryA` 或 `dlopen` 加载 `wang_host`，校验 ABI 后执行整包。`WANG_PLUGIN_ONCE=1` 只跑一次，默认 watch。未设置 `WANG_PLUGIN` 时执行原生入口。Windows x64 自链接 PE 使用 Win32 引导同一 Rust 宿主 ABI，并独立验收。
- `wang build --target native` 与 `wang build-bin --backend native` 共用 Cranelift。宿主能力须按链接器和目标单独验证。`--no-plugins` 产物不得加载外部模块，也不应因 `WANG_PLUGIN` 被设置而改变原生入口行为。
- 验收：以同一份源码构建启用和关闭插件宿主的程序。分别记录默认入口、设置 `WANG_PLUGIN` 和 `WANG_PLUGIN_ONCE=1` 时的输出与退出码。仅能构建程序，不算插件装载或状态迁移通过。

## Requirements

### Requirement: R1-slot — AOT 宿主模块槽 [partial]（桌面 hosted）

AOT 宿主 SHALL 在启动时通过 `WANG_PLUGIN` 安装 `.wanglib`，并通过 `wang_host_run_watch` 监听整包替换；`WANG_PLUGIN_ONCE=1` 只安装一次。`.wanglib` MUST 在装载前完成 ABI/目标检查；不兼容必须拒绝并返回诊断。显式 `install/replace/uninstall/list` C ABI 为后续扩展。 目标匹配规则和线程回收见 [移动宿主 R6](../mobile-hot-update/spec.md)。

- 依据：`crates/wang-aot/src/lib.rs`、`crates/wang-aot/src/runtime.c`、`crates/wang-host/src/lib.rs`、`crates/wang-core/src/wanglib.rs`。
- 约束：AOT 产物不得依赖外部 `wang` CLI 才能热更。
- 约束：模块槽至少支持一个业务模块；多模块隔离为后续扩展。

#### Scenario: R1-slot 场景
- **Given** AOT 服务进程已启动，**When** 设置 `WANG_PLUGIN=room.wanglib` 启动，**Then** 模块入口被执行并输出 `room-42`。
- **Given** 同一槽已装载 v1，**When** 把 `room.wanglib` 替换为 v2，**Then** watcher 装载 v2，旧模块函数不可再调用。

### Requirement: Native plugin archive content observation

The native plugin watcher MUST use the exact archive bytes passed to its decoder for observation identity. It MUST keep the existing native-plugin admission checks and VM commit boundary. One-shot launch MUST NOT start an observer.

#### Scenario: Preserve live state across ordinary archive observations
- **WHEN** an embedded Win64 player observes a touched archive with identical bytes
- **THEN** it MUST NOT restart the running plugin
- **AND WHEN** a checked compatible replacement preserves length and modification time
- **THEN** it MUST install it at the VM boundary, preserving hot state, and still reject a later incompatible candidate without replacing the running plugin

### Requirement: Windows x64 self-linked player bootstrap

A Windows x64 self-linked player with an explicit plugin MUST check the packaged host ABI before invoking it with the UTF-8 archive path. It MUST use only the embedded host, or a sibling host when no trailer exists. It MUST fail without running the native entry if the requested host or archive cannot load. A player with plugins disabled or no requested plugin MUST use its native entry.

#### Scenario: Explicit embedded plugin loads and replaces in the same process
- **WHEN** a self-linked executable is launched with a supported `.wanglib` and a matching packaged host, then the archive is replaced while watching
- **THEN** it runs the replacement in the existing process; the native entry is not executed.

#### Scenario: Wrong host or archive target is rejected
- **WHEN** the embedded host lacks the expected ABI, the sibling host is missing, or the archive target is not supported
- **THEN** startup exits nonzero with a diagnostic and does not run the native entry.

#### Scenario: Default native and disabled plugin behavior
- **WHEN** no plugin is requested or the executable was built with `--no-plugins`
- **THEN** the native entry runs without loading the host.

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
