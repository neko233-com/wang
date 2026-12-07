# testing-runner — `@test` 注解与 `wang test` 测试运行器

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

> 实测基线：`target\debug\wang.exe`（2026-12-06 21:21 构建）复跑通过；构建门禁以稳定快照为准。已知缺口（无超时/夹具/分组、热全局不保留）见 R5 与各条约束，不作为不可用的理由。

---

### R1-cli-wiring — `wang test` 命令接线与参数 [implemented]（2026-12-06 21:21 构建实测）

`wang test [PATH] [FILTER] [-j JOBS] [-v]` MUST 解析为：`PATH` 默认为当前目录；`FILTER` 为可选子串；`-j/--jobs` 并行工作线程数默认 4；`-v/--verbose` 同时打印通过测试的捕获输出。

- 依据：`crates/wang-cli/src/main.rs::Command::Test`（clap 参数定义）、`cmd_test` 转调 `wang_core::testing::run_tests(path, filter, jobs, verbose)`
- 约束：`PATH` 先经 `driver::build` 编译；编译诊断 MUST 按 [`../interpreter/spec.md`](../interpreter/spec.md) R4 的格式渲染后退出非 0。
- 约束：`FILTER` 按测试名子串匹配（`contains`），不是正则、不是全等。

#### 场景
- **Given** `examples\tests.wang` 含 7 个 `@test` 函数（其中 1 个 `@skip`），**When** 执行 `.\target\debug\wang.exe test examples\tests.wang -j 8`，**Then** 首行打印 `running 7 test(s) with 6 thread(s)`（可运行测试为 6），6 个用例 `ok`、1 个 `skipped`，汇总 `result: 6 passed, 1 skipped, 0 failed, 7 total`。
- **Given** 执行 `wang test examples\tests.wang json`，**When** 过滤，**Then** 仅运行名含 `json` 的测试函数。

### R2-discovery — `@test` 函数发现与跳过规则 [implemented]（2026-12-06 21:21 构建实测）

运行器 MUST 从 `CheckedProject.reflection.functions` 中收集注解名为 `test` 或 `Test` 的函数；带参数、`extern fn` 或无函数体的候选 MUST 跳过并在 stderr 打印跳过原因。

- 依据：`testing.rs::run_tests`（注解名匹配、`params.is_empty()`、`is_extern || body.is_none()` 分支）
- 约束 1：跳过提示文案固定为 `` [wang] skipping `{name}`: test functions must take no parameters `` 与 `` [wang] skipping `{name}`: test function has no body ``。
- 约束 2：无任何候选时 MUST 打印 `no \`@test\` functions found` 并返回成功。
- 约束 2b：带 `@skip` / `@ignore` 注解的测试 MUST 计入总数、标记为 `skipped`、不计入失败；其函数体不执行。
- 约束 3：发现仅依赖反射注解，不扫描文件路径约定（不需要 `tests/` 目录）。

#### 场景
- **Given** 源码含 `@test fn f(a: i32) { }`，**When** 运行测试，**Then** stderr 含 `test functions must take no parameters`，该函数不计入总数。
- **Given** 包内没有任何 `@test` 函数，**When** 运行 `wang test <pkg>`，**Then** stdout 含 `no \`@test\` functions found`，退出码 0。

### R3-isolation-parallel — 并行度与每测试 VM 隔离 [implemented]（2026-12-06 21:21 构建实测）

每个测试 MUST 在独立的 `Vm`（`BufferHost`）中执行；工作线程数 MUST 钳制在 `1..=total`；各测试从同一 `CheckedProject` 克隆装载。

- 依据：`testing.rs`（`Arc<Mutex<Vec<TestCase>>>` 队列、`std::thread::spawn`、每线程 `Vm::new(BufferHost::new())`、`vm.load(program.clone(), false)`、`vm.run_function(module, name, Vec::new())`）
- 约束 1：`load` 的 `preserve_hot` 参数为 `false`，测试间 `hot var` 全局不保留、不共享；每个测试从初始全局状态开始。
- 约束 2：测试之间不共享 VM 作用域与全局表；但 `program` 本身按 `Arc` 克隆，静态函数/结构体定义共享。
- 约束 3：当前并行模型是 OS 线程 + 互斥队列；不保证测试内的全局可变状态互不影响以外的线程（Wang 层无共享可变全局通道）。

#### 场景
- **Given** 含 2 个用例的自建包（一通过、一失败），**When** 执行 `.\target\debug\wang.exe test <pkg> -j 2`，**Then** 首行 `running 2 test(s) with 2 thread(s)`，两者在各自 VM 内执行，一个测试的 `List`/`Map` 局部值不出现在另一个测试中。
- **Given** 单个测试，**When** 运行，**Then** 实际工作线程数为 1（`jobs` 被钳制到测试总数）。

### R4-output-exit — 结果输出、汇总与退出码 [implemented]（2026-12-06 21:21 构建实测）

每个测试 MUST 输出一行结果；通过为 `test {name} ... ok ({ms} ms)`，跳过为 `test {name} ... skipped`，失败为 `test {name} ... FAILED ({ms} ms)`，失败诊断写入 stderr；末尾 MUST 打印 `result: {passed} passed, {skipped} skipped, {failed} failed, {total}`；存在失败时运行器返回错误并以退出码 1 结束，全部通过返回 0。

- 依据：`testing.rs`（结果按名字排序、`TestResult` 汇总、`Err("{n} test(s) failed")`）、`main.rs`（错误消息打印后 `exit(1)`）
- 约束 1：`-v` 时通过测试的捕获输出（`BufferHost.out/err`）也 MUST 打印；非 verbose 仅打印失败测试的输出。
- 约束 2：耗时为 `Instant::now()` 到执行结束的毫秒数；输出顺序按测试名排序，不按完成先后。
- 约束 3：测试函数返回值忽略；断言失败经 `assert` / `assert_eq` / `assert_ne` 转为运行期诊断（见 interpreter R7）。

#### 场景
- **Given** 上述含失败用例的自建包，**When** 执行 `.\target\debug\wang.exe test <pkg> -j 2`，**Then** 通过用例打印 `test adds ... ok (0 ms)`；失败用例 stderr 含 `error: runtime error: assertion failed: \`1\` != \`2\`` 并带调用栈 note；汇总行计数与失败数一致，退出码非 0。
- **Given** 全部通过的 `examples\tests.wang`，**When** 运行，**Then** 退出码 0，汇总行 `0 failed`。

### R5-gaps — 未覆盖能力 [planned]

目标契约 SHALL 补充：单测试超时与取消、`@before/@after` 夹具、测试标签分组、仅运行单行/模块、测试内存泄漏检测、与协程调度兼容的测试隔离。

- 依据：当前 `testing.rs` 无超时、夹具、标签相关分支；无基准工具挂钩
- 约束：在这些能力落地前，文档 MUST NOT 声称支持；热更全局在测试间的保留策略属于本需求范围，当前为不保留。

#### 场景（目标，当前不成立）
- **Given** 标注 `@timeout(100) fn hang() { time.sleep_ms(5000) }`，**When** 目标运行器执行，**Then** 该测试在 100 ms 后标记超时失败（当前无此机制）。

### R6-mock — mock 注册表与接口替身 [partial]

`mock.set(name, value)` / `mock.get(name)` / `mock.get_i64(name)` / `mock.get_bool(name)` / `mock.has(name)` / `mock.clear()` SHALL 提供按名称替换的测试值注册表，每个测试 VM 独立；未注册或类型不符 MUST 报错。接口替身通过真实类/假类实现同一 `interface` 完成。

- 依据：`builtins.rs` 的 `mock.*`、`Vm` 的 `mocks` 表、`examples/mock.wang`
- 约束：注册表只替换显式读取的 mock 值，不自动改写函数调用。
- 约束：自动 mock 生成需要闭包/函数值，仍为 `[planned]`。
- 约束：AOT 代码生成遇到 `mock.*` MUST 显式拒绝，不得静默生成不可用二进制。

#### 场景
- **Given** `mock.set("player", "Neko")`，**When** `mock.get("player")`，**Then** 输出 `Neko`；`mock.clear()` 后 `mock.has("player")` 为 `false`。
- **Given** `examples/mock.wang` 中的 `Greeter` 真实类/假类，**When** `wang test examples/mock.wang -j 2`，**Then** 3 passed。
