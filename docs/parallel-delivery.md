# 本地主线与稳定后交付

## 当前：本地 main 集成，稳定阶段进入远端 main

用 `git worktree list` 定位持有 `main` 的工作树，核对 `git status -sb`。原有功能工作树保持不动，不重置本地领先提交。按文件所有权在隔离工作树并行，跨模块接口先定契约，再合到同一工作树集中测试。语言基座优先，按[本地门禁](developer-gates.md) 验证，检查暂存差异，按功能只提交本批文件。

## 已授权的远端交付

先从已验证的本地提交保留候选引用（如持续的 `dev/wang-stable`），核对远端基线和候选 SHA。候选通过下文所列 CI 门禁且确认包含最新远端 main 时，可正常快进；有保护或分歧时用 PR，禁止绕过保护。不要丢弃本地 main、重复提交或覆盖远端；上游有新提交时在候选分支集成并重新验证。后续常规功能按以下流程进行。

以 `main` 为开发基线，每个独立小功能从最新 `origin/main` 创建一个工作树和 `feat/<短名>` 分支。短名使用小写字母、数字和连字符。无依赖的功能并行开发；公共文件先分配所有权，依赖项先合入。只提交本功能的改动，允许用 Conventional Commits 分阶段提交，未验证的内容标明“已写待验”，不要跳过 CI。

## 开 PR

在各工作树中分别执行 `git push -u origin HEAD`，不强推。然后在主仓任一工作树中按名称指定本批分支：

```powershell
pwsh -NoProfile -File ./scripts/integrate-features.ps1 -Lanes 'feat/packet-codec,feat/task-queue'
```

脚本使用已登录的 GitHub CLI 和 Git。它只为 `neko233-com/wang` 创建或复用当前账号发起的普通 PR，目标为 `main`，默认输出 PR URL、来源与基线 SHA 后停止。每个本地分支必须与同名远端分支一致，且包含当前远端 `main`。脚本不代为推送，不扫描其他 PR，不删除分支或工作树。

## 审查、检查和自动合并

合并一次只指定一个 PR。先按 [AGENTS.md](../AGENTS.md) 在该提交的干净工作树完成语言门禁，确认零错误，再审查相对当前主线的全部改动，在 PR 记录命令、结果与审查结论。将示例中的占位符替换为**实际审查和验证过的 40 位提交 SHA**：

```powershell
pwsh -NoProfile -File ./scripts/integrate-features.ps1 -Lanes feat/packet-codec -MergeSha '<已审查提交的完整 SHA>' -Reviewed -LanguagePassed -WaitMinutes 60
```

- `-Reviewed` 和 `-LanguagePassed` 是对指定提交的本地结果确认，不执行测试，也不能代替 GitHub 审批或 CI。缺少确认时不合并。
- 可以在完成本地门禁和审查后直接用合并命令开 PR 并等待。默认只检查一次；`-WaitMinutes` 最多 180 分钟，等待期间每 30 秒左右复查。超时保留 PR，条件满足后可用相同命令复用。
- 仅接受当前 PR、当前 SHA 的 `.github/workflows/ci.yml` 实际运行。必须包含成功的 `Check (windows-latest)`、`Check (ubuntu-latest)` 和 `Check (macos-latest)`，其他检查也须成功。缺失、空结果、运行中、取消、跳过或失败均不算通过。
- 草稿、冲突、待审、请求修改、检查异常或分支变化时不合并。处理阻塞后再运行。若其他 PR 已先合入，先更新本地功能分支以包含最新主线，重新审查、测试并推送新的提交后再确认，不能沿用旧 SHA。
- 合并前复读分支与 PR，只有状态为 `clean` 时按指定来源 SHA 请求合并，输出实际合并 SHA。GitHub 合并接口只能原子锁定来源提交；最终请求期间的主线变更仍需服务端最新基线保护。脚本不修改保护规则、不使用管理员绕过、不安排延迟合并。

主线合并不是发布；标签、子模块与独立二方库仍按各自授权处理。
