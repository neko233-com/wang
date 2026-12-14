## MODIFIED Requirements

### Requirement: R3-lock-file — `wang.lock` 结构与写入时机 [implemented]

`wang.lock` MUST 为 TOML：`version = 1` + `[[packages]]` 列表，每项含 `name`、`git`、`tag`（或 branch）、`commit`；lock MUST 在 `resolve_all` 递归解析全部依赖后写入包根；无实际 Git 依赖（纯 path，包括 path 优先的覆盖）时 MUST 不创建、改写或删除根锁。

- 依据：`crates/wang-core/src/manifest/graph.rs`（`Walk` 采集经核对的提交，`collect` 在整图解析后写入根锁）。
- 约束：`commit` 仅 Git 依赖记录，path 依赖不记录来源、引用或提交。`tag` 字段取标签或分支原值；同一 Git 缓存根只遍历一次，锁文件按依赖名和准确来源各记一行。

#### Scenario: R3-lock-file 场景
- **Given** 一个 git tag 依赖已解析，**When** 执行 `wang get`，**Then** 包根生成 `wang.lock`，内容片段形如：
```toml
version = 1
[[packages]]
name = "mylib"
git = "https://github.com/neko233-com/mylib"
tag = "v0.1.0"
commit = "..."
```

### Requirement: R8-tag-pinning — tag 不可变性风险与 commit pin [implemented]

lock 文件 MUST 记录每个 git 依赖解析时的 `commit`；后续解析 MUST 读取 lock，并在调用方（`wang get` / `wang run` / `wang check` 的依赖装载）中强制缓存检出该 commit。

#### Scenario: R8-tag-pinning 场景
- **Given** `wang.lock` 已固定 `commit`，**When** tag 被强推移动后再次普通 `wang get`，**Then** 缓存被 checkout 回 lock commit，lock 记录仍是旧 rev，编译内容不随 tag 漂移。
- **Given** lock commit 在远端已不可达，**When** 解析，**Then** 输出无法 checkout pin commit 的错误并非 0 退出。
- **Given** lock 已固定旧分支提交，**When** 执行 `wang get --update`，**Then** 缓存 detach 到该远端分支本次获取的提交，lock 重写为核验过的新 HEAD。

**R8-tag-pinning 约束与验证依据**

- 依据：`crates/wang-core/src/manifest.rs`（`manifest/graph.rs::Walk` 记录 `commit`；`manifest/graph.rs::Selections` / `ensure_commit` 读取并 checkout pin；`manifest/update.rs::refresh_to_tip` 供 `--update` 精确更新；`loader.rs` 依赖解析走 locked 版本）
- 约束 1：普通解析时缓存 HEAD 与 lock commit 不一致，先查本地提交对象，缺少才尝试获取，再 `git checkout --detach <commit>`。
- 约束 2：拿不到 pin commit 时 MUST 报错并中止，不得回退到 tag 当前指向。
- 约束 3：Git 依赖的 lock 缺失时按 tag 克隆并写锁；已存在但无法读取、损坏或版本不受支持的 lock MUST 明确拒绝，不得按缺失处理。`get` 与 `get --update` 也检验已解析 path 依赖自己的锁，包括无下级依赖的叶子；拒绝时不得写根锁。源码 watch MUST 跟踪包根及导入依赖的 lock，包括尚未存在的文件。
- 约束 4：普通 `wang get`（未带 `--update`）MUST 保留既有 lock 条目的 `commit`，重写 lock 时沿用旧 rev；缓存检出与 lock 记录都不得被漂移后的 tag / 分支头覆盖。
- 约束 5：单个直接 Git 依赖顺序执行 `wang get --update` 时，MUST 在创建或访问缓存前按 Git 完整引用格式校验所选名称。无论新克隆还是复用缓存，MUST 精确获取 origin 的 `refs/tags/<tag>`、`refs/heads/<branch>` 或未指定时的远端 `HEAD`（标签优先）。MUST 只在本次单引用获取成功后解析到完整提交号，以该提交号 detach 并核对实际 HEAD 后才能写入更新记录。
- 约束 6：普通解析在本地发现声明的 tag/branch 指向与 lock commit 不一致时，MUST 打印一条 `[wang] lock: ... moved; keeping pinned commit ...` 告警，但仍保持 lock commit；仅 `--update` 允许前进。

#### Scenario: Distinguish branches, annotated tags and remote HEAD
- **WHEN** a branch has advanced but a same-name annotated tag and the default branch point elsewhere
- **THEN** an explicit update MUST use only the selected remote reference peeled to a commit, not the current checkout, local branch or previous fetch result
- **AND** an ordinary get with the pinned object installed MUST retain that pin offline

#### Scenario: Preserve the lock on a failed direct refresh
- **WHEN** the selected reference is invalid, missing, cannot resolve to a commit, or checkout fails or disagrees with that commit
- **THEN** the update MUST fail before writing the root lock, retaining its original bytes
- **AND** a selected tag with the same locked dependency name, origin and reference MUST NOT advance to a different commit even on a fresh clone; changing the declared tag explicitly selects a new reference

#### Scenario: Reject ambiguous selected Git pins before cache access

- **WHEN** multiple lock rows match the same selected dependency name and exact declared Git origin, even if the rows have different references or identical commits
- **THEN** ordinary load, source watch, durable identity resolution, get and get with update MUST reject the ambiguity before accessing that dependency cache and MUST NOT rewrite the lock
- **AND** a different name or origin alone MUST NOT collide, and a local path override MUST NOT select or emit a Git pin for its dormant Git metadata

#### Scenario: Do not emit an ambiguous version-1 lock

- **WHEN** two collected Git records would have the same name and origin in the root lock
- **THEN** get MUST reject the conflict before writing the root lock, rather than allowing a subsequent load to interpret the first row

#### Scenario: One transitive selection across get, source loads and configuration snapshots

- **WHEN** an application imports a package that declares a Git dependency
- **THEN** ordinary resolution MUST use the exact dependency name and Git origin to select the application and declaring package pins from the validated lock inputs, without a second lookup from disk for that edge
- **AND** one available pin is binding, two matching pins agree, and disagreement or a selected Git row without a full lowercase commit MUST fail before accessing that edge's Git cache
- **AND** no pin is inferred from a different name or origin, local path overrides do not consult dormant Git rows, and durable identity queries keep their independent proof rules

#### Scenario: Explicit transitive refresh respects a maintained child lock

- **WHEN** the application requests an explicit update and an independent declaring package lock selects a Git commit
- **THEN** the exact fetched tip MUST agree with that child pin before it can replace an older application branch pin, with no weakening of the same-tag guard
- **AND** a missing child pin permits a normal explicit update; the command MUST NOT create or update a lock in that declaring package

#### Scenario: Publish a coherent version-1 graph

- **WHEN** dependencies share a canonical checkout during a single resolution
- **THEN** the first selection MUST NOT be replaced by a conflicting later edge; get records each distinct name and exact origin once while traversing that package once
- **AND** get and update MUST validate the locks of all selected packages including Git leaves, require verified Git commits, and finish validation and encoding before writing the root lock
- **AND** on a resolution or validation failure the original root lock bytes or absence MUST be preserved; this does not promise cache rollback, concurrent writer isolation or crash-safe file replacement
