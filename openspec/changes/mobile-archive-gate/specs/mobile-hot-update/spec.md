## ADDED Requirements

### Requirement: R6-target-gate — 宿主校验与监听生命周期

`wang_host_run` 与 `wang_host_run_watch` MUST 在首次装载和每次替换时先核对归档 ABI 与宿主目标，再构建程序。Android / iOS 仅接受同名目标，桌面该插件入口只接受 server；无 target 的旧包视为 server。通用桌面读取器仍可检查已知移动目标并读取内部 app 包。移动归档不得引入 DLL 绑定或 Ptr 原语。归档目标标记不是签名。

监听线程只能把通过校验的候选发往 VM，不得提前报告迁移成功。宿主入口返回前 MUST 停止并回收监听线程，包含运行失败路径。

#### Scenario: 错误的移动目标
- **WHEN** 向 iOS 装载器提供 Android 包（即使源码语法不合法）
- **THEN** 返回目标不匹配，不执行源码或改动已加载状态。

#### Scenario: 结束监听
- **WHEN** watch 的 main 正常返回或发生运行错误
- **THEN** 在 C 调用返回前通知线程退出并等待回收，不保留跨调用后台任务。
