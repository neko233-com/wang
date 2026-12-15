## ADDED Requirements

### Requirement: Read-only local workspace test catalog

`wang test --list --all` MUST select a declared local workspace, reuse the execution member/file selector and checked test discovery, and emit one `wang-workspace-tests/1` JSON document. Only embedded and declared local path dependencies may be loaded; the command MUST NOT invoke Git, execute hooks or project code, or write locks, caches or build outputs.

#### Scenario: Nested members share a package name and relative test file

- **WHEN** parent and nested members declare the same package name and each owns the same member-relative test file
- **THEN** stable ordered rows MUST use distinct workspace-relative UTF-8 member paths, with `.` for the root member, and each file MUST appear only for its owner
- **AND** the selected member-relative group, test name filter and profile MUST use the existing check and execution selection rules

#### Scenario: Complete success or diagnosed refusal

- **WHEN** workspace discovery, a member group, source check or local dependency admission fails
- **THEN** stdout MUST contain `ok=false`, diagnostics and no member catalog, stderr MUST NOT contain check summaries, and exit MUST be 1
- **AND** a successful workspace catalog MUST contain per-member files, counts, cases and exclusions, with exit 0

## MODIFIED Requirements

### Requirement: R9-list-tests — Checked discovery without execution
调用 `wang test [PATH] [FILTER] --list [--json]` 时 MUST 使用 R2 的正式检查结果和目录发现，输出单份 `wang-tests/1` JSON；默认缩进，`--json` 紧凑。不得运行钩子、全局初始化、入口或测试。允许 `--profile`、`--group`，显式 `--all` 改用独立的工作区清单；仍拒绝与 `--native`、`--list-groups`、`--strict`、显式 jobs、quiet 或 verbose 组合；test 子命令的 `--json` 必须与 `--list` 共用。

#### Scenario: 带跳过和过滤的清单
- **WHEN** 在目录或单文件列举用例
- **THEN** 按发现路径、函数名、项目内模块号确定排序，tests 给出相对文件路径、组、函数、模块号、平台与跳过原因；无参约束等导致的排除另列 excluded，不计入总数。单文件用文件名，无匹配可返回空成功。

#### Scenario: 失败不得伪装成部分成功
- **WHEN** 未知组、未知 profile、非法平台注解或任一文件未通过检查
- **THEN** 非零退出且 stdout 仅含 ok=false、diagnostics 和空清单；参数拼写或互斥错误由 CLI 解析器拒绝。
