## ADDED Requirements

### Requirement: Local exact-commit CI

日常 Windows x64 与 Linux x86_64 musl 验证 MUST 在本地对同一候选提交运行，不依赖自动 GitHub Actions。其他平台和正式发布另验，不从 Linux 容器结果推断。

#### Scenario: Clean Linux candidate
- **WHEN** 维护者用 Kiri 或获准的 Linux x86_64 Docker 上下文验证给定提交
- **THEN** 容器从该提交的归档构建，不挂载工作树或 Docker socket；下载锁定依赖后断网；实际运行静态 musl CLI 和严格 Cranelift 产物。

#### Scenario: Case identity or target mismatch
- **WHEN** 静态链接检查不成立、原生不支持任何应运行的用例、执行失败或用例集合与发现不符
- **THEN** 验证以非零状态退出，不产生成功结果，不把 Smoke、Linux 或旧提交冒充完整签收。
