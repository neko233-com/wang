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
| R4-compliance | App Store / Google Play 合规约束 | [partial]（发行边界已写，无实机或商店验收） |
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

移动宿主 MUST 在专用线程调用选定的 VM ABI，并负责校验归档与失败回滚。主机桥接源码、句柄化 Embed ABI 与可发布 App 是不同证据，不能相互代替。归档不得携带或加载原生动态库。

#### Scenario: 核对当前桥接源码

- **WHEN** 追踪仓库中 Kotlin/JNI 和 Swift 的调用
- **THEN** 它们调用路径型 `wang-host` ABI 1 的 `wang_host_run` / `wang_host_run_watch`，不提供任意函数调用或句柄化 Embed 绑定。

#### Scenario: 以后验收设备宿主

- **WHEN** 验收 Android 或 iOS 应用
- **THEN** 分别记录实际 SDK、设备、宿主库/ABI、包内归档和调用、失败及生命周期结果；仅有源码或桌面归档校验不得标为实机通过。

### Requirement: R4-compliance — App Store / Google Play 发行边界 [partial]

iOS App Store 默认方案 MUST 将改变功能的 Wang 代码随已审核应用提供，开发重载不得进入默认发行配置。面向 Google Play 的远程解释执行 MUST 单独核对实际平台 API、权限及内容策略。归档加载测试或签名均不得代替商店政策与审核。

#### Scenario: iOS 发行配置不把开发热更当作发行许可

- **WHEN** 验收默认 iOS 发行候选
- **THEN** 改变应用功能的 Wang 代码在审核包内，远程功能代码加载路径禁用；解释执行或不调用私有 API 本身不证明符合 [Apple 指南 2.5.2](https://developer.apple.com/app-store/review/guidelines/#software-requirements)。

#### Scenario: Android 单独验收解释器和商店交付

- **WHEN** 评估 Google Play 版本的外部解释脚本
- **THEN** 按 [设备和网络滥用政策](https://support.google.com/googleplay/android-developer/answer/16559646) 核对实际受限桥接与运行内容；不把解释器例外当成下载 dex 或原生库的授权。

### Requirement: R5-boundaries — 当前不承诺项 [implemented]

移动端热更 MUST 被描述为“平台标记归档 + 解释执行 + 宿主集成”，MUST NOT 描述为“已生成移动端运行时”；JNI / Objective-C 桥接、下载器、签名校验器、灰度与回滚编排 MUST 标为宿主侧待办。

- 依据：本规格 M3 状态 `[partial]`；仓库已有 `mobile/android` / `mobile/ios` 桥接源码，但未提供预编译移动端二进制
- 约束：发布说明不得声称 Android/iOS 可直接运行 `.wanglib` 而无需宿主嵌入。
- 约束：移动端性能关键路径仍走 AOT；热更代码是解释执行。
- 约束：新增移动端能力前 MUST 先补本规格与宿主契约测试。

#### Scenario: R5-boundaries 场景
- **Given** 用户询问“iOS 能否直接下载 `.wanglib` 运行”，**When** 查看当前交付，**Then** 回答默认 iOS 发行把功能代码随应用提交；只有桌面归档校验与桥接源码，未证明 iOS 设备运行或商店审核。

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
