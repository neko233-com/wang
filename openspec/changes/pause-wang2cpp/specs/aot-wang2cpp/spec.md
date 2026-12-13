## ADDED Requirements

### Requirement: wang2cpp 体验期边界

CLI 帮助 MUST 标明 build-cpp 和 build --target native 为暂停维护的体验路径，不改变既有路由。常规 CI 不要求 C++ 专项差分，不以其结果证明 Cranelift 或移动端热更可用。

#### Scenario: 选择正式原生后端
- **WHEN** 用户查看原生构建帮助
- **THEN** 正式原生入口是 build-bin --backend native，旧 C++ 路径保留供手动体验。
