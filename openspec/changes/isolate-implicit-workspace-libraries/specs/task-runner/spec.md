## MODIFIED Requirements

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
- **AND** with only one workspace member, or without a workspace, the existing output behavior remains unchanged.

#### Scenario: Implicit library destinations belong to their members
- **WHEN** `wang build --all --mode lib` selects more than one workspace member with target `native` and no `-o`
- **THEN** the CLI MUST place each library and its corresponding pack metadata in that member's canonical `build/` directory, not a shared caller-relative directory, even for identical package names
- **AND** the CLI MUST preflight all destinations before any member lifecycle hook or write, rejecting out-of-workspace canonical roots, repeated destinations and existing non-plain output directories, and print the chosen directories
- **AND** default native binary and Web destinations, standalone `build-lib` and explicit output slots are unchanged.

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
