## ADDED Requirements

### Requirement: Local exact-commit CI

Windows 优先阶段的稳定开发批次 MUST 在本机 Windows x64 对同一候选提交验证，不依赖自动 GitHub Actions。Windows 功能完成后再验 Linux x86_64 musl 和其他适用平台；正式发布仍需各目标的真实证据。

#### Scenario: Clean Linux candidate
- **WHEN** 维护者用 Kiri 或获准的 Linux x86_64 Docker 上下文验证给定提交
- **THEN** 容器从该提交的归档构建，不挂载工作树或 Docker socket；下载锁定依赖后断网；实际运行静态 musl CLI 和严格 Cranelift 产物。

#### Scenario: Case identity or target mismatch
- **WHEN** 静态链接检查不成立、原生不支持任何应运行的用例、执行失败或用例集合与发现不符
- **THEN** 验证以非零状态退出，不产生成功结果，不把 Smoke、Linux 或旧提交冒充完整签收。
