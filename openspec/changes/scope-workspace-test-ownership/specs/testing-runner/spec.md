## MODIFIED Requirements

### Requirement: R7-file-convention — `*.test.wang` 命名约定与目录递归发现 [implemented]（2026-12-07 构建实测）

测试文件 MUST 命名为 `*.test.wang`；普通目录模式的 `wang test <PATH>` MUST 递归收集所有后缀 `.test.wang` 的文件，跳过 `target`、`build`、`build-*`、`dist`、`node_modules`、`.git`、`.worktrees` 目录；结果按路径字符串排序并去重。

#### Scenario: R7-file-convention 场景
- **Given** 临时目录含嵌套 `a.test.wang`、`sub/b.test.wang` 与 `target/x.test.wang`、`build/y.test.wang`，**When** `discover_test_files(root)`，**Then** 仅返回 `a.test.wang` 与 `sub/b.test.wang`，顺序按路径字符串排序。
- **Given** `examples\` 目录，**When** `.\target\debug\wang.exe test examples -j 8`，**Then** 逐段运行 `tests.test.wang` 与 `mock.test.wang`，全局汇总聚合两文件用例数，退出码 0。
- **Given** 空目录，**When** `wang test <dir>`，**Then** 打印 `no *.test.wang files found`，退出码 0。
- **Given** 仓库根目录，**When** `.\target\debug\wang.exe test . -j 8`，**Then** 递归发现全部 `*.test.wang`（examples、stdlib/tests、libraries 各库 tests），跳过 `target`/`build`/`dist` 等产物目录。

#### Scenario: Workspace file selection uses known member boundaries
- **WHEN** testing an actual workspace with `--all`
- **THEN** VM, native and group listing MUST share the same per-member file discovery, stopping at another already discovered workspace root before entering it
- **AND** plain directory, explicit-file and read-only listing behavior remains unchanged

**R7-file-convention 约束与验证依据**

- 依据：`testing.rs::discover_test_files`（单文件直返、目录递归 `walk_dir`、`skipped_dir` 黑名单、排序 + `dedup`）、`run_tests` 目录模式逐文件编译运行并聚合汇总。
- 约束 1：单文件入参行为与历史完全一致——不校验后缀，测试名不带文件前缀，空候选打印 `no \`@test\` functions found`。
- 约束 2：目录模式下每个发现文件单独编译运行；测试名输出为 `<相对入参根路径>::<函数名>`；按文件分段输出（段首 `== <relpath> ==`）。
- 约束 3：目录模式下某文件没有 `@test` 函数 MUST 打印 `no tests in <file>`，不计入失败；目录里没有任何 `*.test.wang` 文件 MUST 打印 `no *.test.wang files found` 且退出码 0。
- 约束 4：目录模式末尾仍打印一行全局汇总 `result: N passed, M skipped, K failed, T total`，计数跨文件聚合；任一文件编译失败或用例失败即退出码非 0。
- 约束 5：`smoke.wang` 等 AOT 冒烟程序不属于 `*.test.wang`，不被测试运行器发现。
