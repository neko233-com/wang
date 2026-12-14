# task-runner — `wang.tasks.toml` 与 `wang task` 任务运行器

## Purpose

> 范围：任务文件定位、任务声明结构、依赖拓扑、占位符展开、命令执行与 `--list` 输出。
> 不含：包依赖解析（见 [`../package-registry-git/spec.md`](../package-registry-git/spec.md)）。
> 实现：`crates/wang-core/src/tasks.rs`、`crates/wang-cli/src/main.rs::cmd_task`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-file-discovery | `wang.tasks.toml` 向上查找与解析 | [implemented]（2026-12-06 21:21 构建实测） |
| R2-schema | 任务声明结构（cmds/deps/desc/dir/env/vars） | [implemented]（2026-12-06 21:21 构建实测） |
| R3-placeholders | `{{args}}` / `{{name}}` / `{{vars}}` 展开 | [implemented]（2026-12-06 21:21 构建实测） |
| R4-deps-topo | 依赖执行、去重与循环检测 | [implemented]（2026-12-06 21:21 构建实测） |
| R5-execution | 命令执行、失败即停与环境变量 | [implemented]（2026-12-06 21:21 构建实测） |
| R6-list | `--list` 输出格式 | [implemented]（2026-12-06 21:21 构建实测） |
| R7-workspace | `--all` 工作区成员发现、逐个执行与汇总 | [implemented]（2026-12-07 构建实测） |
| R8-build-hooks | `[build]` before / after / on_fail 生命周期钩子 | [implemented]（2026-12-07 构建实测） |

> 实测基线：`target\debug\wang.exe`（2026-12-06 21:21 构建）复跑通过；构建门禁以稳定快照为准。已知缺口（CLI 查找起点固定 `.`、无 Wang 脚本式任务体）见各条约束，不作为不可用的理由。

---

## Requirements

### Requirement: R1-file-discovery — `wang.tasks.toml` 向上查找与解析 [implemented]（2026-12-06 21:21 构建实测）

运行器 MUST 从给定路径（目录取自身；文件取其父目录）开始逐级向上查找 `wang.tasks.toml`；命中后读取并按 TOML 解析。

- 依据：`tasks.rs::find_task_file`（`canonicalize` + `Path::pop` 向上遍历）、`load`
- 约束 1：未命中 MUST 报 `` no `wang.tasks.toml` found from {path} upwards ``；读取失败报 `cannot read {file}: {e}`；TOML 非法报 `invalid {file}: {e}`。
- 约束 2（已知缺口）：CLI 入口 `cmd_task` 当前以固定路径 `"."` 调起 `run`，未把命令行路径参数透传给任务文件查找起点；跨目录任务文件依赖向上查找兜底。

#### Scenario: R1-file-discovery 场景
- **Given** 仓库根存在 `wang.tasks.toml`，**When** 在子目录执行 `wang task build`，**Then** 向上命中根目录任务文件。
- **Given** 目录树内无任务文件，**When** 运行，**Then** 诊断含 `no \`wang.tasks.toml\` found`。

### Requirement: R2-schema — 任务声明结构 [implemented]（2026-12-06 21:21 构建实测）

任务文件 MUST 支持以下 TOML 结构：

#### Scenario: R2-schema 场景
- **Given** 根目录 `wang.tasks.toml` 含 `[vars] WANG` 与 `[tasks.test] deps = ["check", "build"]`，**When** 执行 `wang task test`，**Then** 先跑 `check`、`build`，再执行 `test` 的两条 `cmds`，子进程环境含 `WANG` 变量。

**R2-schema 约束与验证依据**

```toml
version = 1
[vars]
WANG = "target\\debug\\wang.exe"

[tasks.build]
desc = "Build the wang CLI (debug)"
cmds = ["cargo build -p wang-cli"]
deps = ["gen"]
dir = "crates/wang-cli"
env = { RUSTFLAGS = "-D warnings" }

[tasks.gen]
desc = "generate code"
cmds = ["./tools/gen.sh"]
```

- 依据：`tasks.rs::TaskFile`（`version: u32`、`vars: BTreeMap<String,String>`、`tasks: BTreeMap<String, Task>`）、`Task`（`desc/cmds/deps/dir/env`，均有默认值）
- 约束 1：`cmds` 为命令字符串数组，按顺序逐条执行；`deps` 为任务名数组；`dir` 相对任务文件根目录解析；`env` 为任务级环境变量。
- 约束 2：`vars` 为全局变量表，同时注入子进程环境；未声明字段 MUST 取默认空值（不强制 `version`）。
- 约束 3：任务名即 TOML 键；未知任务名 MUST 报 `` unknown task `{name}` ``。

### Requirement: R3-placeholders — `{{args}}` / `{{name}}` / `{{vars}}` 展开 [implemented]（2026-12-06 21:21 构建实测）

命令、`dir`、`env` 值在执行前 MUST 展开：`{{args}}` 替换为命令行附加参数以空格连接；`{{name}}` 替换为当前任务名；`{{key}}` 替换为 `vars` 中同名值。

- 依据：`tasks.rs::expand`（先 `{{args}}`，再 `{{name}}`，再遍历 `vars`）
- 约束 1：CLI 附加参数经 `-- args...` 传入；`{{args}}` 未被引用，含空格的参数按 shell 拆分规则进入命令行。
- 约束 2：未在 `vars` 中定义的占位符保持原样不报错；展开按字符串替换，不做转义。

#### Scenario: R3-placeholders 场景
- **Given** 任务 `run` 的 `cmds = ["echo {{args}}"]`，**When** 执行 `wang task run -- a b c`，**Then** 展开命令为 `echo a b c`。
- **Given** 根任务文件 `vars = { WANG = "target\\debug\\wang.exe" }` 且命令含 `{{WANG}}`，**When** 执行 `wang task run`，**Then** 替换为该 exe 路径。

### Requirement: R4-deps-topo — 依赖执行、去重与循环检测 [implemented]（2026-12-06 21:21 构建实测）

任务 MUST 先递归执行全部 `deps`，再执行自身命令；同一任务被多个依赖引用时 MUST 只执行一次；依赖链成环 MUST 报错并停止。

- 依据：`tasks.rs::run_one`（`executed` 集合去重、`stack` 环检测、先遍历 `deps` 再跑 `cmds`）
- 约束 1：循环诊断固定为 `` task dependency cycle detected at `{name}` ``。
- 约束 2：依赖按 `deps` 数组顺序执行；`BTreeMap` 任务键遍历有序，但执行顺序以依赖声明为准。
- 约束 3：依赖失败 MUST 中止当前任务链，不再执行后续依赖与命令。

#### Scenario: R4-deps-topo 场景
- **Given** `a` 依赖 `b` 与 `c`，`b` 依赖 `c`，**When** 执行 `wang task a`，**Then** `c` 只执行一次，顺序为 `c, b, a`。
- **Given** `x` 依赖 `y`，`y` 依赖 `x`，**When** 执行，**Then** 诊断含 `task dependency cycle detected`。

### Requirement: R5-execution — 命令执行、失败即停与环境变量 [implemented]（2026-12-06 21:21 构建实测）

每条命令 MUST 在任务 `dir`（缺省为任务文件根目录）下作为子进程执行：Windows 经 `cmd /C`，其它平台经 `sh -c`；命令退出码非 0 MUST 立即失败；任务级 `env` 与全局 `vars` MUST 注入子进程环境。

- 依据：`tasks.rs::run_one`（`Command::new("cmd")/("sh")`、`current_dir`、`process.env`、`status().success()` 判定）
- 约束 1：启动失败报 `cannot start \`{cmd}\`: {e}`；非零退出报 `` task `{name}` failed: `{cmd}` exited with {status} ``。
- 约束 2：失败即停——任一命令失败后不再执行同一任务的后续命令及其它未跑任务；已执行任务不回滚。
- 约束 3：命令经 shell 解释，支持管道与重定向；当前不提供 Wang 脚本式任务体（已知缺口）。

#### Scenario: R5-execution 场景
- **Given** 任务 `fail` 的命令为 `exit 3`，**When** 执行，**Then** 退出码非 0，诊断含 `exited with` 与状态码 3。
- **Given** 任务 `build` 设置 `dir = "src"`，**When** 执行，**Then** 子进程工作目录为任务文件根目录拼接 `src`。

### Requirement: R6-list — `--list` 输出格式 [implemented]（2026-12-06 21:21 构建实测）

`wang task --list`（或省略任务名）MUST 列出全部任务；空清单与带描述两种行格式分开。

- 依据：`tasks.rs::run`（`list || name.is_none()` 分支）
- 约束 1：无任务时打印 `no tasks defined in {root}/wang.tasks.toml`；有任务时首行 `tasks in {root}/wang.tasks.toml:`。
- 约束 2：无描述的行格式为 `  {name}`；有描述为 `  {name:<20} {desc}`（名字左对齐至 20 字符）。

#### Scenario: R6-list 场景
- **Given** 根目录 `wang.tasks.toml` 定义 `build / check / format / run / test` 五个任务（含 `[vars]` 与 `deps`），**When** 执行 `.\target\debug\wang.exe task --list`，**Then** stdout 首行为 `tasks in ...wang.tasks.toml:`，依次列出上述五个任务，带描述的行含 desc 文本。

### Requirement: R7-workspace — `--all` 工作区成员发现与汇总 [implemented]（2026-12-07 构建实测）

`check` / `build` / `test` MUST 支持 `--all`：从给定路径向上查找 `wang.project.toml`，解析 `[workspace] members`（相对路径；`*` 匹配单段目录名），递归收集每个成员目录下含 `wang.toml` 的嵌套项目，逐个执行对应操作。

#### Scenario: R7-workspace 场景
- **Given** 仓库根有 `wang.project.toml`，`members = ["apps/*"]`，`apps/hello` 与 `apps/nested/inner` 各含 `wang.toml`，**When** 执行 `wang check --all`，**Then** 逐个打印两个成员 `ok`，汇总行为 `workspace: 2 member(s), 2 ok, 0 failed`，退出码 0。
- **Given** 某成员编译失败，**When** 执行 `wang test --all`，**Then** 该成员标记 `failed`，汇总行 `failed` 计数 ≥ 1，退出码非 0。

#### Scenario: Nested members own separate test files
- **WHEN** both an outer package and a nested package are discovered members
- **THEN** workspace VM tests, native tests and group listing MUST stop the outer test walk at the nested member root and handle the nested member separately
- **AND** an empty outer selection in strict mode MUST NOT succeed on the nested member's tests; the nested member still runs

#### Scenario: Shared workspace build output keeps member artifacts independent
- **WHEN** `wang build --all -o <dir>` selects more than one workspace member, including members with the same package name
- **THEN** build artifacts and pack metadata for each member MUST go to its own deterministic subdirectory, using its canonical workspace-relative path rather than its package name; the workspace root member uses a distinct reserved slot
- **AND** an invalid or colliding output mapping MUST fail before any member hook runs or any output is written; the CLI prints each chosen member output directory
- **AND** without `-o`, with only one workspace member, or without a workspace, the existing output behavior remains unchanged.

#### Scenario: No workspace preserves the exact command target
- **WHEN** `--all` is requested and no surrounding `wang.project.toml` is found
- **THEN** `check` and `build` MUST use the same explicit file or directory as without the flag, even when the manifest has a different default entry
- **AND** `test` and its group listing MUST preserve the selected file or subtree and its relative group names, without requiring a standalone package there or selecting unrelated siblings

#### Scenario: A discovered workspace takes precedence
- **WHEN** `--all` finds a workspace above an explicitly selected source file
- **THEN** the declared members MUST still determine the command targets
- **AND** an invalid workspace manifest MUST report an error, not fall back to the ordinary command

**R7-workspace 约束与验证依据**

- 依据：`crates/wang-core/src/project.rs::discover` / `load_file` / `collect_projects`；CLI 包装在 `crates/wang-cli/src/main.rs::requested_workspace` / `run_workspace_members`。
- 约束 1：每个成员打印 `member <name> (<rel>) ... ok` 或 `... failed: <原因>`；末尾打印 `workspace: <N> member(s), <M> ok, <K> failed`。
- 约束 2：任一成员失败 MUST 使命令退出码非 0；其余成员继续执行。
- 约束 3：未命中 `wang.project.toml` 时 MUST 退化为单包行为，与无工作区时完全一致。
- 约束 4（边界）：工作区不做成员依赖拓扑排序；`run` / `pprof` / `analysis` / `build-bin` / `build-lib` 不提供 `--all`。

### Requirement: R8-build-hooks — `[build]` 生命周期钩子 [implemented]（2026-12-07 构建实测）

`wang.toml` 的可选 `[build]` 段 MUST 支持 `before` / `after` / `on_fail` 三个 Wang 脚本相对路径；钩子由解释器在 build / test / pack 前后执行。

#### Scenario: R8-build-hooks 场景
- **Given** 包 `[build] before = "scripts/before.wang"`，钩子 `return 1`，**When** 执行 `wang build`，**Then** 输出 `build hook \`before\` exited with code 1`，退出码非 0，不进入主构建。
- **Given** 钩子恢复为成功脚本，**When** 重新构建，**Then** before / after 依次执行，构建成功。

**R8-build-hooks 约束与验证依据**

- 依据：`crates/wang-core/src/manifest.rs::BuildHooks`；CLI 包装 `main.rs::with_lifecycle` / `run_hook`。
- 约束 1：`before` 在主操作前执行，失败即中止；`after` 在主操作成功后执行；`on_fail` 在主操作失败后执行，其失败不覆盖原始错误。
- 约束 2：钩子脚本 `fn main()` 返回非零整数或运行时报错即失败，退出码透传；钩子脚本缺失 MUST 显式报错。
- 约束 3：MUST NOT 支持外部 shell 命令；钩子只能是 Wang 源码文件。
- 约束 4：挂载点为 `build`（含 Cranelift 原生入口）、`test`、`build-bin`、`build-lib`；`check` 不挂钩子。
