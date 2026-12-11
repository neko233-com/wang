# AGENTS.md — Wang 项目贡献规则

本文件面向后续 AI 与人类贡献者。改动前先读，遵守可执行命令与边界。事实口径以仓库内规格与实机验证为准；不确定的能力标 `[planned]`，不得写成已可用。

## Shell 规范（2026-12-11）

- 所有命令、脚本、文档一律使用 **pwsh（PowerShell 7）**，不使用 Windows PowerShell 5.1 的 `powershell.exe`。
- 本机已实测 `pwsh 7.7.1`；缺失时安装：`winget install --id Microsoft.PowerShell --source winget`。
- 调用脚本统一用 `pwsh -NoProfile -File ./path/script.ps1`；内联命令用 `pwsh -NoProfile -Command "..."`。

## 开工前必读顺序

1. `README.md` — 项目定位、特性矩阵、CLI 与目录结构
2. `agent-rule/project.md` — 项目范围、约束与非目标
3. `agent-rule/specs/<capability>/spec.md` — 所改能力的规格
4. `docs/language-reference.md` — 语法与类型参考
5. `docs/libraries.md` — 内置官方包与外部官方库清单、依赖写法与边界
6. `PLAN-2.0.md` — 2.0 未来规划（BlackEngine、无 GC、裁切、DLL import、Go 对等加密）；只作方向，不覆盖 1.0 交付优先级

改动某能力前，先读完对应 spec；spec 缺失或与源码冲突时，先补 spec 再写代码。

## 开发流程：OAR 可选，语言本身不依赖它

- **解耦前提**：`oar`（OpenAgentRule）只是可选的规格/变更工具，不是语言的一部分。`cargo`、`wang` 子命令、CI 与发布脚本**不得**调用 `oar`；机器上没装 `oar` 时所有门禁照常可跑。
- 脚手架用语言自带命令：`wang new <dir> [--lib] [--template default|plugin]`，或往已有目录（例如刚 `git init` 的目录）里生成工程用 `wang init [dir] [--lib] [--template plugin]`。
- 想用 OAR 管规格时：全局规则 `C:\Users\14170\.agent-rule`，项目规则 `agent-rule/`（`project.json` / `project.md` / `specs` / `changes` / `archive`）。`openspec/` 已删除，路径引用一律用 `agent-rule/`。
- 用 OAR 时的快路：`oar start <id> --capability <cap> --scope "<glob>"` → 改代码 → 跑门禁 → `oar ship <id> --fast`；跨模块/高风险/需评审备选方案才 `oar propose --full`。
- 并行车道用 `--scope` 声明文件归属，`oar graph --strict` 查重叠与依赖环（仅在采用 OAR 时）。
- 采用 OAR 时交付前跑 `oar sync --check`、`oar validate --all`、`oar graph --strict`、`oar doctor`；这些命令不是语言仓库的构建前置条件。

## 改动纪律

- 任何语法 / 语义改动必须三处同步：`agent-rule/specs/` 规格、`docs/` 文档、测试用例。只改源码不改文档，不予合入。
- **语言风格基线**：类型名用 Go 风格全称（`int` / `int64` / `byte` / `float64`），短名 `i64` / `f64` 仅为旧代码兼容；class 字段以 `;` 结束，逗号仅兼容旧代码；`if` / `while` 条件写括号；代码格式化命令是 `wang format`，禁止写 `fmt` 或新增 `fmt` 子命令。
- **解释器语义是基准**：`crates/wang-core/src/interp.rs` 的行为定义语言语义；AOT（wang2cpp）与其他后端必须与解释器对齐。
- **AOT 验收标准**：同一 `.wang` 在解释器与 AOT 产物下 stdout 逐字节一致——退出码、`io` 输出、全局状态（含 hot var 重载后的值）逐项比对；任一不一致即验收失败。含时间戳的日志输出（如 `examples/logging.wang`）按去掉 ISO 时间戳后的文本比对。并发示例（如 `examples/coroutine.wang`）允许线程交错顺序不同，按“每个 worker 的事件序列 + 全部事件集合”比对。
- AOT 现状（截至 2026-12-10 构建实测；`wang test . --native` 228 passed / 0 failed / 38 files，与解释器套件同数）：hello / class / coroutine / tour / gc / interface / logging 七类示例 native 构建并运行通过；`wang test . --native` 覆盖 `*.test.wang`，`stdlib/tests` 全绿。Cranelift 自研 PE 链接器路径已支持：`task.spawn`（Cranelift 直出 thunk + `CreateThread`，堆分配加临界区，多线程安全）、`net.tcp_connect/tcp_send/tcp_recv/tcp_send_hex/tcp_recv_hex/tcp_listen/tcp_accept/net.close/net.set_timeout/net.local_addr/net.peer_addr/udp_bind/udp_send/udp_recv`（winsock2 + `getaddrinfo`，本机回环实测 echo 通过）、`channel.*` 有界队列、`task.cancel`/`token.cancel`（取消在 sleep/通道阻塞点自杀式退出线程）。`wss://` / TLS 必须显式报错，不得静默成功；`ws.*` 目前仍只在 wang2cpp 路径可用，自研链接器路径调用会显式报未实现。`uuid.*` / `crypto.*` / `compress.*` 已内置（compress 为 stored DEFLATE 往返）；`http.get` / `http.post` 与 `http.serve` 支持 `http://`；`https://` 在代码生成阶段显式拒绝，错误文本必须含 `not available in the AOT backend yet`。
- **PE 链接器铁律**：镜像基址固定 `0x400000` 且 `RELOCS_STRIPPED`；`__ImageBase` 必须解析为 RVA 0（不是 runtime.c 里那个 C 变量），否则 MSVC 的 RVA 相对寻址会算错基址；导入目录里 DLL 名必须整体排在描述符数组之前（加载器按 20 字节步长遍历，交错会漏解析第二个 DLL）。
- 新增内置函数 / 命名空间：先在 `docs/stdlib.md` 登记签名与行为，再实现。
- 报错文案是接口的一部分：改错误提示前检查是否被测试或文档引用。

## 官方库与独立仓库

- 官方能力分两条通道：**内置官方包**与**外部官方库**。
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

- 并行车道划分见 `PLAN.md`（28 路车道）；每车道独占自己负责的文件，车道之间不得互相改动对方文件。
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

提交前必须在仓库根目录跑通：

```powershell
cargo check --workspace
cargo test
```

- `cargo check --workspace` 必须通过。
- `cargo test` 必须通过。
- **官方库门禁**：改动 `crates/wang-core/stdlib/`、`builtin_packages.rs` 后跑 `wang task test-builtin`；改动 `libraries/` 或 AOT runtime 后跑 `wang task test-libraries` 与 `wang task aot-libraries`；单库命令见 `docs/libraries.md`。`wang-mysql` 的 wire client 未实现前不得声称 AOT 网络可用。
- **Wang 一致性测试已可用**：`wang test` 支持单文件与目录入参；目录会递归发现 `*.test.wang`（跳过 `target/`、`build*/`、`dist/`、`node_modules/`、`.git/`、`.worktrees/`）。改动语言语义后应跑：

  ```powershell
  .\target\debug\wang.exe test examples -j 8
  .\target\debug\wang.exe test . -j 8
  ```

  单文件模式仍兼容（`wang test examples\tests.test.wang -j 8`）。目录模式下测试名为 `<相对路径>::<函数名>`，末尾仍是一行 `result: N passed, M skipped, K failed, T total`。

- **原生 AOT 测试（`wang test --native`）**：用 Cranelift 原生二进制跑同一批 `*.test.wang`，不支持的构造显式报 `native: <file> unsupported: <原因>` 并计入 unsupported，不静默回退解释器。详细语义见 `docs/aot-cranelift.md`。

- **任务运行器已可用**：`wang task` 基础版落地，读根目录 `wang.tasks.toml`；可用 `wang task check`、`wang task build`、`wang task test` 代替手敲对应命令（`wang task test` 内含 Rust 测试 + Wang 一致性套件）。
- **多项目工作区已可用**：根目录 `wang.project.toml` 的 `[workspace] members = ["apps/*", "libs/foo"]`（支持单段 `*` 通配、相对路径）会递归发现嵌套 Wang 项目（每个含 `wang.toml`）；`wang check --all` / `wang build --all` / `wang test --all` 逐个成员执行，打印 `member <name> (<rel>) ... ok|failed` 与 `workspace: N member(s), X ok, Y failed`，任一失败退出码非 0。没有 `wang.project.toml` 时行为与单包完全一致。规格 `agent-rule/specs/task-runner/spec.md`，文档 `docs/project.md`。`run` / `pprof` / `analysis` / `build-bin` / `build-lib` 暂不支持 `--all`，不得写成已支持。
- **构建生命周期钩子已可用**：`wang.toml` 的 `[build] before/after/on_fail` 指向 `.wang` 文件，由解释器执行（不塞外部 shell 命令）；before 失败即中止并透传退出码，on_fail 失败不覆盖原始错误。挂载点：build（含 native）/ test / build-bin / build-lib，`check` 不挂钩子。
- **`wang new --template plugin`** 生成可运行插件工程（含 `wang.project.toml`、`wang.toml`、`src/`、`scripts/`、`tests/*.test.wang`），生成后 `wang run` 与 `wang test` 直接可用。
- **插件热更：字段级状态迁移已实现（2026-12-07 实测）**：`hot var` 标量与 class 实例按字段名递归迁移，v2 新增字段取类型零值或 `@default(...)`，删除字段打印 `[wang] hot-swap: dropped field <name>`，字段类型不兼容 MUST 拒绝装载并保持旧模块继续服务（回滚，不回退默认值）；替换期间进程不重启。仍为 `[planned]` 的边界：嵌套 struct 新字段零值为 `Void`、`@hot_migrate` 版本钩子、按单 module 增量替换、AOT 侧插件状态（宿主路径走 `build-cpp`）。规格 `agent-rule/specs/hot-reload-modules/spec.md`，文档 `docs/hot-reload.md`。

- **版本与兼容策略（1.0.0 起）**：不做历史兼容层。字段分隔符只认 `;`；类型名只认 Go 风格全称（`int` / `int64` / `float64` / `byte` / `string` / `bool`），`i32` / `i64` / `f64` 等短名一律报错；未来破坏性改动走主版本号跃迁，禁止偷偷加回兼容分支或双读逻辑。

- **`std.fs` / `std.os` 内置包**：`crates/wang-core/stdlib/fs.wang` / `os.wang`，底层原语在 `builtins.rs` 的 `sys.*`，注册在 `builtin_packages.rs`。所有路径先规范化再做沙箱 containment（剥 `\\?\`、防 `..` 逃逸、`lstat` 二次校验），capability token 分读/写/删除/遍历四权；越界返回 `SandboxViolation`，未授权返回 `PermissionDenied`。原子写必须同目录 temp + rename。`[partial]`：跨进程文件锁（当前仅进程内咨询锁）、locale（仅读环境变量）；`[planned]`：宿主 VFS（Web/Unity）。能力矩阵见 `docs/fs.md`。

- **`wang.project.toml [modules]`**：`allow` / `deny`（deny 优先）/ `profiles.<name>`，`--profile` 透传到 check/build/test/run/build-bin。被禁用模块的 `import`、builtin 调用、反射入口在 `check` 阶段以 `E_MODULE_DENIED`（带 code + span）拒绝，`--error-format json` 可机器读取；VM 装载再回查一次（`Vm::set_allowed_modules`）。AOT 侧代码剔除：`Build::prune_modules(&HashSet<String>)` 已接入 `build-bin --backend native`（含 `--prune=a,b` CLI 列表与 manifest `[modules].deny`，二者 union）；被裁模块的可达函数/初始化/全局数据不进产物，引用被裁符号在编译期硬失败。`[partial]`：运行时 thunk 注册表（`wang_<ns>_*`）尚未按命名空间摘符号；按 module 增量 AST 替换仍为 `[planned]`。

- **嵌入 ABI（Unity/宿主）**：`crates/wang-embed` 导出 `wang_embed_*`（Abi v1，9 个函数：init/shutdown/eval/load_bytecode/call/register_host_fn/hot_reload/set_error_cb/abi_version）。无全局可变状态、可多实例、`shutdown+init` 即 domain reload；`single_thread=true` 下线程池与阻塞 API 降级为协作调度并返回明确错误码。`[planned]`：容器/实例值跨边界、真 Unity WebGL 构建。ABI 表见 `docs/embedding.md`。

- **可观测性**：`wang pprof <file> --json` 输出 `wang-pprof/1`；profiler sink 需跨 worker 聚合（单 Vm 隔离会丢 worker 帧）。AOT 产物目前无插桩（`[blocked]`），接入点设计见 `docs/observability.md`。
- **Rust fmt / clippy 当前非门禁**：`cargo fmt --all --check` 当前失败，源码尚未 rustfmt 化；不得在文档或 CI 中声称 `cargo fmt` 通过。Wang 源码格式化命令统一为 `wang format`，已实现且 `wang format . --check` 通过；禁止新增 `fmt` 子命令或 `[tasks.fmt]`。后续计划：先补 Rust 格式化并单独提交一次纯格式改动，再将 `cargo fmt --all --check` 与 `cargo clippy --workspace -- -D warnings` 收紧为门禁。
- **build-bin 双后端**：`wang build-bin` 有 `--backend auto|native|vm`（默认 `auto`）。`native` 是 Cranelift 原生产物（依赖 MSVC 链接器，体积约 0.14 MB，无插件）；`vm` 是自包含 VM 包（零工具链依赖，约 25.48 MB）。`auto` 只在工具链缺失类错误时降级，并**必须**打印 `[wang] build-bin: native AOT unavailable: <原因>` 与 `[wang] build-bin: falling back to the vm bundle backend` 两行；语言特性不支持（`UnsupportedFeature`）在 native / auto 下都必须硬失败，不得被解释器包掩盖。免 C 链接器的原生链接仍为 `[blocked]`（实测证据见 `docs/aot-cranelift.md`）。

- **AOT 构建已纳入门禁**：改动代码后需确认 native AOT 仍可构建，且与解释器输出一致。一键脚本（Linux/macOS/CI；七个样例）：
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

  S0 后无 trial-deletion 收集器、无 4096 分配阈值、无 `gc.collect` 内置；旧三条环回收/可达保留/自动阈值测试已删除，不再要求对应门禁。引用计数即时回收无环值；环引用为设计内泄漏。口径见 `agent-rule/specs/gc-memory/spec.md`。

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

- **构建入口**：`build-bin` 出快速自包含二进制（复制 Wang 运行时 + 内嵌 `.wanglib` 负载，不调用 wang2cpp / C++ 编译器）；`build-cpp` 才是 wang2cpp → C++ → 平台原生二进制；`build-lib` 出 `.wanglib` 源码归档；`build` 保留 `--target native|wasm` 兼容入口，`--target native` 等同 `build-cpp`。`build-cpp` 的 `--mode server|app` 影响编译 define、链接选项与 `wang.pack.json`；`build-bin` 的 `--mode server|app` 当前只写入 `wang.pack.json`，不得声称有 AOT 优化。`build --mode lib` 等价 `build-lib`。`build-bin --mode lib` 必须显式拒绝并提示改用 `build-lib`，不得静默产出归档。文档不得把四者混写。
- **打包模式冒烟**：改动构建链路后必须验证 server / app / lib 三种产物：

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

  必须输出 `stdlib ext ok`；`uuid` 不得引入 wasm-bindgen 导入。AOT 对 `uuid` / `crypto` / `compress` 必须可用：uuid/crypto 与解释器向量一致，compress 完成 gzip/zlib Base64 往返；`http.get` / `http.post`、`http.serve`、TCP/UDP、`ws://` 必须完成本机回环冒烟；`https://` / `wss://` 必须编译期显式拒绝；如果未来接入 TLS，先改 `agent-rule/specs/stdlib-platform/spec.md` 与 `docs/stdlib.md`。

- **README 语言约定**：`README.md` 必须全英文；中文版本只写 `README-cn.md`。两版都要写清目标领域、AOT + 热更插件边界、开放 Git 依赖、标准库可用面与已知限制。

- **UI/GPU 边界**：Wang 核心不得直接引入窗口/GPU 依赖。桌面 UI 走独立 `wangui` 仓库，以宿主绑定或插件方式接入；核心只保留 `extern`/host 桥。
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
- 不得把 `wang-mysql` 的 SQL builder 写成 MySQL wire client；二进制协议未打通前必须标 `partial`。
- 不得把 `wang-redis` 的 RESP2 子集写成完整 Redis 客户端；RESP3 / cluster / Sentinel / 连接池未实现前必须如实标注。
- 不得改动 `.rs` / `Cargo.toml` / `Cargo.lock` / 构建脚本（文档类任务期间）。
- 不得执行未经授权的 `git init` / `commit` / `push`；发布由维护者通过 tag 触发 `.github/workflows/release.yml`，或明确授权后执行。

<!-- OAR:BEGIN managed by `oar sync`; edits inside this block will be replaced -->
# OpenAgentRule

This repository uses OpenAgentRule for specification-driven development. The same managed block is written to every supported agent entry file, so Codex, Claude Code, OpenCode, WorkBuddy/CodeBuddy, Trae, Cursor, Copilot, Gemini, Windsurf, and Aider follow one rule set.

1. Read `agent-rule/project.json` to resolve the localized `specs`, `changes`, and `archive` directories. Never rename them ad hoc.
2. Default to the fast path: `oar start <change-id> --capability <name>` creates only tasks and a spec delta. Use `--full` for complex, cross-module, or high-risk work that genuinely needs proposal/design documents.
3. Write the smallest useful requirement delta. Names are merge keys; scenarios and MUST/SHALL are guidance, not a gate. Keep `stream`, `depends_on`, and `scope` explicit for parallel work, and run `oar graph` before parallel edits.
4. Claim tasks only when parallel ownership matters. After real verification, run `oar done <change-id>` to validate, complete remaining tasks, and archive in one step; use `oar validate` and `oar archive` separately when review requires checkpoints.
5. Evidence follows the domain pack: screenshots/videos/renders for visual work, logs/builds for execution proof, audio/model/document where applicable. Never invent verification. Run `oar sync --check` before handoff and preserve content outside the OAR markers.

Useful commands:

```bash
oar start <change-id> --capability <name>
oar context <change-id> --task <task-id>
oar graph --strict
oar done <change-id>
oar status
oar doctor
```
<!-- OAR:END -->
