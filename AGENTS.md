# AGENTS.md — Wang 项目贡献规则

本文件面向后续 AI 与人类贡献者。改动前先读，遵守可执行命令与边界。事实口径以仓库内规格与实机验证为准；不确定的能力标 `[planned]`，不得写成已可用。

## 长期架构决策：Rust 写语言，Wang 写库与 App（2026-12-13）

**所有 Agent 开工先读 [实现语言与自托管路线](docs/implementation-policy.md)，再读 [主线计划](PLAN.md)。** 旧计划、阶段任务或历史对话中的“完全自举”不得覆盖以下定义：

- **Rust 写 Wang 语言，Wang 写上层生态。** 正式编译器和解释器继续用 Rust；代码生成、平台抽象、内存分配、栈和跨平台调用可长期保留 Rust。系统调用、硬件接口与平台胶合可用成熟原生语言。Linux 使用 Rust 静态 **musl** 目标，不用 glibc 替代；Windows 仍用 MSVC，macOS 仍用 Darwin。
- **内置标准库必须用 Wang 源码实现**，不是“优先”。官方二方库和后续工具主体也用 Wang。仅无法在 Wang 表达的能力下沉为最小宿主原语；不许整库放进 Rust/C/C++ 再套 Wang 转发层。既有宿主实现如实登记，逐项迁移非原语逻辑。模块必须能按需启用与裁剪。
- **项目术语：“自托管”＝Wang 自己写自己的库和 App。** 旧说法“自举”“完全自举”默认同义。包括内置标准库、官方二方库、测试框架和工具的上层实现。除非用户明确要求“编译器自托管”或重写编译器，否则不启动迁移。JIT 等底层组件可保留原生实现。
- **业务优先**：先让实际应用能直接使用 Wang 库完成业务。优先清晰语法、短开发路径、按需启用与裁剪。遇到底座缺口，在正式 Rust 工具链补最小能力。`selfhost/` 只保留专项回归，不阻塞业务主线。
- **后端决策（2026-12-14）**：解释器是语义基准，**wang2cpp 和 Cranelift 都是正式维护、必须正常工作的后端**。新增或修改语言、标准库、工具链和运行时能力时两端同步实现、分别对照，不能用 VM 回退或另一后端通过代替。最终集中验收必须包含 C++17 导出、编译、链接、运行、插件和 BlackEngine 真实消费。移动 VM 热更是互补能力，不替代 C++ 打包。
- **不要删除或重定向 `build-cpp --emit-cpp`**：同级 BlackEngine 的 Android 游戏 APK、iOS、Windows、Web 与部分重载脚本仍依赖生成的 C++。移动 VM 方案不是已完成迁移。Wang Playground APK 则用 WebView + Wasm。详见[调用方清单](docs/aot.md#consumers)。

## Shell 规范（2026-12-11）

- 所有命令、脚本、文档一律使用 **pwsh（PowerShell 7）**，不使用 Windows PowerShell 5.1 的 `powershell.exe`。
- 本机已实测 `pwsh 7.7.1`；缺失时安装：`winget install --id Microsoft.PowerShell --source winget`。
- 调用脚本统一用 `pwsh -NoProfile -File ./path/script.ps1`；内联命令用 `pwsh -NoProfile -Command "..."`。

## 内网机器与 SSH 登录规范

- 本项目中用户指定的 `192.168.0.0/16`、`10.0.0.0/8`、`172.16.0.0/12` 及用户明确标注的其他内网主机（含 `wang-mac`）按内网环境处理。仅连接本次任务明确授权的目标。
- **必须保留账号密码登录**。优先使用 SSH 自带的交互式密码提示，允许用户直接输入密码；已有公钥作为后备，禁止擅自改成仅密钥登录。密码不写入仓库、命令行、配置、环境变量或日志。工具不能交互时，由用户在自己的终端输入。
- **默认只连接，不改 SSH。** 未经用户针对具体主机和变更项明确授权，不得改动客户端或服务端 SSH 配置、账号、端口、认证策略、密钥、`authorized_keys`、`known_hosts`、文件权限或 SSH 服务状态。不得以调试、自动化或加固为由顺带修改。若目标不支持密码登录，只报告现状，不自行开启或关闭任何认证方式。
- 沿用已核验的主机身份。认证成功后，远端命令缺失、PATH、编译及 Docker 错误分别排查，不把它们误判为登录失败，不反复尝试密码。内网测试目录与清理规则见下文「日常跨平台冒烟」。

## 开工前必读顺序

1. `README.md` — 项目定位、特性矩阵、CLI 与目录结构
2. `openspec/project.md` — 项目范围、约束与非目标
3. `openspec/specs/<capability>/spec.md` — 所改能力的规格
4. `docs/language-reference.md` — 语法与类型参考
5. `docs/libraries.md` — 内置官方包与外部官方库清单、依赖写法与边界
6. `PLAN-2.0.md` — 2.0 未来规划（BlackEngine、无 GC、裁切、DLL import、Go 对等加密）；只作方向，不覆盖 1.0 交付优先级

改动某能力前，先读完对应 spec；spec 缺失或与源码冲突时，先补 spec 再写代码。

## 开发流程：OpenSpec

- 规格入口 `openspec/project.md`；基线 `openspec/specs/<capability>/spec.md`；变更 `openspec/changes/<id>/`；归档 `openspec/changes/archive/`。
- `openspec new change <id>` → `openspec status --change <id>` → `openspec instructions <artifact> --change <id>` 。先写变更范围、设计、需求增量与任务；并行时明确文件归属及依赖。
- 实施后执行 `openspec validate --all --strict` 和仓库质量门禁；证据齐全、评审通过后才 `openspec archive <id>`。
- 这是开发流程，不是语言或运行时依赖。Cargo、Wang CLI、CI 和发布脚本不调用规格工具。
- `wang new <dir>` / `wang init [dir]` 可选 `--lib` 或 `--template default|plugin|extension`。`plugin` 是运行时热更模板，`extension` 为[Wang 语言扩展包](docs/language-extensions.md)（已写待验）。

## 改动纪律

- 任何语法 / 语义改动必须三处同步：`openspec/specs/` 规格、`docs/` 文档、测试用例。只改源码不改文档，不予合入。
- **语言风格基线**：类型名用 Go 风格全称（`int` / `int64` / `byte` / `float64`），短名 `i64` / `f64` 仅为旧代码兼容；class 字段以 `;` 结束，逗号仅兼容旧代码；`if` / `while` 条件写括号；代码格式化命令是 `wang format`，禁止写 `fmt` 或新增 `fmt` 子命令。
- **解释器语义是基准**：`crates/wang-core/src/interp.rs` 的行为定义语言语义；Cranelift 与 wang2cpp 原生产物必须与解释器对齐。
- **AOT 验收标准**：同一 `.wang` 在解释器与 AOT 产物下 stdout 逐字节一致——退出码、`io` 输出、全局状态（含 hot var 重载后的值）逐项比对；任一不一致即验收失败。含时间戳的日志输出（如 `examples/logging.wang`）按去掉 ISO 时间戳后的文本比对。并发示例（如 `examples/coroutine.wang`）允许线程交错顺序不同，按“每个 worker 的事件序列 + 全部事件集合”比对。
- AOT 现状（截至 2026-12-10 构建实测；`wang test . --native` 228 passed / 0 failed / 38 files，与解释器套件同数）：hello / class / coroutine / tour / gc / interface / logging 七类示例 native 构建并运行通过；`wang test . --native` 覆盖 `*.test.wang`，`stdlib/tests` 全绿。Cranelift 自研 PE 链接器路径已支持：`task.spawn`（Cranelift 直出 thunk + `CreateThread`，堆分配加临界区，多线程安全）、`net.tcp_connect/tcp_send/tcp_recv/tcp_send_hex/tcp_recv_hex/tcp_listen/tcp_accept/net.close/net.set_timeout/net.local_addr/net.peer_addr/udp_bind/udp_send/udp_recv`（winsock2 + `getaddrinfo`，本机回环实测 echo 通过）、`channel.*` 有界队列、`task.cancel`/`token.cancel`（取消在 sleep/通道阻塞点协作返回并释放所有权句柄）。`wss://` / TLS 必须显式报错，不得静默成功；`ws.*` 目前仍只在 wang2cpp 路径可用，自研链接器路径调用会显式报未实现。`uuid.*` / `crypto.*` / `compress.*` 已内置（compress 为 stored DEFLATE 往返）；`http.get` / `http.post` 与 `http.serve` 支持 `http://`；`https://` 在代码生成阶段显式拒绝，错误文本必须含 `not available in the AOT backend yet`。
- **PE 链接器铁律**：镜像基址固定 `0x400000` 且 `RELOCS_STRIPPED`；`__ImageBase` 必须解析为 RVA 0（不是 runtime.c 里那个 C 变量），否则 MSVC 的 RVA 相对寻址会算错基址；导入目录里 DLL 名必须整体排在描述符数组之前（加载器按 20 字节步长遍历，交错会漏解析第二个 DLL）。
- 新增底层原语前先在 `docs/stdlib.md` 登记 Wang 层无法表达的原因、签名、权限、行为与裁剪方式。可用 Wang 实现的能力走内置包，不新增宿主库命名空间绕开该规则。
- 报错文案是接口的一部分：改错误提示前检查是否被测试或文档引用。

## 编辑器插件长期维护（2026-12-12）

- **Rider 优先**，IntelliJ IDEA 共用 JetBrains 插件；同时维护 VS Code 和独立的 [OpenIDEA](https://openidea.sh/en)（不是 Open VSX，不加载 IntelliJ ZIP）。入口见 `editors/README.md`、`openspec/specs/tooling-lsp/spec.md`、`docs/editor-plugins.md`。
- 改动 Wang 版本、词法、类型、语法、格式化器或 CLI 时，同步检查三套插件。唯一格式基准是 `wang format` / `wang_core::formatter`，不得分叉风格。工作区版本驱动打包；按文档运行插件测试与构建，优先复核最新稳定 Rider。
- 区分构建通过、宿主实测、市场上架和用户端更新。自动构建不代表已发布；未授权不签名、推送或上架。GitHub Linguist 收录单独评估，使用真实公开项目证据。
- 四个 Git 子模块固定在 `editors/{jetbrains,vscode,openidea,typescript}`。先推子仓库，再更新主仓 gitlink；与禁止子模块的 `libraries/` 无关。跳转、引用、重命名和 TypeScript 网页 API 共用 `crates/wang-core/src/editor.rs`。单文档不是跨项目 LSP；扩展重构必须验证同名遮蔽、插值、Unicode 偏移、冲突和撤销。

## 官方库与独立仓库

- 官方能力分两条通道：**Wang 编写的内置标准库**与**Wang 编写的独立官方二方库**。MySQL、Redis、Kafka 等服务适配属于后者。
- `datetime`、`cron` 等每个项目都需要的官方能力是**内置包**：源码在 `crates/wang-core/stdlib/<name>.wang`，注册在 `crates/wang-core/src/builtin_packages.rs`，经 `include_str!` 编译进二进制。`import <name>;` 不写 `wang.toml` 依赖，解释器 / native AOT / Wasm / `.wanglib` 必须同行为。
- 新增内置包必须同步：`builtin_packages.rs`、`crates/wang-core/stdlib/tests/<name>.test.wang`、`docs/stdlib.md`、`docs/<name>.md`、`examples/tests.test.wang` 至少一个用例，并跑解释器 + AOT 冒烟（wasm 冒烟自 2026-12-07 起为可选项，见下）。
- `libraries/` 下每个**外部库**是独立 Git 仓库，不是 submodule，也不是主仓库源码；`libraries/wang-datetime` 与 `libraries/wang-cron` 是冻结历史镜像，不再开发。
- 主仓库只跟踪 `libraries/README.md`、`libraries/libraries.json` 与 `scripts/sync-libraries.*`；`.gitignore` 用 `/libraries/*` 排除库内容。
- 每个外部库必须有自己的 `wang.toml`（`entry = "src/lib.wang"`）、`tests/`、README 与 `vMAJOR.MINOR.PATCH` tag。
- 外部库通过 `wang.toml` 的 `git + tag` 或 `path` 依赖被消费；禁止在生产代码里用兄弟目录相对路径 import。
- 新增外部库必须同步三处：`libraries/libraries.json`、`libraries/README.md`、`docs/libraries.md`。
- 纯 Wang 库的完成定义包含解释器与 AOT smoke；依赖解释器专用 builtin 的库必须标 `partial`，不得写成已支持。
- 修改 `wang2cpp_runtime.hpp` 的 AOT builtin 后，必须重建 CLI 并重跑受影响库的 AOT smoke。
- 禁止把外部库内容直接 commit 进主仓库；内置包源码必须留在 `crates/wang-core/stdlib/`。子库自己的 commit / push / tag 只在明确授权后执行。

## 文件所有权与并行开发

- 并行车道划分见 `PLAN.md`（W1–W6 工作域）；每车道独占自己负责的文件，车道之间不得互相改动对方文件。
- 以下为 **公共契约** 文件，任何车道改动都必须评估对其他车道的影响，并在提交说明中列出受影响车道：
  - `crates/wang-core/src/ast.rs`
  - `crates/wang-core/src/parser.rs`
  - `crates/wang-core/src/checker.rs`
  - `crates/wang-core/src/builtins.rs`
  - `crates/wang-core/src/manifest.rs`
- 禁止事项：
  - 不得跨车道修改对方独占文件；确需改动先协调归属车道。
  - 不得在公共契约上做不兼容改名 / 删字段而不更新全部引用。
  - Wang 测试用例文件必须命名为 `*.test.wang`，禁止再用 `tests.wang` / `test_*.wang` 之类的约定；测试发现由文件名后缀驱动。

## 质量门禁

**主线优先，语言零错误才进 main。** 日常开发基线为最新 `origin/main`。一个独立小功能用一个 `feat/<功能短名>` 和独立工作树；允许分阶段 commit、推送，未验证的快照标“已写待验”。不要把阶段提交直接推到 main，也不必等 A–H 全部结束才验证。无依赖改动并行，公共契约先协调，依赖先合。

- 每个小模块就绪后，按 [并行交付规则](docs/parallel-delivery.md) 向 `main` 提 PR。在 PR 记录实际命令、结果、审查结论及提交 SHA。不得用跳过 CI 的标记、强推、管理员绕过或批量合入其他 PR。
- 合入前在同一候选上跑通下面两项和 `cargo test --workspace --all-targets`、`openspec validate --all --strict`，从源码构建 CLI，运行 `wang format . --check`、`wang test . --strict`、Windows x64 的 `wang test . --native --strict` 和受影响的专项门禁。正式 AOT 与解释器分别比对；模块裁切按模块和能力域验收，不要求函数级清单。
- 语言编译或测试有错误、出现 unsupported、非预期跳过、门禁缺失或 PR 检查未通过，一律留在功能分支。修复后复验，不将历史成绩当作当前通过。
- 只对明确指定、已审查、语言门禁零错误且 GitHub CI 全绿的精确 SHA 使用 `scripts/integrate-features.ps1` 合并。基线或来源变化必须重新同步和验证。记录合并 SHA。合入不代表发布，不自动打 tag、签名或发布独立库。

主线合并前必须在仓库根目录跑通：

```powershell
cargo check --workspace
cargo test
```

- `cargo check --workspace` 必须通过。
- `cargo test` 必须通过。
- **官方库门禁**：改动 `crates/wang-core/stdlib/`、`builtin_packages.rs` 后跑 `wang task test-builtin`；改动 `libraries/` 或 AOT runtime 后跑 `wang task test-libraries`、`wang task native-libraries` 与 `wang task aot-libraries`。按完整目录清单报告缺失仓库；仅指定子集通过不得视为全量通过。单库命令见 `docs/libraries.md`。`wang-mysql` 的 wire client 未实现前不得声称 AOT 网络可用。
- **Wang 一致性测试已可用**：`wang test` 支持单文件与目录入参；目录会递归发现 `*.test.wang`（跳过 `target/`、`build*/`、`dist/`、`node_modules/`、`.git/`、`.worktrees/`）。改动语言语义后应跑：

  ```powershell
  .\target\debug\wang.exe test examples -j 8
  .\target\debug\wang.exe test . -j 8
  ```

  单文件模式仍兼容（`wang test examples\tests.test.wang -j 8`）。目录模式下测试名为 `<相对路径>::<函数名>`，末尾仍是一行 `result: N passed, M skipped, K failed, T total`。

- **原生 AOT 测试（`wang test --native`）**：用 Cranelift 原生二进制跑同一批 `*.test.wang`，不支持的构造显式报 `native: <file> unsupported: <原因>` 并计入 unsupported，不静默回退解释器。详细语义见 `docs/aot-cranelift.md`。

- **任务运行器已可用**：`wang task` 基础版落地，读根目录 `wang.tasks.toml`；可用 `wang task check`、`wang task build`、`wang task test` 代替手敲对应命令（`wang task test` 内含 Rust 测试 + Wang 一致性套件）。
- **多项目工作区已可用**：根目录 `wang.project.toml` 的 `[workspace] members = ["apps/*", "libs/foo"]`（支持单段 `*` 通配、相对路径）会递归发现嵌套 Wang 项目（每个含 `wang.toml`）；`wang check --all` / `wang build --all` / `wang test --all` 逐个成员执行，打印 `member <name> (<rel>) ... ok|failed` 与 `workspace: N member(s), X ok, Y failed`，任一失败退出码非 0。没有 `wang.project.toml` 时行为与单包完全一致。规格 `openspec/specs/task-runner/spec.md`，文档 `docs/project.md`。`run` / `pprof` / `analysis` / `build-bin` / `build-lib` 暂不支持 `--all`，不得写成已支持。
- **构建生命周期钩子已可用**：`wang.toml` 的 `[build] before/after/on_fail` 指向 `.wang` 文件，由解释器执行（不塞外部 shell 命令）；before 失败即中止并透传退出码，on_fail 失败不覆盖原始错误。挂载点：build（含 native）/ test / build-bin / build-lib，`check` 不挂钩子。
- **`wang new --template plugin`** 生成可运行插件工程（含 `wang.project.toml`、`wang.toml`、`src/`、`scripts/`、`tests/*.test.wang`），生成后 `wang run` 与 `wang test` 直接可用。
- **插件热更：字段级状态迁移已实现（2026-12-07 实测）**：`hot var` 标量与 class 实例按字段名递归迁移，v2 新增字段取类型零值或 `@default(...)`，删除字段打印 `[wang] hot-swap: dropped field <name>`，字段类型不兼容 MUST 拒绝装载并保持旧模块继续服务（回滚，不回退默认值）；替换期间进程不重启。仍为 `[planned]` 的边界：嵌套 struct 新字段零值为 `Void`、`@hot_migrate` 版本钩子、按单 module 增量替换、AOT 侧插件状态（宿主路径走 `build-cpp`）。规格 `openspec/specs/hot-reload-modules/spec.md`，文档 `docs/hot-reload.md`。

- **版本与兼容策略（1.0.0 起）**：不做历史兼容层。字段分隔符只认 `;`；类型名只认 Go 风格全称（`int` / `int64` / `float64` / `byte` / `string` / `bool`），`i32` / `i64` / `f64` 等短名一律报错；未来破坏性改动走主版本号跃迁，禁止偷偷加回兼容分支或双读逻辑。

- **`std.fs` / `std.os` 内置包**：`crates/wang-core/stdlib/fs.wang` / `os.wang`，底层原语在 `builtins.rs` 的 `sys.*`，注册在 `builtin_packages.rs`。所有路径先规范化再做沙箱 containment（剥 `\\?\`、防 `..` 逃逸、`lstat` 二次校验），capability token 分读/写/删除/遍历四权；越界返回 `SandboxViolation`，未授权返回 `PermissionDenied`。原子写必须同目录 temp + rename。`[partial]`：跨进程文件锁（当前仅进程内咨询锁）、locale（仅读环境变量）；`[planned]`：宿主 VFS（Web/Unity）。能力矩阵见 `docs/fs.md`。

- **`wang.project.toml [modules]`**：`allow` / `deny`（deny 优先）/ `profiles.<name>`，`--profile` 透传到 check/build/test/run/build-bin。被禁用模块的 `import`、builtin 调用、反射入口在 `check` 阶段以 `E_MODULE_DENIED`（带 code + span）拒绝，`--error-format json` 可机器读取；VM 装载再回查一次（`Vm::set_allowed_modules`）。AOT 侧代码剔除：`Build::prune_modules(&HashSet<String>)` 已接入 `build-bin --backend native`（含 `--prune=a,b` CLI 列表与 manifest `[modules].deny`，二者 union）；被裁模块的可达函数/初始化/全局数据不进产物，引用被裁符号在编译期硬失败。`[partial]`：运行时导入按调用绑定与[保留证据](docs/native-retention.md)已写待验，不等同于最终链接器已剔除未用运行时节；按 module 增量 AST 替换仍为 `[planned]`。

- **嵌入 ABI（Unity/宿主）**：`crates/wang-embed` 导出 `wang_embed_*`（Abi v1，9 个函数：init/shutdown/eval/load_bytecode/call/register_host_fn/hot_reload/set_error_cb/abi_version）。无全局可变状态、可多实例、`shutdown+init` 即 domain reload；`single_thread=true` 下线程池与阻塞 API 降级为协作调度并返回明确错误码。`[planned]`：容器/实例值跨边界、真 Unity WebGL 构建。ABI 表见 `docs/embedding.md`。

- **可观测性**：`wang pprof <file> --json` 输出 `wang-pprof/1`；profiler sink 需跨 worker 聚合（单 Vm 隔离会丢 worker 帧）。AOT 产物目前无插桩（`[blocked]`），接入点设计见 `docs/observability.md`。
- **Rust fmt / clippy 当前非门禁**：`cargo fmt --all --check` 当前失败，源码尚未 rustfmt 化；不得在文档或 CI 中声称 `cargo fmt` 通过。Wang 源码格式化命令统一为 `wang format`，已实现且 `wang format . --check` 通过；禁止新增 `fmt` 子命令或 `[tasks.fmt]`。后续计划：先补 Rust 格式化并单独提交一次纯格式改动，再将 `cargo fmt --all --check` 与 `cargo clippy --workspace -- -D warnings` 收紧为门禁。
- **build-bin 双后端**：`wang build-bin` 有 `--backend auto|native|vm`（默认 `auto`）。`native` 是 Cranelift 原生产物（依赖 MSVC 链接器，体积约 0.14 MB，无插件）；`vm` 是自包含 VM 包（零工具链依赖，约 25.48 MB）。`auto` 只在工具链缺失类错误时降级，并**必须**打印 `[wang] build-bin: native AOT unavailable: <原因>` 与 `[wang] build-bin: falling back to the vm bundle backend` 两行；语言特性不支持（`UnsupportedFeature`）在 native / auto 下都必须硬失败，不得被解释器包掩盖。免 C 链接器的原生链接仍为 `[blocked]`（实测证据见 `docs/aot-cranelift.md`）。

- **正式 AOT 门禁**：`wang build-bin <file> --backend native` 与 `wang build-cpp <file>` 分别对照解释器。集中验收时增加 `wang task cpp-host`、NDK / Xcode 交叉链接及真实游戏打包；不得删除导出入口分界与快照查询。以下为 wang2cpp 专项门禁：
  ```bash
  bash scripts/verify-aot.sh ./target/release/wang
  ```
  脚本对六个确定性样例逐字节 diff，logging 去时间戳，coroutine 按事件集合比对。Windows 本机仍按下面的成对命令复核。

  ```powershell
  .\target\debug\wang.exe run examples\tour.wang
  .\target\debug\wang.exe build-cpp examples\tour.wang -o dist
  .\dist\tour.exe
  ```

  两次 stdout 必须逐字节一致（diff 为空）。门禁以稳定快照为准。GC 样例另跑一组：

  ```powershell
  .\target\debug\wang.exe run examples\gc.wang
  .\target\debug\wang.exe build-cpp examples\gc.wang -o build\aot-gc
  .\build\aot-gc\gc.exe
  ```

  两端必须同样输出 `reachable children=1` / `plain len=2`。S0 后运行时无收集器、无 `gc.collect`；环引用为设计内泄漏。

  interface 与 logging 另跑：

  ```powershell
  .\target\debug\wang.exe run examples\interface.wang
  .\target\debug\wang.exe build-cpp examples\interface.wang -o build\aot-interface
  .\build\aot-interface\interface.exe
  .\target\debug\wang.exe run examples\logging.wang
  .\target\debug\wang.exe build-cpp examples\logging.wang -o build\aot-logging
  .\build\aot-logging\logging.exe
  ```

  两次 stdout 必须逐字节一致；logging 的文件行也必须一致（忽略时间戳时）。

- **Windows AOT 路径约束**：wang2cpp 调用 MSVC 时不得把 `\\?\` 前缀路径传给 `cl` 或 `.build.bat`；`/Fo` 必须指向具体 `.obj`，不能以反斜杠结尾。当前 `plain_path` 已处理，回退会重新导致 `The system cannot find the path specified`。诊断与 `SourceFile::display_path` 同样必须去掉 `\\?\` 前缀，UNC 保留为 `\\server\share`。

- **Wasm 门禁（自 2026-12-07 起降级为可选）**：wasm 目标不再作为提交门禁，本轮起默认不跑；只有显式改 `crates/wang-wasm` 或 wasm 资产时才需要重建 `wang-wasm` 并把 `target\wasm32-unknown-unknown\release\wang_wasm.wasm` 复制到 `crates\wang-core\assets\wang_wasm.wasm` 再重建 CLI。文档与站点必须把 wasm 标为 `[experimental]`，不得作为主推能力。

  ```powershell
  .\target\debug\wang.exe build examples\tour.wang --target wasm -o dist\wasm-tour
  node tests\wasm_smoke.mjs dist\wasm-tour
  ```

- **站点门禁**：改 `site/` 后必须本地起 HTTP 服务检查首页、`/docs/`、`/playground/` 无 404，并跑 `node tests\site_smoke.mjs`。部署只允许 `cf` CLI 的 assets-only Worker（`.\scripts\deploy-site.ps1` / `cf deploy wang`），禁止 wrangler；cf 1.0 已移除 legacy Pages 的 `pages deploy`。发布后 `.\scripts\sync-releases.ps1` 刷新 `site/releases.json`，保证 GitHub API 限流时下载区仍可用。

- **交叉编译门禁**：发布前 Linux 必须是 `x86_64-unknown-linux-musl` 与 `aarch64-unknown-linux-musl` 静态产物；Windows 为 `x86_64-pc-windows-msvc` 与 `aarch64-pc-windows-msvc`；macOS 同时出 `aarch64-apple-darwin` 与 `x86_64-apple-darwin`。静态验证用 `file`，必须显示 `statically linked` 或 `static-pie linked`；禁止发布依赖 glibc 的 Linux 二进制。Windows ARM64 资产从 v0.1.1 起纳入矩阵，v0.1.0 仅有五个平台。
- **async 冒烟**：改动语言语义后，`run examples\async.wang` 必须输出 `player = Neko, score = 427` 与 `async/await ok`：

  ```powershell
  .\target\debug\wang.exe run examples\async.wang
  ```

- **`.wanglib` 冒烟**：`build-lib` 归档后 `run` 装载执行，输出须与解释器 tour 7 行一致：

  ```powershell
  .\target\debug\wang.exe build-lib examples\tour.wang -o build\tour.wanglib
  .\target\debug\wang.exe run build\tour.wanglib
  ```

- **`.wanglib` target 门禁**：`--target android` / `--target ios` 必须写入归档头；未知 target 必须报错。移动端宿主桥接（JNI / Objective-C）未生成，文档不得写成已提供端到端热更 SDK。

- **docker 冒烟**：`wang docker init` 只写 `Dockerfile` / `.dockerignore`，不得覆盖已有 Dockerfile；`wang docker build` / `run` 仅调外部 `docker`。测试生成物不得提交。

- **日常跨平台冒烟（Kiri）**：只验 Linux x86_64（`linux/amd64`）和 macOS ARM64（`aarch64-apple-darwin`），不缩减发布矩阵。Windows 上先完成 [Kiri 的 WSL 2 初始化](https://docs.runkiri.com/windows/)，如需重启由用户操作。指定 `--context kiri`，不切换全局默认引擎。仅有 MSI、Docker 客户端或 `wang docker init` 成功不算容器通过。
  - **内网 Mac**：使用本机 SSH 别名 `wang-mac`。在 Mac 的 `~/Desktop/C测试代码/` 下为每次任务新建唯一子目录，macOS ARM64 直接在宿主验证，Linux x86_64 用 Kiri 的 `linux/amd64` 容器验证。结束时（含失败）核对绝对路径和归属，只清理本次创建的临时目录、容器和镜像，保留既有文件、共享缓存和卷；禁止全局 prune。
  - **Linux x86_64**：在仓库根目录用已配置 musl 交叉工具链的 pwsh 构建当前源码。以下命令须全部退出 0，Docker 要有 Server 信息，`uname` 应为 `Linux x86_64`，示例应输出 `hello wang, total = 10`。任何一步失败即停止，不得用旧产物或已发布版本代替。

  ```powershell
  docker --context kiri version
  docker --context kiri run --rm --platform linux/amd64 alpine:3.20 uname -sm
  cargo build --locked -p wang-cli --target x86_64-unknown-linux-musl --target-dir target/kiri-check
  $bin = (Resolve-Path ./target/kiri-check/x86_64-unknown-linux-musl/debug/wang).Path
  $src = (Resolve-Path ./examples/hello.wang).Path
  docker --context kiri run --rm --platform linux/amd64 --mount "type=bind,src=$bin,dst=/wang,readonly" --mount "type=bind,src=$src,dst=/hello.wang,readonly" alpine:3.20 /wang run /hello.wang
  ```

  - **Linux 原生运行时**：上面的冒烟通过后执行 `pwsh -NoProfile -File scripts/verify-hosted-linux.ps1`。脚本在一次性 Kiri 容器里安装构建工具，检查静态 ELF、按域裁剪、参数、文件、子进程、线程唤醒、TCP/UDP、RPC 半帧关闭、指针、整数所有权、日志双流字节一致及错误诊断。加 `-Full` 再跑解释器与原生严格套件。必须分别报告通过用例数、失败和不支持文件数；存在 unsupported 不算全绿。
  - **研究原型说明**：以下六项历史“自举”特指 `selfhost/` 编译器实验，不改变上文日常术语定义，也不是业务自托管的验收条件。现有 Linux `-Full` 脚本也会调用原型门禁，执行时分项报告，不隐瞒失败，不据此要求改写正式编译器。
  - **自举回归**：仅在专门开展 `selfhost/` 研究的集中验收阶段，在 Windows x64 的 VS 开发者 pwsh 中用 `pwsh -NoProfile -File selfhost/gates/stage_fixedpoint.ps1 -WangBin ./target/debug/wang.exe` 检查子集求值、自解析和文件图；再用 `pwsh -NoProfile -File selfhost/gates/compile.ps1 -WangBin ./target/debug/wang.exe` 比对 IR、生成 C、最终 stdout 及负例。后者还须在独立输入目录完成三代重建、同平台 C 和二进制逐字节比对、第三代编译运行样例及源码变更传播。Linux 由 `pwsh -NoProfile -File scripts/verify-hosted-linux.ps1 -Full` 调用。见 [自举子集编译器](docs/selfhost-compiler.md)。子集重建不代表完整 CLI 自举。
  - **自举包与计数**：第三代须实际构建子集解释器与自解析工具，运行 `binary`、`stopwatch`、`cli`、`cron`、`datetime` 的入口及向量测试，并验证修改隔离包副本会触发对应断言失败。按文件核对种子与第三代的生成 C、宿主和独立程序的通过数；同时验证数组越界与类型错误。Linux 仓库套件须先于自举副本创建运行。需要与当前本机四库范围比较时用 `pwsh -NoProfile -File scripts/verify-hosted-linux.ps1 -Full -Libraries 'wang-redis,wang-mysql,wang-cache,wang-guava'`。不重复累加内置包或第三代测试，不将四库结果视作全清单通过。
  - **离线工程自举**：用 `selfhost/project/wang.toml` 驱动三代重建，并对照单文件入口。工程门禁须验证传递依赖别名隔离、模块 profile、未引用依赖不加载和运行时裁剪。独立检出 `wang-cache` 与 `wang-guava` 后，Windows 给 `compile.ps1` 加 `-WithLibraries`；Linux 完整门禁的 `-Libraries` 同时列出两库即启用。不得用复制进主仓的替身代替实际库。
  - **自举一致性全目录**：专项核对子集编译器与一致性用例时，Windows 给 `compile.ps1` 加 `-Conformance`；Kiri 使用 `pwsh -NoProfile -File scripts/verify-hosted-linux.ps1 -Full -Conformance`。逐文件比对种子和第三代的 C、实际链接运行第三代结果，并核对 VM 数量。摘要算法改动须同步核对 `crates/wang-aot/src/runtime_types.c` 与 `selfhost/back/codec.wang`，禁止为通过门禁过滤失败组。测试向量不重复计入仓库总数。
  - **自举网络**：整组门禁包括 Net 和 server 回环、超时、半帧、关闭以及纯帧程序裁剪。已独立检出 MySQL 与 Redis 时，Windows 增加 `-WithProtocolLibraries`，Linux 的 `-Libraries` 同时列出 `wang-mysql,wang-redis`。离线测试不能替代真实服务验证；后者只允许在无端口映射、网络隔离的一次性实例上进行。
  - **自举宿主与泛型**：原型专项验收时执行上述门禁。三代编译用 `--stdlib crates/wang-core/stdlib` 读取实际 fs、os 包；检查编译器自身未保留文件写入和创建子进程的代码。fs、io、os 用原始测试复核；子进程用例只在可信临时目录运行。保持 `tests/string_alias.test.wang` 三后端对照，并将泛型函数和类的实例化样例与 VM 逐字节比较。不得把平台跳过算作执行通过。
  - **macOS ARM64**：Windows 上安装 Rust 目标并配置目标 C 编译器和归档器后，运行 `cargo check --locked -p wang-cli --target aarch64-apple-darwin`，只能记作交叉检查。Kiri 的 `linux/arm64` 不是 macOS。实机或 macOS CI 在 pwsh 下确认 `uname -sm` 为 `Darwin arm64`，再运行 `cargo build --locked -p wang-cli --target aarch64-apple-darwin` 和 `./target/aarch64-apple-darwin/debug/wang run examples/hello.wang`，退出 0 且输出同上才算原生通过。

- **交叉编译必须使用 Rust musl**：Linux 发布产物必须由 `x86_64-unknown-linux-musl` / `aarch64-unknown-linux-musl` 构建；Rust 工具链、CI 与本地验证统一 musl，不得用 glibc 目标替代。`.cargo/config.toml` 的 `+crt-static` 与 `release.yml` 的 musl target 是发布基线。

- **Wasm 冒烟**：`build --target wasm` 后必须用 Node 实际执行 bundle，不能只看文件是否生成：

  ```powershell
  .\target\debug\wang.exe build examples\hello.wang --target wasm -o dist-wasm
  node tests\wasm_smoke.mjs dist-wasm
  ```

  修改 `crates/wang-wasm` 后必须重建并更新内嵌运行时资产：`cargo build -p wang-wasm --target wasm32-unknown-unknown --release`，再把 `target\wasm32-unknown-unknown\release\wang_wasm.wasm` 复制到 `crates\wang-core\assets\wang_wasm.wasm`。
- **内存冒烟**：改动 `value.rs` / `builtins.rs` / `interp.rs` 后，`run examples\gc.wang` 必须输出：

  ```text
  reachable children=1
  plain len=2
  ```

  S0 后无 trial-deletion 收集器、无 4096 分配阈值、无 `gc.collect` 内置；旧三条环回收/可达保留/自动阈值测试已删除，不再要求对应门禁。引用计数即时回收无环值；环引用为设计内泄漏。口径见 `openspec/specs/gc-memory/spec.md`。

- **WebSocket 冒烟**：改动 `net.rs` / `ws.*` 后，必须验证解释器与 AOT 的客户端 + 服务端两侧：

  ```powershell
  cargo test -p wang-core net::tests::websocket
  # 终端 A
  .\target\debug\wang.exe run examples\ws_echo.wang
  # 终端 B
  .\target\debug\wang.exe run examples\ws_client.wang
  ```

  客户端须输出 `reply=echo:hello`，服务端须输出 `recv=hello`。`wss://` 若改 rustls 依赖，必须用公网 TLS 端点复测，不能只验证 `ws://`。

- **`.wanglib` 卸载冒烟**：`cargo test -p wang-core --test language wanglib_reload_unloads_old_module_code` 必须通过；该测试断言旧模块函数消失、新模块函数可用、`hot var` 值保留。

- **构建入口**：`build-bin --backend native` 使用 Cranelift；`--backend vm` 打包解释器；`build-lib` 生成 `.wanglib`。`build-cpp` 与 `build --target native` 调用正式 wang2cpp 后端。`build --mode lib` 等价 `build-lib`。`build-bin --mode lib` 必须显式拒绝并提示改用 `build-lib`。
- **打包模式冒烟**：主线验证 build-bin、build-lib 与以下 C++ server / app 样例：

  ```powershell
  .\target\debug\wang.exe build-cpp examples\hello.wang --mode server -o build\pack-server
  .\target\debug\wang.exe build-cpp examples\hello.wang --mode app -o build\pack-app
  .\build\pack-server\hello.exe
  .\build\pack-app\hello.exe
  .\target\debug\wang.exe build-lib examples\hotpatch -o build\pack-lib.wanglib
  .\target\debug\wang.exe run build\pack-lib.wanglib
  ```

  server 与 app 的 stdout 必须一致（`hello wang, total = 10`）；lib 必须输出 `server room-42 generation=1`；三者均应生成 `wang.pack.json` / `<stem>.pack.json`。

- **`build-bin` 冒烟**：改动 `bundle.rs` / `wanglib::encode_for` 后必须验证无 C++ 工具链路径：

  ```powershell
  $env:CXX = 'definitely-not-a-compiler'
  .\target\debug\wang.exe build-bin examples\hello.wang -o build\bin-smoke
  .\build\bin-smoke\hello.exe
  Remove-Item Env:CXX
  ```

  必须输出 `hello wang, total = 10`；`build-bin` 不得调用 `cl.exe` / `c++`，不得依赖源码目录，产物复制到仓库外仍可运行。

- **`wang pprof` 冒烟**：改动解释器调用链后必须验证：

  ```powershell
  .\target\debug\wang.exe pprof examples\tour.wang --top 8
  .\target\debug\wang.exe pprof examples\tour.wang --json
  cargo test -p wang-core --test language profiler_records_function_calls
  ```

  JSON 必须含 `"format": "wang-pprof/1"` 与 `m0::main`；普通 `wang run` 不得出现 `profile:` 行。

- **`wang analysis` 冒烟**：改动解释器调用链或 GC 后必须验证：

  ```powershell
  .\target\debug\wang.exe analysis examples\tour.wang --json --top 5
  .\target\debug\wang.exe analysis examples\hello.wang --serve --addr 127.0.0.1:19998 --idle-timeout 5
  ```

  JSON 必须可解析且含 `"format": "wang-analysis/1"`、`stdout`、`profile`；`--serve` 端点对 `{"cmd":"heap"}` 返回 `{"event":"heap"}`，对 `{"cmd":"quit"}` 返回 `{"event":"bye"}`。

- **平台标准库冒烟**：改动 `builtins.rs` / `checker.rs` / `codegen.rs` 后必须验证：

  ```powershell
  .\target\debug\wang.exe run examples\stdlib_ext.wang
  ```

  必须输出 `stdlib ext ok`；`uuid` 不得引入 wasm-bindgen 导入。AOT 对 `uuid` / `crypto` / `compress` 必须可用：uuid/crypto 与解释器向量一致，compress 完成 gzip/zlib Base64 往返；`http.get` / `http.post`、`http.serve`、TCP/UDP、`ws://` 必须完成本机回环冒烟；`https://` / `wss://` 必须编译期显式拒绝；如果未来接入 TLS，先改 `openspec/specs/stdlib-platform/spec.md` 与 `docs/stdlib.md`。

- **README 语言约定**：`README.md` 必须全英文；中文版本只写 `README-cn.md`。两版都要写清目标领域、AOT + 热更插件边界、开放 Git 依赖、标准库可用面与已知限制。

- **UI/GPU 边界**：Wang 核心不得直接引入窗口/GPU 依赖。BlackEngine-Editor 走独立 `../wang-gui` Wang 库（不是 Rust 的 wangui）。布局、控件、事件、窗口和 GPU 后端都用 .wang，Ptr 直接调用系统 API。已验证 Windows x64，其他平台 [planned]。Editor 经 wang.toml 依赖，不跨仓相对 import。引擎、Hub、Editor、wang-gui 各管各的 OpenSpec；仅 BlackEngine 通过一级 gitlink 引用 Demo2D / Demo3D，不递归。详见同级 BlackEngine/docs/projects.md。
- 性能门禁：解释器跑 `examples/tour.wang` 的耗时相对当前基线不得回退超过 20%。测量命令（PowerShell）：

  ```powershell
  Measure-Command { .\target\debug\wang.exe run examples\tour.wang }
  ```

  基线以当前 debug 构建为准；CI 上用 release 测量并另立基线，不与 debug 数值混用。

## 提交规范

遵循 Conventional Commits，类型限定为：`feat` / `fix` / `docs` / `spec` / `test` / `chore`。

示例：

```
feat(builtins): add str.parse_f64
fix(checker): align method param arithmetic typing with interpreter
feat(aot): align native codegen output with interpreter
```

## 发布流程

- 打 tag `vX.Y.Z` 触发 `.github/workflows/release.yml`，产物覆盖 Windows / macOS / Linux 三平台。工作流只创建 **draft release**，不会立刻对外可见。
- 版本号来源：workspace version（`Cargo.toml` 的 `[workspace.package] version`）；tag 必须与该版本一致。
- 发布节奏必须慢：所有门禁、文档、站点、安装脚本三平台实跑全部完成前，禁止发布 draft。禁止“先发再补”。
- 发布前 checklist：
  1. `cargo check --workspace` 与 `cargo test --workspace` 通过
  2. `examples/hello.wang`、`examples/tour.wang`、`examples/async.wang` 实机跑通
  3. AOT 与解释器 stdout 逐字节一致；Wasm Node 冒烟通过；`wang pprof` 与 server/app/lib 打包冒烟通过
  4. 文档中的特性状态与矩阵一致，无把 `partial` / `planned` 写成已可用
  5. 版本号、CHANGELOG、tag 三者对齐
  6. draft release 中六目标产物齐全（Windows 为 x64 / ARM64 两个 MSI；v0.1.0 为五平台 zip 历史产物），`SHA256SUMS` 可校验
  7. 三平台安装脚本各实跑一次，`-List` / `--use` 回滚切换成功；发布后用 `gh workflow run verify-release.yml -f tag=vX.Y.Z` 复验（Windows x64 / macOS arm64 / Linux x64，发布事件也会自动触发）
  8. `site/` 首页、docs、playground 与下载版本选择器在 `wang.neko233.com` 验证通过
  9. Linux 产物为静态 musl；三平台产物在 workflow 产物中可见
  10. 官方库清单与状态和 `libraries.json` / `docs/libraries.md` / 官网一致；宣布为 implemented 的库测试与 AOT smoke 全过
- 发布后如需回滚：切换旧版本目录或撤回 release 并重新打 tag；禁止覆盖已发布版本的产物文件。

## 官网与分发

- 官网源码在 `site/`，静态托管到 Cloudflare Workers 静态资产，域名 `wang.neko233.com`；配置在 `deploy/cloudflare.config.ts`。
- 部署工具只允许 `cf` CLI（Cloudflare 官方 CLI）；禁止 wrangler。cf 1.0 的 `cf pages deploy` 已废弃，使用 `.\scripts\deploy-site.ps1` 或 `cf deploy wang`。
- 下载源由站点前端自动测速选择 GitHub 直连 / `ghfast.top` / `gh-proxy.com`，并允许手动切换；版本列表来自 GitHub Releases，旧版本必须可选。
- 安装脚本 `scripts/install.ps1` 与 `scripts/install.sh` 必须保留已安装版本目录，支持 `-List` / `--list` 与 `-Use` / `--use` 回滚。
- Windows 资产固定为 `wang-<version>-<target>.msi`（x64 / ARM64），Unix 为 `.tar.gz`；安装脚本依赖该命名，不得随意改动。MSI 由 WiX v5 按 `deploy/wang.msi.wxs` 生成，安装到 `Program Files\Wang` 并追加系统 PATH；`install.ps1` 用 `msiexec /a` 管理性解包以保留版本目录与 `-Use` 回滚。

## 禁止清单

- 不得引入未在 spec 中声明的语法糖。
- 不得把 `[planned]` 的 async 状态机/调度器、所有权/借用/arena、GPU/window 宿主写成已支持；`async fn`/`await` 同步求值、`.wanglib` 整包模块卸载/装载、`build-bin`（运行时内嵌包，非 AOT）/`build-lib`、引用计数（无收集器）、`wang pprof`、server/app/lib 打包模式已落地，但其边界（无 async 调度器、无按单 module 增量 AST 替换、无所有权模型、app 模式无窗口/GPU 宿主、pprof 仅解释器）须如实标注。
- 不得让 `extern` 声明或未知注解静默失败：未实现 / 未识别项必须显式报错。
- 不得在 stdlib 新增命名空间而不更新 `docs/stdlib.md`。
- 不得把 `libraries/` 改成 submodule，或把子库内容提交进主仓库。
- `wang-mysql` 保持 `partial`。SQL 构建与实服门禁分开：在隔离、仅回环的临时 MySQL 上运行独立库的 `tests/live.wang`，另用一次性账号运行 `tests/rotate.wang`；不得使用业务库、保留凭据或将本地验证写成历史 tag 已发布。完整 SHA-2 认证、TLS 与连接池仍未实现。
- 不得把 `wang-redis` 的 RESP2 子集写成完整 Redis 客户端；RESP3 / cluster / Sentinel / 连接池未实现前必须如实标注。
- 不得改动 `.rs` / `Cargo.toml` / `Cargo.lock` / 构建脚本（文档类任务期间）。
- 不得执行未经授权的 `git init` / `commit` / `push`；发布由维护者通过 tag 触发 `.github/workflows/release.yml`，或明确授权后执行。
