## Why
长期集成分支积累的差异不利于快速发现语言退化。改为每个小功能独立审查、检查并回到 main。

## What Changes
普通 PR 默认只创建或复用。仅在指定提交、完成本地审查和语言门禁、GitHub 三平台 CI 和其他检查均成功后自动合并。

## Capabilities
### Modified Capabilities
- `feature-integration`: 主线 PR 与逐提交的合并门禁。

## Impact
仅限主仓 PowerShell 脚本及交付规则。不会修改远端保护规则、发布流程或独立库权限。
