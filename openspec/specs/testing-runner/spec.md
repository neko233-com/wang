# testing-runner — `@test` 注解与 `wang test` 测试运行器

## Purpose

> 范围：测试函数发现、过滤、并行执行、输出汇总与退出码。
> 不含：断言内置函数本身（见 [`../interpreter/spec.md`](../interpreter/spec.md) R7）、注解元数据保留（见 [`../annotations-reflection/spec.md`](../annotations-reflection/spec.md) R4）。
> 实现：`crates/wang-core/src/testing.rs`、`crates/wang-cli/src/main.rs::cmd_test`。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-cli-wiring | `wang test` 命令接线与参数 | [implemented]（2026-12-06 21:21 构建实测） |
| R2-discovery | `@test` 函数发现与跳过规则 | [implemented]（2026-12-06 21:21 构建实测） |
| R3-isolation-parallel | 并行度与每测试 VM 隔离 | [implemented]（2026-12-06 21:21 构建实测） |
| R4-output-exit | 结果输出、汇总与退出码 | [implemented]（2026-12-06 21:21 构建实测） |
| R5-gaps | 未覆盖能力（超时、夹具、热全局保留） | [planned] |
| R6-mock | mock 注册表与接口替身 | [partial] |
| R7-file-convention | `*.test.wang` 命名约定与目录递归发现 | [implemented]（2026-12-07 构建实测） |

> 实测基线：`target\debug\wang.exe`（2026-12-06 21:21 构建）复跑通过；构建门禁以稳定快照为准。已知缺口（无超时/夹具/分组、热全局不保留）见 R5 与各条约束，不作为不可用的理由。

---

## Requirements

### Requirement: R9-list-tests — Checked discovery without execution
调用 `wang test [PATH] [FILTER] --list [--json]` 时 MUST 使用 R2 的正式检查结果和目录发现，输出单份 `wang-tests/1` JSON；默认缩进，`--json` 紧凑。不得运行钩子、全局初始化、入口或测试。允许 `--profile`、`--group`，拒绝与 `--all`、`--native`、`--list-groups`、`--strict`、显式 jobs、quiet 或 verbose 组合；test 子命令的 `--json` 必须与 `--list` 共用。

#### Scenario: 带跳过和过滤的清单
- **WHEN** 在目录或单文件列举用例
- **THEN** 按发现路径、函数名、项目内模块号确定排序，tests 给出相对文件路径、组、函数、模块号、平台与跳过原因；无参约束等导致的排除另列 excluded，不计入总数。单文件用文件名，无匹配可返回空成功。

#### Scenario: 失败不得伪装成部分成功
- **WHEN** 未知组、未知 profile、非法平台注解或任一文件未通过检查
- **THEN** 非零退出且 stdout 仅含 ok=false、diagnostics 和空清单；参数拼写或互斥错误由 CLI 解析器拒绝。

### Requirement: R1-cli-wiring — `wang test` 命令接线与参数 [implemented]（2026-12-06 21:21 构建实测）

`wang test [PATH] [FILTER] [-j JOBS] [-v]` MUST 解析为：`PATH` 默认为当前目录；`FILTER` 为可选子串；`-j/--jobs` 并行工作线程数默认 4；`-v/--verbose` 同时打印通过测试的捕获输出。

- 依据：`crates/wang-cli/src/main.rs::Command::Test`（clap 参数定义）、`cmd_test` 转调 `wang_core::testing::run_tests(path, filter, jobs, verbose)`
- 约束：`PATH` 先经 `driver::build` 编译；编译诊断 MUST 按 [`../interpreter/spec.md`](../interpreter/spec.md) R4 的格式渲染后退出非 0。
- 约束：`FILTER` 按测试名子串匹配（`contains`），不是正则、不是全等。

#### Scenario: R1-cli-wiring 场景
- **Given** `examples\Tests.test.wang` 含 14 个 `@test` 函数（其中 1 个 `@skip`），**When** 执行 `.\target\debug\wang.exe test examples\Tests.test.wang -j 8`，**Then** 首行打印 `running 14 test(s) with 8 thread(s)`（可运行测试为 13，线程数钳制到 `-j 8`），13 个用例 `ok`、1 个 `skipped`，汇总 `result: 13 passed, 1 skipped, 0 failed, 14 total`。
- **Given** 执行 `wang test examples\Tests.test.wang json`，**When** 过滤，**Then** 仅运行名含 `json` 的测试函数。

### Requirement: R2-discovery — `@test` 函数发现与跳过规则 [implemented]（2026-12-06 21:21 构建实测）

运行器 MUST 从 `CheckedProject.reflection.functions` 中收集注解名为 `test` 或 `Test` 的函数；带参数、`extern fn` 或无函数体的候选 MUST 跳过并在 stderr 打印跳过原因。

#### Scenario: R2-discovery 场景
- **Given** 源码含 `@test fn f(a: i32) { }`，**When** 运行测试，**Then** stderr 含 `test functions must take no parameters`，该函数不计入总数。
- **Given** 单文件内没有任何 `@test` 函数，**When** 运行 `wang test <file>.test.wang`，**Then** stdout 含 `no \`@test\` functions found`，退出码 0。
- **Given** 目录内某个 `*.test.wang` 没有 `@test` 函数，**When** 目录模式运行，**Then** 该文件打印 `no tests in <file>`，不计入失败。

**R2-discovery 约束与验证依据**

- 依据：`testing.rs::run_tests`（注解名匹配、`params.is_empty()`、`is_extern || body.is_none()` 分支）
- 约束 1：跳过提示文案固定为 `` [wang] skipping `{name}`: test functions must take no parameters `` 与 `` [wang] skipping `{name}`: test function has no body ``。
- 约束 2：无任何候选时 MUST 打印 `no \`@test\` functions found` 并返回成功。
- 约束 2b：带 `@skip` / `@ignore` 注解的测试 MUST 计入总数、标记为 `skipped`、不计入失败；其函数体不执行。
- 约束 3：函数级发现仅依赖反射注解；文件级发现按 R7 的 `*.test.wang` 命名约定递归扫描。单文件入参不校验后缀，直接编译该文件。

### Requirement: R3-isolation-parallel — 并行度与每测试 VM 隔离 [implemented]（2026-12-06 21:21 构建实测）

每个测试 MUST 在独立的 `Vm`（`BufferHost`）中执行；工作线程数 MUST 钳制在 `1..=total`；各测试从同一 `CheckedProject` 克隆装载。

#### Scenario: R3-isolation-parallel 场景
- **Given** 含 2 个用例的自建包（一通过、一失败），**When** 执行 `.\target\debug\wang.exe test <pkg> -j 2`，**Then** 首行 `running 2 test(s) with 2 thread(s)`，两者在各自 VM 内执行，一个测试的 `List`/`Map` 局部值不出现在另一个测试中。
- **Given** 单个测试，**When** 运行，**Then** 实际工作线程数为 1（`jobs` 被钳制到测试总数）。

**R3-isolation-parallel 约束与验证依据**

- 依据：`testing.rs`（`Arc<Mutex<Vec<TestCase>>>` 队列、`std::thread::spawn`、每线程 `Vm::new(BufferHost::new())`、`vm.load(program.clone(), false)`、`vm.run_function(module, name, Vec::new())`）
- 约束 1：`load` 的 `preserve_hot` 参数为 `false`，测试间 `hot var` 全局不保留、不共享；每个测试从初始全局状态开始。
- 约束 2：测试之间不共享 VM 作用域与全局表；但 `program` 本身按 `Arc` 克隆，静态函数/结构体定义共享。
- 约束 3：当前并行模型是 OS 线程 + 互斥队列；不保证测试内的全局可变状态互不影响以外的线程（Wang 层无共享可变全局通道）。

### Requirement: R4-output-exit — 结果输出、汇总与退出码 [implemented]（2026-12-06 21:21 构建实测）

每个测试 MUST 输出一行结果；通过为 `test {name} ... ok ({ms} ms)`，跳过为 `test {name} ... skipped`，失败为 `test {name} ... FAILED ({ms} ms)`，失败诊断写入 stderr；末尾 MUST 打印 `result: {passed} passed, {skipped} skipped, {failed} failed, {total}`；存在失败时运行器返回错误并以退出码 1 结束，全部通过返回 0。

#### Scenario: R4-output-exit 场景
- **Given** 上述含失败用例的自建包，**When** 执行 `.\target\debug\wang.exe test <pkg> -j 2`，**Then** 通过用例打印 `test adds ... ok (0 ms)`；失败用例 stderr 含 `error: runtime error: assertion failed: \`1\` != \`2\`` 并带调用栈 note；汇总行计数与失败数一致，退出码非 0。
- **Given** 全部通过的 `examples\Tests.test.wang`，**When** 运行，**Then** 退出码 0，汇总行 `0 failed`。

**R4-output-exit 约束与验证依据**

- 依据：`testing.rs`（结果按名字排序、`TestResult` 汇总、`Err("{n} test(s) failed")`）、`main.rs`（错误消息打印后 `exit(1)`）
- 约束 1：`-v` 时通过测试的捕获输出（`BufferHost.out/err`）也 MUST 打印；非 verbose 仅打印失败测试的输出。
- 约束 2：耗时为 `Instant::now()` 到执行结束的毫秒数；输出顺序按测试名排序，不按完成先后。
- 约束 3：测试函数返回值忽略；断言失败经 `assert` / `assert_eq` / `assert_ne` 转为运行期诊断（见 interpreter R7）。

### Requirement: R5-gaps — 未覆盖能力 [planned]

目标契约 SHALL 补充：单测试超时与取消、`@before/@after` 夹具、测试标签分组、仅运行单行/模块、测试内存泄漏检测、与协程调度兼容的测试隔离。

- 依据：当前 `testing.rs` 无超时、夹具、标签相关分支；无基准工具挂钩
- 约束：在这些能力落地前，文档 MUST NOT 声称支持；热更全局在测试间的保留策略属于本需求范围，当前为不保留。

#### Scenario: R5-gaps 场景（目标，当前不成立）
- **Given** 标注 `@timeout(100) fn hang() { Time.SleepMs(5000) }`，**When** 目标运行器执行，**Then** 该测试在 100 ms 后标记超时失败（当前无此机制）。

### Requirement: R6-mock — mock 注册表与接口替身 [partial]

`Mock.Set(name, value)` / `Mock.Get(name)` / `Mock.GetI64(name)` / `Mock.GetBool(name)` / `Mock.Has(name)` / `Mock.Clear()` SHALL 提供按名称替换的测试值注册表，每个测试 VM 独立；未注册或类型不符 MUST 报错。接口替身通过真实类/假类实现同一 `interface` 完成。

- 依据：`builtins.rs` 的 `mock.*`、`Vm` 的 `mocks` 表、`examples/Mock.test.wang`
- 约束：注册表只替换显式读取的 mock 值，不自动改写函数调用。
- 约束：自动 mock 生成需要闭包/函数值，仍为 `[planned]`。
- 约束：各编译后端 MUST 实现相同的注册表与错误行为，未支持的后端必须显式拒绝，不得静默生成不可用二进制。自举目标见 selfhost-subset S37。

#### Scenario: R6-mock 场景
- **Given** 同文件前一测试写入 `Mock.Set("shared", false)` 且未清理，**When** 下一个测试开始，**Then** VM 和 native 均在全局初始化前提供空注册表，`Mock.Has("shared")` 为 `false`。
- **Given** `Mock.Set("player", "Neko")`，**When** `Mock.Get("player")`，**Then** 输出 `Neko`；`Mock.Clear()` 后 `Mock.Has("player")` 为 `false`。
- **Given** `examples/Mock.test.wang` 中的 `Greeter` 真实类/假类，**When** `wang test examples/Mock.test.wang -j 2`，**Then** 3 passed。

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

### Requirement: R8-test-groups — 分层测试组与严格执行
测试器 SHALL 用相对文件路径去掉 .test.wang 作为组名，--group 精确匹配组及子树，--list-groups 不执行用例。--strict MUST 拒绝零执行及未支持文件。native MUST 按过滤结果生成入口，按文件限制并发，核对退出码和预期结果，禁止清理其它进程。

#### Scenario: 父组和函数过滤
- **WHEN** 对包含 math/add.test.wang 和 math2/a.test.wang 的目录运行 test 且指定 --group math 与函数子串
- **THEN** 只执行 math 下匹配的用例，串行与并行计数相同。

#### Scenario: 未覆盖文件
- **WHEN** 原生严格运行中某文件不能编译
- **THEN** 诊断标明文件且退出非零，不回退解释器。

#### Scenario: 文件间工作目录隔离
- **WHEN** 解析到 Sys.OsSetCwd 时
- **THEN** 该程序内各用例独占进程工作目录，结束时恢复目录，其他用例执行和项目加载不得并发读到临时目录。

### Requirement: R9-cross-evidence — 跨平台回归与脚本基准
测试门禁 MUST 核对超过 50,000 条具名确定性向量的分组、唯一性和执行结果。基准 SHALL 对比相同任务的实际输出，报告样本、平台和耗时；未测内存不得记成零。macOS 原生和 Linux 容器结果必须独立记录。

#### Scenario: 不重复计数
- **WHEN** 同一语料执行串行和并行测试
- **THEN** 按文件和函数逐条核实，两个后端及重复执行不累计用例数。

### Requirement: R10-builtin-vectors — 内置包回归
内置包门禁 MUST 在九个导入入口上覆盖正常使用与边界条件。生成的测试必须有独立预期值，按包名归组，可复现且不能把同一测试的重复运行累加。

#### Scenario: 内置包检查
- **WHEN** 检查生成的包级向量时
- **THEN** 内容漂移或重复的测试体报错，运行时无需生成器。

### Requirement: R11-platform — 平台限定测试
测试器 MUST 解析 @test 上唯一的 @platform("windows")、@platform("linux") 或 @platform("macos")，根据测试进程的宿主系统选择用例。无效参数和重复注解必须报错，不能静默跳过。

#### Scenario: Windows 专用系统调用
- **WHEN** 在 Linux 运行同时包含 Windows 限定和通用测试的文件
- **THEN** VM 将受限用例列为 skipped，native 不生成其测试入口，其他用例照常执行；严格模式仍拒绝零执行。

### Requirement: R12-watch-fixtures — Win64 监视夹具进程归属

Windows x64 的 `watch_source`、`watch_archive` 集成夹具 MUST 在子进程恢复前确认各自私有 Job 成员资格，并为监视、冷对照与打包设置期限。停止或超时仅可结束本次 Job；成功回收需要根进程退出、双流完整关闭与活动进程数归零。超时后清理成功不得冒充测试正常结束。

#### Scenario: 两个有限监视实例

- **WHEN** 一次测试在独立目录启动两个源码监视器，观察初始结果后请求停止一个
- **THEN** 已停实例两路输出结束，另一个仍能响应依赖更新；离域清理有界，不按名称终止进程。

#### Scenario: 归档监视自然结束

- **WHEN** 监视中的兼容版本最后自行返回
- **THEN** 必须保留两路输出各自的行序并确认真实成功退出，不能将主动停止或清理未完成判为自然成功。
