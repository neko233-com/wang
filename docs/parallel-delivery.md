# 本地主线与稳定后交付

## 当前：本地 main 集成，稳定阶段进入远端 main

用 `git worktree list` 定位持有 `main` 的工作树，核对 `git status -sb`。原有功能工作树保持不动，不重置本地领先提交。按文件所有权在隔离工作树并行，跨模块接口先定契约，再合到同一工作树集中测试。语言基座优先，按[本地门禁](developer-gates.md) 验证，检查暂存差异，按功能只提交本批文件。

## 已授权的远端交付

先从已验证的本地提交保留候选引用（如持续的 `dev/wang-stable`），核对远端基线和候选 SHA。候选通过当前阶段同一 SHA 的[本机 Windows 稳定门禁](local-ci.md)且确认包含最新远端 main 时，可正常快进；有保护或分歧时用 PR，禁止绕过保护。不要丢弃本地 main、重复提交或覆盖远端；上游有新提交时在候选分支集成并重新验证。后续常规功能按以下流程进行。

以 `main` 为开发基线，每个独立小功能从最新 `origin/main` 创建一个工作树和 `feat/<短名>` 分支。短名使用小写字母、数字和连字符。无依赖的功能并行开发；公共文件先分配所有权，依赖项先合入。只提交本功能的改动，允许用 Conventional Commits 分阶段提交，未验证的内容标明“已写待验”，不要跳过本机 CI。

## 开 PR

在各工作树中分别执行 `git push -u origin HEAD`，不强推。然后在主仓任一工作树中按名称指定本批分支：

```powershell
pwsh -NoProfile -File ./scripts/integrate-features.ps1 -Lanes 'feat/packet-codec,feat/task-queue'
```

脚本使用已登录的 GitHub CLI 和 Git。它只为 `neko233-com/wang` 创建或复用当前账号发起的普通 PR，目标为 `main`，默认输出 PR URL、来源与基线 SHA 后停止。每个本地分支必须与同名远端分支一致，且包含当前远端 `main`。脚本不代为推送，不扫描其他 PR，不删除分支或工作树。

## 审查与显式合并

对单一干净候选记录完整提交 SHA、审查结果及 Windows 稳定门禁（Windows 功能完成后再开始 Kiri 和其他平台验收）；不要用旧 SHA、Smoke 或 GitHub 上同名的旧结果代替。存在远端分歧时先集成上游再重验。没有保护且候选为快进时，可直接正常推 main；需 PR 时，复读来源、基线及待审状态，按现有分支保护正常合并。本脚本只开或复用 PR，不轮询、启动 Actions 或合并。

GitHub Actions 仅按需手动执行，例如实跑本机无法覆盖的 macOS；守住 Apple Silicon 和其他交付目标的单独证据。主线合并不是发布；标签、市场与独立二方库仍按各自授权处理。
