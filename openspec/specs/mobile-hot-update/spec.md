# mobile-hot-update — Android / iOS 热更交付

## Purpose

> 范围：平台标记 `.wanglib`、整模块替换语义、宿主嵌入契约、平台合规边界与当前实机能力。
> 不含：JNI / Objective-C 桥接实现、下载传输、签名密钥、回滚编排；这些属于宿主应用。
> 实现：`crates/wang-core/src/wanglib.rs`、`crates/wang-cli/src/main.rs`（`--target`）；文档 [`../../../docs/mobile-hot-update.md`](../../../docs/mobile-hot-update.md)。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-targets | 平台标记与归档头 | [implemented] |
| R2-archive | 源码归档与整模块替换 | [implemented] |
| R3-host-contract | Android JNI / iOS C ABI 宿主契约 | [partial]（mobile/ 桥接源码 + wang-host ABI；App 打包未代做） |
| R4-compliance | App Store / Google Play 合规约束 | [implemented]（约束文档化，宿主执行） |
| R5-boundaries | 当前不承诺项 | [implemented] |

---

## Requirements

### Requirement: R6-target-gate — 宿主校验与监听生命周期

`wang_host_run` 与 `wang_host_run_watch` MUST 在首次装载和每次替换时先核对归档 ABI 与宿主目标，再构建程序。Android / iOS 仅接受同名目标，桌面该插件入口只接受 server；无 target 的旧包视为 server。通用桌面读取器仍可检查已知移动目标并读取内部 app 包。移动归档不得引入 DLL 绑定或 Ptr 原语。归档目标标记不是签名。

监听线程只能把通过校验的候选发往 VM，不得提前报告迁移成功。宿主入口返回前 MUST 停止并回收监听线程，包含运行失败路径。

#### Scenario: 错误的移动目标
- **WHEN** 向 iOS 装载器提供 Android 包（即使源码语法不合法）
- **THEN** 返回目标不匹配，不执行源码或改动已加载状态。

#### Scenario: 结束监听
- **WHEN** watch 的 main 正常返回或发生运行错误
- **THEN** 在 C 调用返回前通知线程退出并等待回收，不保留跨调用后台任务。

### Requirement: R1-targets — 平台标记与归档头 [implemented]

`wang build-lib --target server|android|ios` MUST 把目标平台写入 `wanglib/1` 归档头；旧归档缺少 `target` MUST 默认按 `server` 读取；未知 target MUST 报错并拒绝打包。

- 依据：`wanglib.rs::LibHeader { target }`、`pack_for`；`main.rs::BuildLib --target`
- 约束：`android` / `ios` 标记只表示“该归档面向该平台宿主”，不是原生二进制签名。
- 实测：`wang build-lib examples/tour.wang --target android` 归档头含 `"target":"android"`；`--target windows` 报 `unsupported \`.wanglib\` target`，退出码 1。

#### Scenario: R1-targets 场景
- **Given** 源工程，**When** `wang build-lib . --target ios -o build/game.wanglib`，**Then** 归档头 `target` 为 `ios`，退出码 0。
- **Given** 旧版无 `target` 归档，**When** 读取，**Then** 按 `server` 处理。

### Requirement: R2-archive — 源码归档与整模块替换 [implemented]

`.wanglib` MUST 只含源码与元数据，不存原生机器码；加载新归档 MUST 卸载旧工程函数表与类型表、安装新工程；`hot var` 值 MUST 在类型兼容时保留。

- 依据：`wanglib.rs`（`format: "wanglib/1"`、`LibHeader`、`pack`、`open`）、`interp.rs::load(..., true)`、`hot-reload-modules` R7
- 约束：替换是整模块级，不做函数级增量补丁；旧模块全部函数 MUST 消失。
- 约束：加载失败 MUST 保留旧可运行状态，不得进入半更新状态。
- 实测：v1 输出 `a:1:1`，替换 v2 后输出 `b:1:2`；`old_only` 函数消失，`hot var generation` 保留。

#### Scenario: R2-archive 场景
- **Given** 已运行 v1 归档的 VM，**When** 载入 v2 归档，**Then** 旧函数不可调用，新函数可调用，兼容 `hot var` 保留旧值。

### Requirement: R3-host-contract — Android JNI / iOS C ABI 宿主契约 [partial]

Android 宿主 MUST 以 JNI 嵌入 VM，并把 VM 调用放在非 UI 线程；iOS 宿主 MUST 以静态库 + C/Objective-C 包装层嵌入；宿主 MUST 校验归档哈希并保留上一版本回滚槽；平台 API MUST 留在已签名原生壳内。

#### Scenario: R3-host-contract 场景（目标）
- **Given** Android 宿主已集成 JNI，**When** 加载 `android` 标记归档并调用入口函数，**Then** 业务逻辑执行，UI 线程不被阻塞。
- **Given** iOS 宿主已链接静态库，**When** 加载 `ios` 标记归档，**Then** 通过 `wang_vm_load` / `wang_vm_call` 执行；当前仓库未提供这两个符号的生成物。

**R3-host-contract 约束与验证依据**

- 依据：`docs/mobile-hot-update.md`、`docs/embedding.md` 第 6 节、`crates/wang-embed/`（稳定 C ABI，`cdylib` + `staticlib` + `rlib`：句柄化实例、eval / call / 归档加载 / 热更 / 宿主函数绑定 / 诊断回调）、`mobile/include/wang_host.h`、`mobile/android/WangHost.kt` + `wang_host_jni.c`、`mobile/ios/WangHost.swift`；旧 `wang-host` 同样可构建 cdylib/staticlib。移动端二进制需用 Android NDK / Xcode 工具链自行构建
- 约束：仓库提供桥接源码与 C ABI，App 负责打包、签名、下载与 VM 线程；不得写成“开箱即用”。
- 约束：`.wanglib` MUST NOT 携带或加载原生动态库。
- 约束：移动端 VM 必须支持 `unload()` 后再 `load()`（对应 `wang_embed_shutdown` + `wang_embed_init` 的 domain reload），宿主需处理加载失败回滚；`wang_embed_hot_reload` 失败时旧程序继续服务。
- 约束：wang-embed 句柄非线程安全；移动端调用必须放在宿主指定的单一线程上，UI 线程不得阻塞。

### Requirement: R4-compliance — App Store / Google Play 合规约束 [implemented]

iOS 交付 MUST 遵守 App Store 指南 2.5.2：解释代码不得改变应用主要用途、不得绕过签名；Android 交付 MUST 遵守 Google Play 对受限解释器的要求；`.wanglib` MUST NOT 引入宿主未声明的平台 API。

- 依据：`docs/mobile-hot-update.md` 的 Platform compliance 节
- 约束：合规判断与上架材料由宿主应用负责；Wang 只保证归档是解释执行的业务源码。
- 约束：iOS 不得下载可执行原生代码；远程更新只能走解释代码与 Web 内容允许范围。

#### Scenario: R4-compliance 场景
- **Given** iOS 宿主下载 `.wanglib` 并解释执行，**When** 归档只包含业务逻辑、不调用私有 API，**Then** 符合 2.5.2 的解释代码边界。
- **Given** 归档试图携带 `.dylib` / `.so`，**When** 打包或加载，**Then** 拒绝，不把它当业务归档执行。

### Requirement: R5-boundaries — 当前不承诺项 [implemented]

移动端热更 MUST 被描述为“平台标记归档 + 解释执行 + 宿主集成”，MUST NOT 描述为“已生成移动端运行时”；JNI / Objective-C 桥接、下载器、签名校验器、灰度与回滚编排 MUST 标为宿主侧待办。

- 依据：本规格 M3 状态 `[partial]`；仓库已有 `mobile/android` / `mobile/ios` 桥接源码，但未提供预编译移动端二进制
- 约束：发布说明不得声称 Android/iOS 可直接运行 `.wanglib` 而无需宿主嵌入。
- 约束：移动端性能关键路径仍走 AOT；热更代码是解释执行。
- 约束：新增移动端能力前 MUST 先补本规格与宿主契约测试。

#### Scenario: R5-boundaries 场景
- **Given** 用户询问“iOS 能否直接下载 `.wanglib` 运行”，**When** 查看当前交付，**Then** 回答需要宿主嵌入 VM 并按平台规则加载，仓库提供 `mobile/` 桥接源码，但仍需 App 用 NDK/Xcode 打包。

### Requirement: R7-typed-archive-deployment — Shared deployment and consumer admission

The archive writer, CLI, VM, native plugin and Embed MUST share checked deployment roles without treating native compiler triples as archive tags. ABI 2, canonical tags, missing-target server default and existing platform restrictions MUST remain compatible.

#### Scenario: Windows plugin and general Embed have different existing roles
- **WHEN** known archive tags are delivered to the Windows plugin or general Embed entry points
- **THEN** the plugin accepts server, while general Embed accepts the known tags subject to archive program validation
- **AND** a rejected tag does not replace already installed Embed state

#### Scenario: Decode rejects mismatched ABI or role before checking source
- **WHEN** an invalid ABI or a wrong consumer deployment contains invalid Wang source
- **THEN** the corresponding ABI or target error appears before any Wang source diagnostics

#### Scenario: The library command keeps its public deployment names
- **WHEN** the command accepts case-insensitive server/mobile names or encounters the internal app tag or a native triple
- **THEN** successful output keeps its existing canonical target metadata and unsupported inputs do not create an archive
