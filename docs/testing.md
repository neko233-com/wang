# Wang 测试运行器

## 只读测试清单

```powershell
wang test . --list --json
wang test tests/conformance codec_sha256_050 --group codec --list --json
wang test examples/tests.test.wang --list
```

`--list` 逐文件加载并做正式语义检查，然后复用 VM 的反射发现规则。不会实例化 VM、执行全局初始化、入口、钩子或测试。默认输出缩进 JSON，`--json` 改为单行。不同于仅枚举文件的 `--list-groups`，本命令可检查测试函数签名、过滤函数名、读取 `--profile` 并解释预期跳过；不验证实际运行或 native 支持。

- `wang-tests/1`：`ok` 为是否成功；`host` 是当前平台。成功时 `files` 为选中文件数，`total = runnable + skipped`，允许零用例。失败时退出非零，`diagnostics` 提供错误，不返回半份结果。
- `tests[]` 按文件发现顺序、函数名和模块号排序。`file` 是相对 PATH 的入口文件路径（单文件为文件名），`group` 是叶组，`function` 是函数名，`module` 只在当前文件的检查图内有效。不同测试文件中的同名函数不会合并。`platform` 为要求的宿主或 null；`skip_reason` 取 null、`platform`、`skip` 或 `ignore`，平台不匹配优先。普通有参、无函数体用例按运行器行为单列到 `excluded[]`（含 `reason`），不计入总数。
- 不能与 `--list-groups`、`--all`、`--native`、`--strict`、`-j`、`-q`、`-v` 共用。单独 `wang test --json` 或其他参数冲突由 CLI 解析器拒绝，不输出查询文档。回归：`cargo test -p wang-cli --test test_list`。

用 [Wang 测试清单对比工具](../tools/test-plan/README.md) 检查同一选区的两次发现结果：`wang run tools/test-plan -- --baseline before.json after.json`。即使总数未变，也会列出消失、跳过、平台不符或签名被排除的原有可运行项。仅比较清单，不执行用例。

## 执行与分组

系统专用的 `@test` 函数可附一个 `@platform("windows")`、`@platform("linux")` 或 `@platform("macos")`。匹配的是执行测试的宿主，不是编译目标。文件仍要通过检查；不匹配时 VM 报告 skipped，native 不生成测试入口。拼写错误、重复标注和 `--strict` 下零执行均返回非零。示例见 `crates/wang-core/stdlib/tests/ptr_call.test.wang`：只有调用 kernel32 的用例限于 Windows。

每个文件是一个叶组，目录是父组，每个无参 `@test fn` 是一条独立用例。例如在 `tests/conformance` 下，`codec` 包括 `codec/sha1` 和 `codec/sha256` 等子组；后者对应 `codec/sha256.test.wang`。不需要额外注册。父组按路径段匹配，`math` 不匹配 `math2`。

```powershell
wang test tests/conformance --list-groups
wang test tests/conformance --group codec --strict -q -j 8
wang test tests/conformance codec_sha256_050 --group codec/sha256 --strict
wang test . --group tests/conformance/math --native -v --strict -j 8
wang test . --strict -q -j 8
```

- 组名相对 PATH，不带 `.test.wang`；组内可再按函数名**子串**过滤。列组只发现文件，不运行钩子、编译或执行用例。未知组报错。目录遍历不跟随内部符号链接、Windows 重解析点或生成目录。显式单文件另行处理。
- `--strict` 拒绝零条可执行用例或任何原生 unsupported 文件。语法、构建、断言、子进程非零退出、结果缺失或重复始终失败。默认模式仍允许空集合和原生 unsupported；不要以默认退出码作为完整覆盖证明。VM 计入显式 skip；native 不生成这些入口。
- 多文件按文件并行，单文件 VM 按用例并行。工作线程上限为 256，默认 4。VM 复用只读编译结果，每例新建 VM。含 `Sys.OsSetCwd` 的程序独占工作目录，结束后恢复；其他文件、网络端口、时间、外部服务仍需自行隔离。并行不保证完成次序，正常结果按路径稳定输出。用 `-q` 抑制正常明细；用 `-v` 查看输出。
- 原生每个文件单独编译成一个测试程序，文件内串行，逐例重新初始化全局槽。临时目录按进程与序号排他创建，成功清理、运行失败保留并打印路径。不会按镜像名终止其他进程。单例超时、自动 fixture、标签表达式仍为 [planned]。
- 原生测试从每例全局初始化开始记录首次失败。同步调用链中的断言、Panic、除零或越界等受检失败会跳过后续操作，完成已初始化局部资源的清理，再执行同文件下一例；初始化失败时不进入用例正文。该机制不隔离系统崩溃、死循环或后台任务。

在已发现的多项目工作区中，`wang test --all` 的每个成员只发现自己的测试文件，不递归进入另一个成员。VM、native 与 `--list-groups` 共用该选集；组路径仍相对当前成员。若父成员未选中自有用例，`--all --strict` 会记录该成员失败，仍继续执行子成员。显式单文件、普通目录递归和只读 `--list --json` 不变。

### Windows x64 原生测试文件的进程归属

```pwsh
wang test . --group tests/conformance/math --native --strict --native-timeout-ms 30000 -j 2
```

每个原生测试文件在独立的 Windows Job 中运行，连同它创建的子进程一起回收。需要 Windows 支持在创建进程时指定 Job，且外层宿主允许嵌套；不满足时明确报告文件错误，不会退回无监管执行。不要用原生测试启动需要在测试结束后继续运行的服务。

Windows x64 原生测试**默认每个文件生成的程序最多执行 60 秒**，从恢复主线程开始。所有用例共用这一上限，不包括排队、编译和项目钩子，输出不会续期。用正整数 `--native-timeout-ms` 覆盖；该参数不能与 `--list` 或 `--list-groups` 组合。单个原生程序的 stdout、stderr 各保留最多 1 MiB，超过任一上限立即将文件判为基础设施错误，再有界回收其 Job。VM、其它平台和运行单独生成的程序不受影响。

超时、输出超限、程序退出后仍有子进程、输出捕获不完整或退出码与结果不符时，该文件整体报错，命令退出非零。保留有界输出前缀及其中的原始诊断，不把片段计为用例成功或失败；其余文件继续执行。需要排查时查看诊断中的失败产物目录。上限针对单个原生测试文件，不是整个测试组的输出总额；进程回收也不代表程序内部异步任务均已正常收尾。

## 内置包与 Rust 回归（2026-12-13，Windows x64）

`crates/wang-core/stdlib/tests` 下有 37 个文件、4,023 条用例（119 条手写，3,904 条生成）。包括十个内置包与同目录的语言原语回归，不代表 4,023 种 API。文件名和同名子目录属于同一包组，例如 `--group cron` 同时运行 `cron.test.wang` 和 `cron/*.test.wang`。生成测试标记为 `linguist-generated`，不计作独立项目采用证据。

| 生成组 | 用例 | 对照方式 |
|---|---:|---|
| cli | 768 | ANSI 去色、中文填充、进度上下界 |
| cron | 768 | 时区、日期与星期的或关系、步长与下一分钟 |
| datetime | 512 | .NET 日期和时区、负时间戳、时长取整 |
| server | 768 | 小端字节序、帧长与边界整数 |
| sync | 512 | CAS 成败、原子加减返回值与最终值 |
| stopwatch | 256 | 四种操作的全部四步序列，逐步验证运行状态 |
| fs | 256 | 路径深度、回退层数、点段消解与幂等性 |
| io | 64 | 8 个偏移与 8 个读取上限，含 EOF 和 0 |

`os` 单独使用手写断言验证参数快照、工作目录及单调时钟，不把依赖机器状态的结果写死。流式文件测试只构造一次 64 KiB 数据块，仍实际写入并按块比对 8 MiB，另查负值、零及超过 1 MiB 的读取请求。更新向量时运行下列生成命令并去掉 `-Check`；不要手改生成文件。

```powershell
pwsh -NoProfile -File scripts/generate-builtin-tests.ps1 -Check
wang task test-builtin
wang test crates/wang-core/stdlib/tests --group fs/segments --strict -j 8
wang test crates/wang-core/stdlib/tests --native --strict -q -j 8
cargo test -p wang-core --test format_matrix --test lex_contracts --test package_contracts
```

Rust 三组共 363 条测试：244 条格式化（28 组语法 × 8 种布局、4 条定向回归、16 条非法输入），69 条 UTF-8 词法范围与 JSON 诊断，50 条内置包契约（10 包 × 直接导入、别名、归档运行、禁用策略、未知成员）。格式化检查在输入与输出都解析，核对预期文本，再执行一次验证幂等。CI 对这三个测试文件和格式化器本身强制 rustfmt；全仓 Rust 格式检查仍仅提示。

## 51,968 条跨后端回归

14 个父组、83 个叶组。原有 43 × 256 条，新增 40 × 1,024 条。每个向量有独立的 `@test fn`、失败位置和预期结果。不是 51,968 种语言特性，也不是覆盖率百分比。生成器用 .NET 和独立公式求值，拒绝同组相同测试体；验证器拒绝重名、缺例、多例、错组或过期文件。生成代码标记为 linguist-generated，不用作独立采用证据。

自举编译器复用同一目录，不另维护一份语料。Windows VS 开发者 pwsh 运行 `pwsh -NoProfile -File selfhost/gates/compile.ps1 -WangBin ./target/debug/wang.exe -Conformance`；Kiri 使用 `pwsh -NoProfile -File scripts/verify-hosted-linux.ps1 -Full -Conformance`。对每个文件检查生成入口对应的测试标识和目标唯一性、种子与第三代的 C 字节，再链接运行第三代结果与宿主核对。与下文宿主 VM、native 验证共享向量，不能重复累计为更多用例。见[自举说明](selfhost-compiler.md)。

| 新增组 | 场景 | 例数 |
|---|---|---:|
| grid | 全组合符号、短路保护零除、宽整数、交换和舍入 | 8,192 |
| loops | 嵌套、break/continue、欧几里得算法及零输入 | 4,096 |
| structures | 键相等/不同、别名、队列和栈 | 5,120 |
| buffers | 二进制、UTF-8、切片复制及视图写穿 | 6,144 |
| ordered | 字面点号键、嵌套、重复键、删除、覆盖与 Unicode 代理对 | 6,144 |
| patterns | 重叠替换、搜索、空白、SHA-256 填充边界与 Base64 | 5,120 |
| calendar、schedule | 世纪闰年、负时间戳、跨日、ISO 星期、工作日和步长 | 6,144 |

用例名末尾两段是 32 × 32 输入网格的下标（部分用作长度、日期或偏移量）。例如 `wang test tests/conformance loops_euclid_00_31 --group loops/euclid --strict` 单独重跑零与 31 的最大公约数。修改生成器后运行 `pwsh -NoProfile -File scripts/generate-conformance.ps1` 更新语料，不要手改生成文件。

```powershell
pwsh -NoProfile -File ./scripts/generate-conformance.ps1 -Check
# Windows x64：源码检出后先构建运行时对象，再编译 CLI。
pwsh -NoProfile -File ./scripts/build-aot-runtime.ps1
cargo build --locked -p wang-cli --release
pwsh -NoProfile -File ./scripts/verify-conformance.ps1 -Wang ./target/release/wang.exe -Repeat 3
```

非 Windows 或只验 VM 时传 `-VmOnly` 并指定本机 CLI 路径。比较 `-j 1` 和 `-j 8`，计时包括启动、编译、运行和收集明细，不含生成及事后核对。重复次数不累计为覆盖。开发时可使用 `wang task conformance` 或 `wang task conformance-native`；`wang task test` 跑 Rust 和全仓 VM，`wang task test-native` 跑严格原生套件。

### Windows x64 本机实测

Release CLI、51,968 条、每种模式 3 遍中位数（毫秒），逐例核验身份和所属组：

| 后端 | 串行 | 8 线程 | 加速 |
|---|---:|---:|---:|
| VM | 3,133 | 802 | 3.91× |
| Cranelift（含编译链接） | 22,713 | 7,635 | 2.97× |

这不是全仓耗时或跨机器性能承诺。并行回归曾暴露进程工作目录竞争，现有 CLI 测试覆盖用例不自行恢复目录的情况。CI 在三系统运行 VM 向量，Windows 另验 native；配置已接入，远端 CI 尚待实跑。

## 目录格式检查

`wang format . --check` 同样不跟随目录内的链接。仅格式化遍历读取各目录自身的 `.wangformatignore`，逐行精确列出本级文件名或目录名，不是 glob，不影响测试发现。故意非法的解析器输入可以在此标记；直接传入该文件仍报告错误。
