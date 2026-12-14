## MODIFIED Requirements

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
