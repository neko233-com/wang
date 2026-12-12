# Wang 1.0.0 稳定性执行计划

> **语言和工具链版本：1.0.0。稳定性验收：[partial]，当前不可签收。** 2026-12-12，Windows x64。先解决会崩溃、算错、丢状态或漏测的问题，再扩大语言能力。版本号不代表已发布。
>
> [逐项缺口与验收（43 项规格）](docs/roadmap.md) · [语言参考](docs/language-reference.md) · [后端差异记录](docs/parity.md) · [2.0 研究方向](PLAN-2.0.md) · [贡献与发布规则](AGENTS.md)

## 0. 版本和稳定承诺

- **唯一版本源**：[Cargo.toml](Cargo.toml) 的 `[workspace.package].version`。六个 crate 均为 `1.0.0`；`wang version` 与 `wang --version` 都应输出 `wang 1.0.0`。不另设会漂移的 VERSION 文件。历史 `v0.1.0` 标签保留，不重打。
- 项目 `wang.toml` 的包版本、库 tag、`@version` 元数据都不是语言版本；`.wanglib` ABI 2、host ABI 1 和 embed ABI 1 分别校验。**同一个语言版本不自动保证二进制兼容**。项目声明最低语言版本及旧工具链拒绝策略为 [planned]，当前不添加虚构配置。
- **1.0.x** 只修复偏离已公布契约的缺陷、稳定性和安全问题；**1.x 次版本**可加向后兼容能力，不更改已有有效程序的含义；破坏语法、类型、公共 API 或可观测语义必须提案、迁移指南和下一个主版本。禁止恢复逗号字段、短类型名等旧兼容分支。
- 稳定范围按**能力 × 后端 × 目标平台**记录。解释器是执行语义基准；基准与规格冲突时先裁决并补规格、文档和正反例，不把缺陷抄到其他后端。实验能力可明确拒绝；已承诺能力不能降级、静默返回默认值或用 VM 冒充 native。

## 1. 决策和优先级

| 优先级 | 判定 | 处理 |
|---|---|---|
| P0 | 崩溃、死锁、错误结果、数据损坏、越权、热更失败破坏旧状态、测试漏跑仍判通过 | 暂停新语法、新库和发布；先留最小复现，再修复并回归 |
| P1 | 稳定范围内的覆盖、兼容、性能、工具链、交付或证据缺口 | 未关闭不得签收 1.0.0；缺环境也不是通过 |
| P2 | 未承诺的语言扩展、实验宿主、优化与研究 | 单独提案；不阻塞 1.0.0，不写为已支持 |

**现在先做**：恢复可重建环境 → 修格式遍历和漏测判定 → 补齐原生缺口 → 跨后端差分与长稳 → 六目标和回滚演练。不能通过删除测试、降低分母、扩大跳过名单或把既有承诺改成实验项来过关。

## 2. 当前真实基线

2026-12-12 工作区基于 `2993846`，含未提交改动。以下是**既有 debug CLI** 的本机结果，不是从该提交干净重建的结论。原始日志在本机 `build/stability-1.0.0-audit-3f87ff/`（忽略目录），复跑见 §7。程序 SHA-256：`6553C3FF49C1BA67B1E06A9D1A856E8AF814518E42394D417A7C2016ABFE476B`。

| 检查 | 结果 | 解释 |
|---|---|---|
| Cargo metadata、两种 CLI 版本命令 | 6/6 crate 和 CLI 一致 | 版本已确认；未创建 tag |
| OpenSpec 严格校验 | 本计划通过，全仓 49/50 | 在途 `integrate-editor-formatting` 的 R3 增量遗漏原有场景，需由该变更恢复后复验 |
| `cargo check --workspace --locked`、`cargo test --workspace --locked` | 均退出 101 | MSVC 环境下 `ring` 编译报 C1083，找不到 `stddef.h`；未进入 Rust 测试，不能报 0 失败 |
| `wang test examples -j 8` | 22 通过、1 跳过、0 失败 | 已含在下一行，不重复相加 |
| `wang test . -j 8` | 34 文件，161 通过、1 跳过、0 失败 | 跳过的是 `examples/tests.test.wang::test_skipped`（显式 `@skip`） |
| `wang test . --native -j 8` | 34 文件，101 通过、0 失败、**10 文件 unsupported**，退出 0 | 10 个文件对应 60 个解释器通过用例和 1 个显式跳过；不是 10 个失败用例 |
| `wang format . --check` | 进程栈溢出，退出 `-1073741571` | 分目录可完成，详见 F01；不要对根目录运行写入式格式化 |
| C++、跨平台、长稳、安装、外部库全量 | 本轮未验收 | [先前记录](openspec/changes/reduce-call-allocations/tasks.md)有 C++ 样例通过，也有外部库阻塞；不能与此次结果拼成全绿 |

旧计划的 24 文件、旧报告的 38 文件及历史 AV 都不是当前验收结论。外部库检出、未跟踪测试和构建版本会改变分母。每次保留文件清单、用例名、跳过原因、二进制摘要和工作区状态。

## 3. 第一批修复单（全部 P0）

- [ ] **F00 · 集成**：修复本机构建前提。确认 MSVC x64、Windows SDK/UCRT 头文件与库路径；干净检出可重建内嵌运行时对象、debug/release CLI，Rust 检查与测试通过。比较新旧 CLI 后再更新 §2。
- [ ] **F01 · 集成 / W5**：`main.rs::collect_wang_files` 按目录递归，未见祖先环保护；现场有 `.wang-tmp/symlink-*/escape.link → ..`，是根目录栈溢出的**待证实原因**。用独立临时目录做有环/无环对照；统一遍历边界，拒绝跟随越界链接，跳过临时产物。保留直接检查非法文件的非零诊断，禁止篡改负例或独立库。单独处理 `selfhost/cases/case10_meta_interp/input.wang`、`tests/golden-bootstrap/cases/parse-error/input.wang` 的夹具范围，以及 `benchmarks/projects/{m1,m10,m50}/main.wang` 和 `stdlib/{io,os,sync}.wang` 六处格式差异。退出：根检查不过栈、不改文件，合规目录二次格式化零差异。
- [ ] **F02 · W2**：`native_test.rs::run` 仅在 failed 非零时返回失败，解析失败也可能归入 unsupported；`_jobs` 当前未用于并行。保留 CLI 统计契约，另建严格验收检查：拒绝缺摘要、0 发现、解析失败、异常退出、超时、unsupported 或用例集合差异。验证过滤确实只跑命中用例，明确串行边界。按运行实例隔离临时目录和子进程，替换按镜像名清理，回归同名文件并行不互杀。
- [ ] **F03 · 集成 / W2**：将 [parity](docs/parity.md) 的探针从仅本地 `build/` 提升为可版本化的最小正反例。复测 `PARITY-P0-1/2`（间接 extern、Join）、P0-3/4（全局、数组、泛型、谓词、反射）及 P1-5（Reader/Writer 历史 AV）；保留原编号及已修证据。任何新崩溃先于功能扩充。

## 4. Cranelift 原生补齐队列（W2 牵头，P0）

以下为**本轮首次拒绝点**。文件默认位于 `crates/wang-core/stdlib/tests/`，后缀 `.test.wang`。每项先跑单文件，再跑整套；解决第一个拒绝可能暴露第二个，不能按错误行数估算完工。

| 编号 / 协作 | 文件 | VM 已通过数 | 首个拒绝 → 必须验证 |
|---|---|---:|---|
| N01 / W1 | bytes、net、server、`examples/tests.test.wang` | 8+3+2+17 | `byte[]` → 零填充、读写越界、切片复制与视图共享、含零字节的文件及回环收发 |
| N02 / W4 | global | 2 | 可变 `var` 全局槽 → 只初始化一次，跨调用计数、容器别名、模块隔离与热更状态 |
| N03 / W5 | io | 10 | `Sys.FsSeek` → 句柄定位、EOF、关闭后操作、非法偏移及读写权限 |
| N04 / W1 | json_order | 3 | `Json.Order.Parse` → 插入、更新、嵌套、序列化顺序与错误输入 |
| N05 / W1 | ownership、ownership_arc | 4+2 | `arena`、`arc<int64>` → 释放顺序、失效弱引用、跨线程生存期和复用 |
| N06 / W1 | sync | 9 | `Sys.SyncBarrierNew` → 多轮屏障、超时、互斥、读写锁、Once、信号量、原子与等待组 |

**顺序**：N01 涉及 30 个通过用例，先打通字节表示，再验 N03 和网络；N02 是热更前提，N05 的生命周期约定先于 N06 并发压测。每项同时检查 `build-bin --backend native` 默认插件开关两种路径；禁止用 `auto` 的回退结果验收。

## 5. 里程碑和依赖

| 阶段 | 交付物 | 退出条件 |
|---|---|---|
| M0 可信基线 | F00–F02、§2 同构建复测、固定测试与库清单 | 可重复构建；故意漏跑一个文件会使严格检查失败；格式检查不崩溃 |
| M1 正确性 | F03、N01–N06、路线图全部 P0 | 稳定用例逐项相等，0 unsupported，0 非预期跳过；正例和拒绝反例均锁定 |
| M2 长稳与恢复 | W1/W4/W5 故障注入、压力与回滚记录 | §9 达标；不可恢复故障和状态错乱为零 |
| M3 交付候选 | W3/W6 六目标、库、宿主、文档与安装证据 | P1 关闭，§10 全部满足；只提交验收报告，不自动发布 |
| 1.0.x / 1.x / 2.0 | 已发布后修复 / 向后兼容扩展 / 破坏性演进 | 按 §0 与[路线图](docs/roadmap.md)独立评审，不按日期强行升级 |

## 6. 文件所有权

一个文件一个负责人；同一文件不同段也要排队。集成负责人管理 `Cargo.toml`、`Cargo.lock`、CLI、计划、构建脚本以及 `ast.rs`、`parser.rs`、`checker.rs`、`builtins.rs`、`manifest.rs` 公共契约。下表是六个工作域，不代表已启动并行任务。

| 工作域 | 负责范围 | 交付 |
|---|---|---|
| W1 内存与性能 | `crates/wang-aot/src/runtime*.c`、字符串、分配与基准 | 生命周期、峰值和长稳证据，向 W2 提交表示约定 |
| W2 语言与后端 | `wang-aot/src/lib.rs`、`native_test.rs`、`codegen.rs`、`wang2cpp_runtime.hpp` | 前端契约提案、原生实现、三端差分 |
| W3 链接与平台 | `linker/`、预编译对象与目标构建 | PE、ELF、Mach-O 和干净 PATH 证据 |
| W4 热更 | `loader.rs`、`wanglib.rs`、`interp.rs` 热更段、[热更规格](openspec/specs/hot-reload-modules/spec.md)、[说明](docs/hot-reload.md) | 宿主、状态迁移、并发切换、失败回滚 |
| W5 工程与宿主 | 工作区、模块策略、FS/OS、embed、遍历与隔离 | 负例、能力边界和多实例证据 |
| W6 生态与分发 | 官方库清单、观测、安装器、站点、编辑器 | 逐库兼容记录、故障定位与发布演练；独立库另行授权 |

## 7. 可复跑门禁

仓库根目录，pwsh 7。分组执行，记录每条命令的退出码，不以最后一条成功覆盖前一条失败。先在隔离检出按 [AOT 说明](docs/aot-cranelift.md)核对预编译对象；不要覆盖他人未提交的资产。

```powershell
git status --short
git rev-parse HEAD
# 本机 Windows x64：在已加载 MSVC + SDK 的 pwsh 会话内指定工具链，不更改全局默认
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-msvc'
openspec validate --all --strict --no-interactive
cargo check --workspace --locked
cargo test --workspace --locked
cargo build -p wang-cli --locked
cargo build -p wang-cli --release --locked
$wang = '.\target\debug\wang.exe'
$meta = cargo metadata --no-deps --format-version 1 --locked | ConvertFrom-Json
if ($LASTEXITCODE -ne 0 -or !$meta) { throw '读取 workspace 版本失败' }
$version = ($meta.packages | Where-Object name -eq 'wang-cli').version
if (!$version -or (& $wang version) -cne "wang $version" -or (& $wang --version) -cne "wang $version") { throw '版本不一致' }
Get-FileHash $wang
& $wang test examples -j 8
& $wang test . -j 1
& $wang test . -j 8
& $wang run examples\async.wang
```

现有 native 命令可能返回假绿。以下为**立即可用的最低拦截**，不是 F02 的逐用例检查。先确认没有同名测试进程，避免并发运行多份原生测试。

```powershell
$native = & $wang test . --native -j 8
$rc = $LASTEXITCODE
$native
if ($rc -ne 0 -or @($native)[-1] -notmatch '^native: [1-9]\d* passed, 0 failed, 0 unsupported, [1-9]\d* file\(s\)$') {
    throw '原生套件未完整通过'
}
```

专项复核（F01 修复后再在全仓执行格式检查；外部库需按清单准备独立检出）：

```powershell
& $wang format . --check
& $wang task test-builtin
& $wang task test-libraries
& $wang task aot-libraries
pwsh -NoProfile -File ./scripts/verify-aot.ps1 -Wang ./target/debug/wang.exe
pwsh -NoProfile -File ./tests/hotswap-smoke.ps1
pwsh -NoProfile -File ./tests/hotswap-concurrent.ps1
pwsh -NoProfile -File ./tests/hotswap-server.ps1
cargo test -p wang-embed
pwsh -NoProfile -File ./benchmarks/run.ps1 -SkipInterpreter
```

`verify-aot.ps1` 比较的是 **wang2cpp**，不是 Cranelift。后者需显式 `build-bin --backend native` 构建和运行，不可仅验文件存在。以下 §8、§9 是**验收目标**，尚无一键全量执行器。

## 8. 正确性和兼容性门禁 [planned]

- [ ] **G1 同一语料**：生成相对路径 + 测试函数名清单；解释器串行/并行、native、C++ 对稳定范围逐项比对。每项有正例、边界、非法输入；新增或删除用例必须解释。未支持特性专跑拒绝用例，不混入正常通过数。
- [ ] **G2 可观测行为**：至少 hello、class、tour、gc、interface、coroutine、logging，加跨模块、库包与错误样例。比较退出码、stdout 原始字节、stderr 诊断、文件内容、全局/热更状态；仅日志去 ISO 时间戳，并发核对每 worker 顺序和事件多重集。随机数固定种子或验范围及形状。
- [ ] **G3 错误路径**：非法 UTF-8、深嵌套、超大字面量、零除、溢出、越界、循环导入、损坏归档、资源耗尽均有可定位错误，不得出现宿主 panic、AV、挂死或伪造成功。主动调用 Wang Panic 与宿主崩溃分开统计。
- [ ] **G4 真实升级**：固定前一稳定工具链可运行的同主版本项目、标准库 API、CLI 文本/JSON、锁文件与包格式样本。首个 1.0 基线用已评审黄金样本；后续版本用旧产物和新构建双向验证允许的组合。不兼容 ABI 在装载前拒绝并保留旧服务。

## 9. 长稳、故障和性能门禁 [planned]

以下数值是拟定的最低验收线，不是已跑成绩。固定硬件、构建、负载、随机种子和采样间隔，报告中注明工具版本及原始数据位置。

| 验收 | 负载与通过线 |
|---|---|
| 解析与装载鲁棒性 | lexer/parser/checker/formatter、JSON、归档读取各 ≥10 万个生成或变异输入；单输入限时与内存上限随语料记录。0 非预期崩溃、超时或越界；失败样本缩减后入库 |
| 并发与隔离 | 单/多 worker、取消、超时、关通道、并发 FS 授权各 100 轮；无丢事件、死锁、串权限、遗留线程/句柄；不接受失败后重试变绿 |
| 热更与恢复 | 重放既有并发场景；固定负载下 ≥1,000 次 v1→v2/失败回滚，注入坏包、签名或 ABI 不符、字段冲突、活跃帧；0 丢请求、重复提交、脏读或错误迁移，旧帧可完成 |
| 服务长跑 | 解释器及承诺的原生宿主分别跑 TCP/JSON/热更服务 72 小时；固定并发与请求率，预热 1 小时后逐分钟采样；末小时 RSS 中位数 ≤ 首个稳态小时的 110%，无持续增长，静置后活动句柄和线程回基线，0 崩溃或错误响应 |
| 性能与资源 | 同机同构建预热后 ≥5 轮中位数；解释器 tour 相比冻结基线耗时回退 ≤20%。release 字符串 100 万/200 万/500 万次均无 AV，峰值 RSS ≤ 同负载 Go 的 2 倍、耗时 ≤3 倍；单独检查临时串、闭环引用与模块卸载 |
| 工程回归 | 纯 Wang 服务与 BlackEngine 代表工程重放固定输入，逐帧状态或结果摘要一致；记录构建耗时、吞吐、p95/p99、峰值及二进制大小。离屏通过不代表窗口、移动端或全部 GPU 可用 |

## 10. 发布签收清单

- [ ] G1–G4、§9 和[路线图](docs/roadmap.md) P0/P1 均有**同一候选**证据，干净环境连续 3 次完整回归无偶发失败；OpenSpec、Rust 和 Wang 全量门禁通过，无未裁决的语义冲突。
- [ ] 六目标分别验证 **CLI 分发** 与 **Wang 原生输出**，不可互相替代。Windows MSVC、Linux musl、macOS 各 x64/ARM64；Linux 用 `file` 确认静态。干净 PATH 下 `build-bin --backend native --no-plugins` 不依赖外部编译器，目标机真实运行；Windows 再测插件默认开启。验证分发规格的体积约束。
- [ ] server/app/lib、VM 自包含包、插件升级、工作区、模块裁切、嵌入多实例、官方库清单逐项签收。Wasm 仍为 [experimental]，不作日常主线门禁；更改资产或发布前按仓库规则跑 Node 冒烟。
- [ ] 保留生态和开发体验目标：≥27 库逐项核验，OTel 到 collector 实收，模块禁用覆盖检查、编辑器提示、产物和运行时。记录固定工程冷/热检查延迟，增量检查 p95 ≤1 秒；不能以仅实现语法高亮代替模块过滤。
- [ ] 两份 README、规格、站点、安装示例、CHANGELOG、CLI、候选 tag 和资产版本一致。两种 MSI + 四个 tar.gz、SHA256SUMS、安装脚本三平台实装、列举/切换/回滚、校验失败不切换及站点测试都有证据。草稿生成和正式发布分别遵守授权与人工核对流程，禁止覆盖历史资产。

## 11. 如何关闭一项

记录 `ID → 规格/场景 → 平台与工具链 → commit + 工作区差异 + CLI 摘要 → 命令/种子 → 预期与实际 → 退出码和原始日志 → 回归用例 → 复核人`。缺证据保留未勾选。失败先保留现场、缩减复现并标明阻塞范围；超过两小时列明已排除因素和所需环境。修复走独立 OpenSpec 变更，按影响重跑，再做全量复验。未经授权不提交、推送、打标签或发布。
