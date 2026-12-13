## Why
多个功能共用单一推送分支，文件归属和合并来源难以追溯。

## What Changes
以独立工作树并行实现，通过限定来源和目标的 PR 自动集成；保留最终集中验收边界。

## Capabilities
### New Capabilities
- `feature-integration`: 并行功能车道与 PR 自动集成。

## Impact
AGENTS、PLAN、交付脚本；不改变主线保护、CI 配置或编译器。
