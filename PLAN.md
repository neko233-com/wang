# Wang 语言持续开发总计划

> 事实来源：仓库源码 + 实机验证 + `openspec/specs/`；如存在 `wang-facts.md`，以其中基线与源码交叉核对。不确定一律标 `[planned]`。
> 基线时间：2026-12-07（官网、交叉编译矩阵、安装器与发行工作流已落地；AOT / Wasm / `.wanglib` / 运行中热重载均已实跑；新增 `wang pprof` 与 server/app/lib 打包模式）。
> 开发约束：按 §6 车道推进；公共契约改动先改 spec 再排队；禁止在 `tests/` 下新建 `.wang`；发布只走 `AGENTS.md` 的 draft release 流程。

## 1. 北极星目标

同一门 Wang 语言覆盖游戏客户端（解释器 + 热更）、后端（native AOT）、跨端（wasm），替代 Unity 的 C# / Lua 双栈：一套语法、一套类型系统、一套 stdlib 子集，三后端语义一致。

可判定成功标准：

1. **三后端同构**：同一份 `examples/tour.wang` 在解释器、native AOT、wasm 三后端下输出逐字节一致（7 行，内容与 facts §1 相同）。
2. **热更延迟**：改一个字段名或方法体，客户端不重启即可生效，端到端 <200ms；`hot var` 的旧值在重载后保留。
3. **网络双后端**：同一 `net` / `ws` 调用代码在 native 后端跑通 TCP/UDP/WS 回环；wasm 后端调用返回明确的 `net unavailable on wasm` 错误，不得 panic。
4. **一键构建**：`wang new` 起项目 → 写代码 → `wang build --target <native|wasm>` 产出可分发产物，零手写胶水代码。
5. **内存可控**：1 小时样例会话（循环创建并丢弃对象）结束后内存回落，无单调增长；循环引用由 `gc.collect()` / 4096 次分配阈值回收，不列为必然泄漏。

## 2. 当前基线（v0.1）

状态标签：`[implemented]` / `[partial]` / `[planned]`，括号内为依据文件。探测命令可自行复跑。

- `[implemented]` 词法：26 个关键字（含 `async` / `await` / `interface` / `implements`）、`//` 与 `/* */` 注释、字符串插值与 raw string、区间运算符 `..`（`crates/wang-core/src/lexer.rs`）。探测：`target\debug\wang.exe run examples\hello.wang`。
- `[implemented]` 语法解析：顶层 `fn/struct/class/let/var/extern/import`、字段/方法/注解、`if/while/for-in-range/break/continue/return`、表达式主体（`parser.rs`、`ast.rs`）。
- `[implemented]` 类型检查 + 反射元数据：`CheckedProject` / `MetaType` / `MetaFn` / `MetaGlobal`（`checker.rs`、`types.rs`）。
- `[implemented]` 解释器 `Vm`：帧/作用域/调用/控制流，`load(program, preserve_hot)` 与 `reload_count`（`interp.rs`）。
- `[implemented]` 模块装载：文件导入与包导入，`ImportPath::File` / `ImportPath::Package`（`loader.rs`）。
- `[implemented]` 包清单：`wang.toml` / `wang.lock` / 包缓存（`WANG_HOME`，缺省 `%USERPROFILE%\.wang`），git/path/branch/tag 依赖（`manifest.rs`）。
- `[implemented]` Host 抽象：`Host` trait、`StdHost`、`BufferHost`（测试/wasm 捕获输出）（`host.rs`）。
- `[implemented]` stdlib：io/fs/os/json/yaml/math/time/random/reflect/容器方法；string/List/Map/Set/Queue/json 值方法分派（`builtins.rs`）。
- `[implemented]` 网络（仅 native，`#[cfg(not(target_arch = "wasm32"))]`）：TCP/UDP 与 WebSocket 客户端 + 服务端（`ws.connect` / `ws.listen` / `ws.accept` / `ws.send` / `ws.recv` / `ws.close`，tungstenite 0.24 + rustls/ring，`ws://` 与 `wss://`）（`net.rs`）。
- `[implemented]` 包管理与基础 CLI：`new` / `get` / `add` / `clean` / `version` / `run` / `check [FILE]`（`crates/wang-cli/src/main.rs`）。
- `[implemented]` 运行中热重载：`--watch` 后台 watcher 200ms 检测 → `publish_reload` 发布新 program → VM 每条语句安全点整工程换入并重启 `main`；`hot var` 保留、非 hot 全局重置；`.wanglib` 同机制且实现整包模块卸载/装载（旧模块独有函数消失、新代码接管）。按单 module 增量 AST 替换仍 `[planned]`（`interp.rs`、`main.rs`、`loader.rs`）。
- `[implemented]` class 方法：解析、元数据、调用链、隐式 `self` 注入 scope 0 已通；方法参数参与算术实测 `dbl=8`、`add=3`，`class.wang` 输出 `heal -> 120`、`buff -> 240`；回归测试 `class_methods_dispatch_with_field_mutation` 已入库（`checker.rs`、`interp.rs`、`tests/language.rs`）。
- `[implemented]（基础）` go 协程：`go worker("hi")` 可解析并执行，实测协程交错输出；实现为 1:1 OS 线程（`std::thread::spawn`），每协程独立 VM；无 join/取消/共享状态/通道，参数限可拷贝标量/数组（`parser.rs`、`interp.rs`；facts §8）。
- `[implemented]（基础）` 并行测试 `wang test`：`@test` 收集、`-j` 并发、BufferHost 捕获；实测 `running 9 test(s) with 8 thread(s)`，`8 passed, 1 skipped, 0 failed, 9 total`（`testing.rs`；facts §8）。
- `[implemented]（基础）` task runner：根目录 `wang.tasks.toml`（`[vars]` + tasks），`--list` 正常，依赖拓扑与 `{{vars}}` / `{{args}}` 展开可用；`find_task_file` 从当前目录向上查找，任意子目录可定位；CLI 无显式 `--path`，起点就是运行目录（`tasks.rs`、`main.rs`）。
- `[implemented]` native AOT / wang2cpp：`--target native` 已完整编译并运行；hello、class（含反射）、coroutine、tour（含 JSON/YAML）、gc、interface、logging 七类示例通过。本轮实测 `wang build examples\tour.wang --target native -o dist` 产出 `dist\tour.exe`，执行输出与 `wang run examples\tour.wang` 逐字节一致（diff 为空）；coroutine 按事件集合比对（`codegen.rs`、`crates/wang-core/src/wang2cpp_runtime.hpp`）。
- `[implemented]` Wasm 目标：`wang build examples\hello.wang --target wasm -o <dir>` 产出自包含 web bundle（`index.html` / `wang_wasm.wasm` / `bundle.json`，内嵌 runtime ~1142 KB）；`crates/wang-wasm` 导出 C ABI `wang_alloc` / `wang_free` / `wang_run` / `wang_run_bundle` / `wang_abi_version`（`wasm_bundle.rs`）。
- `[implemented]` async / await（v0.1 语义）：`async fn`（含类内方法）、`await expr`、嵌套 await、`async fn main` 均可用；`await` 只能出现在 `async fn` 内，否则报 `` `await` is only allowed inside an `async fn` ``；当前为**确定性同步求值**（不切线程、不挂起）。状态机 / 调度器 / 池化零分配 / 取消超时 `[planned]`（`parser.rs`、`interp.rs`；`wang run examples\async.wang` → `async/await ok`）。
- `[implemented]` `.wanglib` 热更包：`wang build-lib examples\tour.wang -o <dir>\tour.wanglib` → `wanglib: wrote ... (1 module(s), 1 KB)`；`wang run <dir>\tour.wanglib` → `[wanglib] installed tour v0.1.0 (1 module(s), entry tour.wang)` 后正常输出并监听文件替换（失败报 `[wanglib] reload rejected: ...` 且保留旧模块）。`.wanglib` 是**源码归档 + 解释执行**，不是二进制；版本/签名/ABI 校验、AOT 侧热更 `[planned]`。
- `[implemented]` `build-bin` / `build-lib` 构建入口：`wang --help` 已列出；`build-bin` → 原生二进制，`build-lib` → `.wanglib`；`build` 保留 `--target native|wasm` 分流（`crates/wang-cli/src/main.rs`）。
- `[implemented]` `as` 强转：`7 as float64` → `7.0`、`3.9 as int32` → `3`；parser 后缀 `as` + `ExprKind::Cast`，解释器 / AOT / Wasm 通过（`parser.rs`）。
- `[implemented]（擦除）` 用户自定义泛型：`class Box<T>` / `class Pair<T, U>` 与 `fn identity<T>` 解释器/AOT 类型擦除；约束/单态化仍 planned；内置 `List/Map/Set/Queue` 已可用；LSP 服务端、编辑器语义高亮（VSCode TextMate 高亮已交付）。
- `[implemented]` 官网与分发：`site/` 静态站（首页 / docs / playground / 下载版本选择器）、Cloudflare Workers 静态资产域名 `wang.neko233.com`；下载自动测速 GitHub / ghfast / gh-proxy。
- `[implemented]` 安装、升级、回滚：`scripts/install.ps1` / `install.sh` 保留版本目录，支持 `-List` / `-Use` 与 `--list` / `--use`。
- `[implemented]` 交叉编译矩阵：Linux `x86_64/aarch64-unknown-linux-musl` 静态产物、Windows MSVC、macOS 双架构；`v0.1.0` release 已发布，五平台资产与 `SHA256SUMS` 可下载。
- `[implemented]` 模块级热卸载（整包）：`.wanglib` 替换时卸载旧模块全部函数/类型/非 hot 全局并装载新模块；`hot var` 保留；回归测试 `wanglib_reload_unloads_old_module_code` 断言旧函数消失、新函数可用。按单 module 粒度增量 AST 替换 `[planned]`（`interp.rs`、`loader.rs`）。
- `[implemented]` 内存 / GC：`Rc<RefCell<..>>` 即时回收 + trial-deletion 循环收集器；`gc.collect()` 返回回收槽位数，每 4096 次堆分配自动清扫；实测 `examples\gc.wang` → `reachable collected=0` / `cycle collected=2`（`value.rs`、`builtins.rs`）。所有权/借用/arena 仍 `[planned]`（见 LX-17）。
- **语法事实**：表达式语句、`let`/`var`/`return`、`import` 语句必须以 `;` 结尾；缺 `;` 报 `expected \`;\` after expression; found \`}\``。该规则影响所有示例与生成代码（`parser.rs`；facts §2）。
- 工程实况：`cargo fmt --all --check` 当前失败（源码未 rustfmt 化）；仓库已初始化并公开在 `github.com/neko233-com/wang`，`v0.1.0` 已发布。

### 2026-12-06 自检增量（本轮新增，未发版）

- `[implemented]` `wang format`：`formatter.rs` 保守格式化；命令名禁止 `fmt`；`wang format . --check` → `50 file(s) checked, 0 formatted`。
- `[implemented]` 官方 `log`：`logging.rs` + AOT `WLoggerState`；native/AOT console + file + 滚动 + JSON Lines，wasm console。
- `[implemented]` `interface` / `implements`：lexer/parser/checker/interp/codegen 全链路；解释器与 AOT 动态分派；回归覆盖 dispatch、缺方法拒绝、`List<Shape>` 接口值（`tests/language.rs`）。
- `[implemented]` `.wanglib` target：`build-lib --target server|android|ios` 写入归档头；未知 target 拒绝。
- `[partial]` `wang docker`：`init` 实测，`build` / `run` 已接线但本机无 Docker 未实测。
- **AOT Windows 卡死根因已修**：`cl` 收到 `\\?\` 前缀导致 `The system cannot find the path specified`；`plain_path` + `/Fo:<stem>.obj` 修复后 tour / gc / interface / logging 全部出 exe 并跑通。
- **AOT 浮点显示对齐**：C++ 运行时整数值浮点补 `.0`，`rect:12.0` 与解释器一致；此前 AOT 输出 `12`。
- **文档 P0 冲突已修**：`openspec/project.md` 的“build/test/task 是桩”、`docs/roadmap.md` 的“不做 async/await”、`tooling-lsp` 的“无格式化器”均已改为实测状态。
- **format 静默毁数据已修**：多行字符串 / 原始字符串 / 块注释逐字节保留；解析失败拒绝写回且非 0；LF/CRLF 不再全局归一化；新增 4 个 formatter 回归测试。
- **lock 已真正锚定**：`resolve_dependency_locked` 读取 `wang.lock`，HEAD 不匹配时 fetch + checkout pin commit；拿不到 pin 直接失败，不再静默跟 tag 漂移。
- **List 一等化**：新增 `list.get/set`、`xs[i]` 读写下标，解释器与 AOT 对齐；接口值可放进 `List<Shape>` 并动态分派。
- **并发安全**：AOT logger 全程持锁；native logger 增加文件写锁，滚动与追加串行化。
- **CI AOT 门禁落地**：`ci.yml` 的 `aot` 作业对七个样例构建并对比；logging 去时间戳，coroutine 排序集合对比。
- **文档-源码再对齐**：`go` 从 planned 改 implemented；class 方法参数算术“已知缺陷”删除；tooling-lsp 子命令表 12→14；README `tests/cases` 假目录修正。
- **脚手架实测缺陷已修**：`wang new` 原先生成 `io.println(...)` 缺分号、`--lib` 生成 `42` 缺 `return`，两个模板都直接编译失败；现已修复并加 `new_scaffold` 集成测试。`.gitignore` 不再忽略 `wang.lock`；目录名中的 `-` 等非标识符字符会规范化为 `_`。
- **官网版本回退缺陷已修**：`releaseFor` 用不存在的 `r.tag` 查找，导致版本选择永远落到 latest；改为 `tag_name`/`tag`，并让 Windows ARM64 按当前 release 实际资产启用或回退 x64。
- **发布门禁加固**：新增 `scripts/verify-aot.sh`；CI 与 release 都跑七样例 AOT；release 增加 Wang 一致性、Wasm smoke、site smoke；verify-release 增加六目标资产矩阵检查（v0.1.0 五平台做版本兼容）。
- **OpenSpec 新规格补格式**：`interfaces-contracts`、`container-workflows`、`mobile-hot-update` 从要点清单改写为“总览表 + 单行 MUST + 依据/约束 + 场景”，与仓库既有 spec 一致。
- **仍未完成**：async 无分配状态机/调度器、泛型约束/单态化、AOT TLS `https://`/`wss://`、wasm 网络/协程、移动端 JNI/Swift 桥接编译与值编组、`wang docker build/run` 实机、v0.1.1 发布。

### 2026-12-07 自检增量（本轮新增，未发版）

- `[implemented]` 跨模块 `interface`：`implements shape.Shape` 与 `let s: shape.Shape` 点号路径打通；`parser.rs` 接受 `module.Interface`，`checker.rs::split_qualified` 同时接受 `.` 与 `::`；新增 `cross_module_interface_uses_dot_paths` 回归，实跑 `area=12.0`。
- `[implemented]` `wang pprof`：`profiler.rs` + `Vm::enable_profiler` + `Vm::invoke` inclusive 采样；CLI 文本表与 `wang-pprof/1` JSON；新增 core 单测与 CLI 集成测试；实测 `examples\tour.wang` 输出 `profile: ...` 表。
- `[implemented]` `wang analysis`：`AnalysisSink` + `Vm::attach_analysis` 发布函数栈/堆存活槽位/调用计数；`--json` 单文档（stdout 内嵌），`--serve` TCP NDJSON（snapshot/heap/stack/profile/status/quit），错误 `error_detail` 复用诊断渲染；实测 `hello.wang` 查询与 `quit` 通过。
- `[implemented]` 官方 UI 库拆分方向：核心语言不内置 GUI；原生 UI/GPU 走独立 `wangui` 仓库，由 Wang 通过插件/宿主绑定调用，保持语言核心小体积。
- `[implemented]` 内置官方包：datetime / cron 编译进编译器与 VM（`crates/wang-core/stdlib/` + `builtin_packages.rs`），`import` 不需要 `wang.toml` 依赖；解释器 / native AOT / Wasm / `.wanglib` 共用；测试 7 + 5，AOT 示例与 `wang task test-builtin` 通过。
- `[implemented]` 外部官方库工作区：`libraries/` 下 6 个独立 Git 仓库（cli / redis / cache / mysql / guava / dborm），不是 submodule；主仓库只跟踪 `libraries/README.md`、`libraries/libraries.json`、`scripts/sync-libraries.ps1|sh`，`.gitignore` 用 `/libraries/*` 排除内容。`wang-datetime` / `wang-cron` 目录为冻结历史镜像，不再同步。
- `[implemented]` 外部官方库测试：cli 3、redis 3、mysql 3、cache 3、guava 6、dborm 6，合计 24 个库级测试通过；`build/lib-smoke` 用 path 依赖同时 import 5 个库并通过 `wang check`。
- `[implemented]` 外部官方库 AOT：cli / cache / redis / guava 的 smoke 均构建并运行通过；dborm 的 pool/session/SQL builder AOT 通过，wire driver 未实现；redis 真实 TCP mock 在 AOT 下输出 `PONG` / `bar` / `true`。内置 datetime / cron 的 AOT 示例与解释器输出逐行一致。
- `[implemented]` AOT 运行时补 `json.push`、`json.put` 与 `json.get/has` 的路径访问（`[0]`、`a.b`）；修复 `wang-redis` RESP 数组回复在 AOT 下报 `cannot read field [0] from List`。
- `[partial]` `wang-mysql`：SQL builder（SELECT/INSERT/UPDATE/DELETE、标识符/字符串转义、DSN）与协议地基；wire client 未实现。`net.tcp_recv` 返回 lossy UTF-8 `String`，MySQL 二进制握手/结果包需要 `bytes` 或 native host extension。
- `[implemented]` 官方库文档：新增 `docs/libraries.md`；双 README、AGENTS、PLAN 同步独立库目录、状态、同步脚本与 AOT 门禁。
- `[implemented]` 打包模式：`wang build --mode server|app|lib` 与 `build-bin --mode`；native 加 `WANG_MODE_*`、MSVC `/OPT:REF /OPT:ICF`、Unix `-s`；构建输出 `wang.pack.json`；`--mode lib` 复用 `.wanglib`。app 窗口/GPU 宿主仍 `[planned]`。
- `[implemented]` 打包元数据：native/wasm 写 `wang.pack.json`，`.wanglib` 写 `<stem>.pack.json`；`format = wang-pack/1`。
- `[implemented]` 文档/规格：新增 `docs/packaging.md`、`docs/pprof.md`、`docs/analysis.md`、`docs/self-check.md`、`openspec/specs/build-profiles/spec.md`、`openspec/specs/profiler/spec.md`、`openspec/specs/runtime-analysis/spec.md`；`tooling-lsp` CLI 表 14→16；`openspec/project.md` capability 24→29（新增 `stdlib-platform` 与 `aot-plugin-host` 目标契约）。
- `[implemented]` 双语 README：`README.md` 全英文，覆盖目标领域、设计原则、AOT + 热更插件目标、开放 Git 包、标准库、移动端合规与已知边界；`README-cn.md` 为完整中文版本。
- `[implemented]` 平台标准库：`uuid` v4/v7、`crypto`（SHA-256/512、HMAC-SHA-256、PBKDF2-HMAC-SHA-256、Base64、Hex）、`compress`（gzip/zlib Base64）、`http`（native 解释器 GET/POST + `http.serve` 阻塞式服务端）；解释器与 wasm 覆盖纯计算部分；AOT 已内置 uuid/crypto/compress 的 C++ 实现（compress 为 stored DEFLATE 往返），并支持 `http://` 的 `http.get`/`http.post`、`http.serve`、TCP/UDP 与 `ws://` WebSocket；`https://`/`wss://` 仍在代码生成阶段显式拒绝。
- `[implemented]` AOT 标准库落地：`wang2cpp_runtime.hpp` 内置 SHA-256/512、HMAC-SHA-256、Base64、Hex、UUID v4/v7；AOT 与解释器哈希向量逐字节一致。
- `[implemented]（擦除）` 用户自定义泛型：`class Box<T>` / `class Pair<T, U>` 与 `fn identity<T>` 解析、检查、解释器与 AOT 类型擦除跑通；约束/单态化仍 `[planned]`。
- `[implemented]` `http.serve(port, handler)`：native 解释器最小 HTTP/1.1 服务端，handler 收原始请求、返回响应；本机 18081 实测 200/`hello http`。
- `[planned]` AOT 宿主插件 ABI：AOT 二进制内嵌 VM 插件槽、`.wanglib` 装载/卸载、状态迁移与签名校验；当前 `.wanglib` 热替换只在解释器/宿主嵌入路径可用。
- `[partial]` 跨模块 `interface` 文档旧写法清理：`docs/interface.md`、`docs/language-reference.md`、`interfaces-contracts` spec 已统一为 `alias.Interface`；`::` 仅作为检查器兼容输入，不是推荐语法。
- `[implemented]` 自检修复：诊断 `-->` 路径去掉 Windows `\\?\` 前缀（UNC 保留）；`wang docker init` Dockerfile 按 `TARGETARCH` 选择 x86_64 / aarch64 musl 资产；`wang build-bin --mode lib` 显式拒绝并提示 `build-lib`；无标注数组字面量的数字字面量归一到 `int32` / `float64`，`[1,2,3]` 与 `[1,2.5,3]` 解释器/AOT 一致；注解读取支持 Java 风格 `value` 键映射首个位置参数。
- `[implemented]` 站点同步：首页补 `pprof` / `analysis` / `wangui` 卡片，docs 补“打包模式”“性能与线上分析”，状态表补四行；`site_smoke` 通过。
- **仍未完成**：GPU API / 桌面窗口宿主、移动端桥接编译/值编组、async 状态机、泛型约束/单态化、AOT TLS `https`/`wss`、HTTP 高层路由/streaming、自动 mock 生成、`wangui` 的 Wang 绑定、v0.1.1 发布；五个外部库已推送 GitHub `main` 与 tag（MySQL / DBORM 为 `v0.1.0-alpha.1`），`wang-cli` 已内置为 `import cli;`，`wang-mysql` 与 `wang-dborm` 的 wire client 仍为 `partial`。

### 已关闭的旧硬事实

- ~~`go` 仅是词法关键字未解析~~：已起步（基础实现），见上协程条目。
- ~~class 方法参数参与运算有 checker 缺陷~~：算术已可用，残余风险为缺回归测试，见上方法条目。
- ~~`build` / `test` / `task` 三子命令全是桩~~：`test` / `task` / `build-bin` / `build-lib` 均已可用；native AOT 与 wasm 打包均已打通。
- ~~AOT 只能 emit-cpp、编译/链接失败、缺 `w_meta_kind` / `w_meta_fields` 运行时符号~~：该描述已作废；native 链路完整出 exe 并跑通，见上 AOT 条目。

## 3. 版本里程碑

### v0.1（当前基线）

- **目标**：解释器跑通样例语言子集；包管理与清单链路可用；native AOT 出包；测试/task 有基础落点。
- **关键交付**：词法/语法/检查/解释链路；文件 + 包导入；JSON/YAML/容器/反射；native 网络；基础 CLI；native AOT 后端。
- **验收标准（当前实机可跑，已逐条复核）**：
  - `target\debug\wang.exe version` → 输出 `wang 0.1.0`。
  - `target\debug\wang.exe run examples\hello.wang` → 输出 `hello wang, total = 10`。
  - `target\debug\wang.exe run examples\tour.wang` → 输出 7 行：`Player(Neko, hp=100)`、`list len=5`、`wang score=100 hasGo=true`、`set len=2 hasA=true`、`queue front=1 len=2`、`json name=wang stars=5`、`yaml engine=wang`。
  - `target\debug\wang.exe check examples\hello.wang` → 输出 `ok: 1 module(s), 1 function(s), 0 struct(s)`。
  - `target\debug\wang.exe test examples\tests.wang -j 8` → 输出 `8 passed, 1 skipped, 0 failed, 9 total`。
  - `target\debug\wang.exe task --list` → 列出 check/build/format/format-rust/run/test 等任务（不再是 `fmt`）。
  - `target\debug\wang.exe build examples\tour.wang --target native -o dist` → 产出 `dist\tour.exe`；其输出与解释器 diff 为空。
  - 反例留档：`target\debug\wang.exe check .` 失败，报 `is not a Wang package: missing wang.toml or src/main.wang`（根目录非包，check 示例必须给文件路径）。
  - 编译门禁：`cargo check --all` 以稳定快照为准；并行编辑窗口内可能出现瞬时类型不匹配（见 R13），不据此判定主干编译不过。
  - `wang run examples\async.wang` → `player = Neko, score = 427` / `async/await ok`。
  - `wang build-lib examples\tour.wang -o dist\tour.wanglib` → `wanglib: wrote ...`；`wang run dist\tour.wanglib` → 打印 `[wanglib] installed tour v0.1.0 ...` 后 7 行输出。
  - `wang build-bin examples\hello.wang -o dist` → `wang2cpp: built dist\hello.exe`。
  - `wang build examples\hello.wang --target wasm -o dist\web` → `wang wasm: wrote dist\web (...)`，目录含 `index.html` / `wang_wasm.wasm` / `bundle.json`。
- **明确不属于 v0.1**：async 状态机与调度器、`.wanglib` 版本/签名与 ABI 校验、AOT 侧热更、泛型约束/单态化、LSP 服务端（见后续里程碑与 LX-17～LX-20）。

### v0.3：测试/热更进阶 + 协程调度完善 + 方法回归收口

- **目标**：补齐测试夹具与隔离；模块级增量热卸；协程从 1:1 线程基础走向结构化生命周期；方法回归测试入库；async 语法 + 同步语义落地；fmt 规范化。
- **关键交付**：
  - 方法回归测试入库；补方法重载与可见性规则；self 字段读写/返回类型闭环。
  - `testing.rs` 进阶：测试夹具、超时、分组、用例间隔离（独立 BufferHost、无端口/CWD 共享）。
  - `loader.rs` 按模块增量替换；hot var 状态重载后保留并上报 `reload_count`。
  - 协程调度完善：join、取消、共享状态同步、通道；在现有 1:1 线程模型上补结构化生命周期。
  - async 进阶：`async fn` 已落地（v0.1，同步求值）；本阶段补状态机骨架、任务句柄、错误传播，仍不引入调度器（LX-17）。
  - 全量 `rustfmt` 化，CI 加 `cargo fmt --all --check`。
- **验收标准（v0.3 起可用）**：
  - `cargo run -p wang-cli -- test examples\tests.wang -j 16` → 退出码 0，汇总 `N passed, 0 failed`；`-v` 可看到通过用例捕获输出；二次运行结果一致无竞态。
  - `cargo run -p wang-cli -- run examples\class.wang` → 稳定输出 `heal -> 120`、`buff -> 240`，无类型报错；对应回归用例入库。
  - `cargo run -p wang-cli -- run examples\coroutine.wang` → 两协程交错跑完退出，无死锁/panic；join/取消语义有对应用例。
  - async 用例：`async fn f() -> int { return 42; }` + `let v = await f();` → 输出 `42`；线程数探针/`os` 探针佐证未新增线程。
  - `cargo run -p wang-cli -- run -w examples\hot.wang`：修改源文件后进程内重载，`hot var` 值保留；两次重载间 `reload_count` 递增。
  - `cargo fmt --all --check` 退出码 0。

### v0.5：wasm 深化 + .wanglib 生产化 + task 收口

- **目标**：wasm 在浏览器/node 跑通样例并裁剪后端能力面；`.wanglib` 补版本/签名/ABI 校验，热替换达生产级；task 补齐显式路径参数与 Windows/Unix 命令兼容；序列化往返闭环。native AOT、wasm 打包、`.wanglib` 装载、build-bin/build-lib 已在 v0.1 打通，本里程碑做**加固与验收**，不再重复"能出产物"。
- **关键交付**：
  - wasm：浏览器侧加载器与错误/日志桥接；`net`/`ws`/`fs` 在 wasm 下统一返回 `unavailable on wasm` 诊断；`tour.wang` 三后端逐字节一致（LX-09）。
  - `.wanglib` 硬化：ABI 版本 + 校验和 + 依赖闭包校验；装载失败诊断归一；卸载后无新旧模块共存（LX-18）。
  - 构建入口：`build-bin` / `build-lib` 已在 v0.1 可用；本阶段补参数一致性与产物命名规则，`build --target` 与二者关系写实（LX-19）。
  - `tasks.rs`：显式 `--path`、`{{args}}` 替换、退出码透传、Windows/Unix 命令差异。
  - 序列化往返：Value ↔ JSON/YAML 双向一致，错误归一到诊断。
- **验收标准（v0.5 起可用）**：
  - `wang build examples\tour.wang --target wasm -o dist\web` + 浏览器/ node 加载 → 7 行输出与解释器逐字节一致。
  - `.wanglib` 验收：改业务模块 → `wang build-lib` → `wang run x.wanglib` 收到 `[wanglib] installed`，旧模块卸载、新逻辑生效；篡改 ABI 版本时装载被拒并给出明确诊断。
  - 构建入口验收：`wang build-bin examples\tour.wang -o dist` 出原生二进制；`wang build-lib examples\hello.wang -o dist\hello.wanglib` 出包；两者 `--help` 可见（已实测）。
  - `cargo run -p wang-cli -- task --list` → 列出全部任务；`task test` 顺序执行依赖拓扑内命令，退出码透传；可从任意子目录定位 `wang.tasks.toml`。
  - 序列化往返用例：JSON parse → stringify → parse 后字段值不变；YAML 同构。

### v0.8：三后端可用 + 热更生产化 + 体积基线

- **目标**：wasm 跑通样例；热更按模块替换达生产级；反射驱动引擎绑定；网络双后端边界清晰；建立 AOT 产物体积对照基线。
- **关键交付**：
  - wasm 面扩到 stdlib 子集（math/time/random/json/yaml），`net/ws/fs` 返回后端不可用诊断；产物体积优化（runtime 从 1142 KB 压向按需裁剪）。
  - 热更：模块卸载/替换/旧对象回收策略；全局状态一致性快照与恢复。
  - 反射元数据稳定导出，引擎侧按名字取类型/字段/方法并绑定 `extern fn`。
  - 并行测试覆盖 examples 全量；测试间隔离（独立 BufferHost、无端口冲突）。
  - 体积基线：同一功能 Wang AOT 产物与 Go 程序对照测量；体积目标接近 Go，靠简化语法实现，不靠砍泛型/反射。
- **验收标准（v0.8 起可用）**：
  - wasm 产物在 node/浏览器加载并执行 `tour.wang` → 7 行输出与解释器逐字节一致。
  - 热更场景：客户端常驻进程中改字段名/方法体，<200ms 内生效，hot var 状态保留，无悬空引用。
  - `cargo run -p wang-cli -- test -j 16 tests\cases\` 并行通过；二次运行结果一致（无竞态抖动）。
  - wasm 下调用 `net.tcp_connect` → 返回 `net unavailable on wasm` 类诊断，进程不 panic。
  - 体积测量：`(Get-Item dist\tour.exe).Length` 记录 Wang AOT 产物字节数；同功能 Go 程序 `go build -o tour-go.exe` 后记录字节数；两者比值记入基线文档，后续版本不得无依据上涨。

### v1.0：单语言三栈交付

- **目标**：样例游戏客户端（解释器 + 热更）与后端（native AOT）共享同一 Wang 代码；后端服务以业务模块热更为核心场景；工具链齐备；文档闭环。
- **关键交付**：
  - 完整语言子集冻结；三后端语义对齐测试矩阵。
  - LSP 骨架（跳转/补全/诊断）；VSCode 高亮已交付（`editors/vscode`），后续为 LSP 客户端与补全。
  - 包管理供应链校验（lock 校验和、缓存失效）；Windows 路径/编码全量兼容。
  - 后端运行时样例：TCP 监听 + JSON 协议 + 业务模块热更，`wang task` 启动，改模块后不停进程生效（LX-20）。
- **验收标准（v1.0）**：
  - 同一份样例业务代码：`wang build --target native` 出后端可执行文件，`wang run`（解释器）承载客户端热更，输出契约一致。
  - 后端示例：TCP 监听 + JSON 协议 + 业务模块热更；改业务模块后进程不停、新逻辑生效。
  - LSP：在编辑器中对 `.wang` 文件触发跳转到定义与诊断提示，响应 <1s。
  - §1 五条北极星标准全部可复现通过；体积对照达标；已知限制清单归档进 docs。

## 4. 架构分层图

```
[CLI]  crates/wang-cli/src/main.rs
  │     Command: run / check / format / build / build-bin / build-lib / test / task / new / get / add / clean / docker / version
  │     已交付: build-bin / build-lib（LX-19，`--help` 可见）
  ▼
[driver/build]  driver.rs
  │     Build { program: Arc<CheckedProject>, files: Vec<PathBuf>, root, name, single_file }
  ▼
[loader]  loader.rs  ──  manifest.rs: Project / wang.toml / wang.lock / 包缓存(WANG_HOME)
  │     Loaded { modules: Vec<ModuleUnit>, files, root }
  │     ModuleUnit { id, path, source: Arc<SourceFile>, ast: ModuleAst, aliases, package_root, is_dep }
  ▼
[parser]  parser.rs  ◄── lexer.rs: TokenKind / Span
  │     ModuleAst → Vec<Item> (Fn | Struct | Global | Import) → Stmt / ExprKind
  ▼
[checker]  checker.rs
  │     CheckedProject { modules: Vec<CheckedModule>, entry, types, resolutions,
  │                       functions, structs, interfaces, globals, reflection: Reflection }
  │     Reflection { types: Vec<MetaType>, functions: Vec<MetaFn>, globals: Vec<MetaGlobal> }
  ▼
[执行后端]
  ├── interp::Vm        解释器（preserve_hot / reload_count）         [implemented]
  ├── codegen::build_native   wang2cpp AOT  →  C++ 运行时(runtime/)    [implemented: native 打通]
  └── wasm_bundle::build_wasm wasm 模块 + JS 胶水 + runtime 内嵌        [implemented: 出 bundle]
  │     运行时值: value.rs::Value
  ▼
[host 抽象]  host.rs
  │     Host trait ── StdHost（stdio / 环境变量 / 参数）
  │               └─ BufferHost（测试捕获 / wasm 输出隔离）
  │     call_extern(name, args) → 引擎侧绑定协议
  ▼
[stdlib]  builtins.rs
  │     io · fs · os · json · yaml · math · time · random · reflect
  │     list / map / set / queue 构造与方法分派；str 解析方法
  └── net.rs: TCP / UDP（native, cfg(not wasm32)）；ws: tungstenite
```

## 5. 风险清单

| # | 风险 | 影响 | 概率 | 缓解 | 触发信号 |
|---|---|---|---|---|---|
| R1 | 解释器与 AOT/wasm 语义漂移（同一表达式三后端求值不同） | 三后端同构目标失败，业务代码无法跨端复用 | 中 | 先冻结语言子集与诊断口径；每个表达式/语句建三后端对齐用例；`CheckedProject` 作为唯一中间表示，后端只消费它 | 某用例仅在 interp 或仅在 AOT 通过；浮点/整数/字符串拼接结果不一致 |
| R2 | 引用计数 + 循环回收的暂停成本：trial-deletion 单次 O(live heap)，大堆上显式调用可能造成帧抖动；收集器不压缩、不移动对象 | 关键帧卡顿、堆碎片；高频分配场景仍可能堆积 | 中 | 减少热路径循环垃圾；显式 `gc.collect()` 放加载/切场景安全点；监控 4096 次分配自动清扫的耗时；推进值类型/所有权/arena 边界 | 帧内显式收集超过预算；长时间运行后堆槽位持续上涨；收集耗时随存活对象线性增长到不可接受 |
| R3 | 方法/泛型检查器缺陷残留（self 解析、重载归约、返回类型不闭环） | 编译期放过错误或误报，运行时类型错误 | 中 | 方法回归用例覆盖参数运算/比较/链式调用；方法签名在检查期一次性归约；禁止 interp 内做类型补救；重载与可见性规则走 spec | 方法体内算术/比较报错；`self.xxx` 解析不到；新写方法用例 checker 与 interp 结论不一致 |
| R4 | 热更时全局状态不一致（旧全局/旧模块/旧对象交错） | 热更后悬空引用、脏状态、崩溃 | 中 | 增量替换前快照 hot var；模块卸载时解绑方法与外部引用；重载失败回滚到上一个一致快照；`reload_count` 可观测 | 热更后偶发空引用；重载前后全局值不符；watch 进程重载后行为不确定 |
| R5 | wasm 下 `net`/`ws`/`fs` 不可用，后端能力被误当作可用 | wasm 产物在浏览器侧 panic 或行为未定义 | 高 | 后端能力面在 checker/装载期标注；wasm 后端桩函数统一返回 `unavailable on wasm` 诊断；stdlib 文档按后端标注 | wasm 构建期未报缺失；运行时调用网络接口抛 panic；fs 路径在 wasm 被触碰 |
| R6 | git 包供应链：tag 可变/被覆盖、缓存污染、无校验和 | 依赖拿到非预期版本，构建可复现性破坏 | 中 | `wang.lock` 记录 commit 哈希；下载后校验 commit 与 tag 指向一致；缓存按 git名-tag/commit 分目录；记录校验和 | lock 中 tag 与 commit 不匹配；同一 tag 重复克隆内容变化；缓存目录混入未声明来源 |
| R7 | Windows 路径/编码问题（反斜杠、大小写、非 ASCII 文件名、BOM/换行） | 包导入/缓存/输出在 Windows 下解析失败 | 中 | 路径一律走 `canonicalize` 与 `PathBuf`；源码与清单按 UTF-8 处理；测试覆盖中文目录名与空格路径 | 导入别名解析失败；缓存路径重复；非 ASCII 文件读取出乱码 |
| R8 | 多车道并行开发文件冲突（同一 `.rs` 多车道改，合并时互相覆盖） | 合并失败、回退返工、公共契约被私下改 | 高 | 公共契约文件清单化，变更走 spec 先行；独占目录/文件所有权登记在 §6；合并前跑 `cargo check --all` 与测试 | PR 改动集中在同一契约文件；跨车道 diff 重叠；本地构建通过但合并后编译失败 |
| R9 | 反射元数据与运行时不同步（注解/字段/方法名漂移） | 引擎绑定取类型/方法失败，反射调用失效 | 中 | 反射数据从 `CheckedProject` 单一来源生成；元数据变更必须同步 reflect 用例；Meta 结构升级走版本化 | `reflect.has/get` 与实际声明不符；字段注解读取为空；引擎侧按名查找失败 |
| R10 | 并行测试竞态（共享端口、全局状态、工作目录） | `wang test -j N` 结果抖动，偶发失败 | 中 | 每用例独立 `BufferHost`；网络用例用临时端口/回环；测试不依赖固定 CWD；失败重试两次复核 | 串行跑通过、并行跑偶发失败；两次并行运行结果不同；用例争抢同一端口 |
| R11 | 文档与源码漂移：状态标签随实现快速变化，文档落后于代码 | 规划/验收依据失真，把 planned 当 implemented | 中 | 所有状态带"截至时间 + 探测命令"；每轮开发后按 §8 维护规则刷新基线、里程碑勾选与车道状态；事实口径回写 `wang-facts.md` | 文档状态与实测输出不符；示例命令在当前构建上跑不出来；基线时间戳过期 |
| R12 | 半成品被当成成品：中间产物/未完成后端易被误报为可用。当前 native AOT、wasm 打包、`.wanglib` 装载、async 语法均已打通；剩余缺口为 async 状态机/调度器、`.wanglib` ABI 校验、wasm 浏览器 SDK | 里程碑虚高，后续集成基于不可用后端 | 中 | 验收必须"一条命令出可执行产物并跑通对应输出"才算通过；代码生成/解析中间产物单独标注；未完成后端不得计入同构验收 | 仅生成中间文件就宣称后端完成；链接/装载错误被忽略；演示用手工步骤绕过 CLI 链路 |
| R13 | 源码在并行编辑窗口内短暂不可编译（如 `codegen.rs` 内 usize/u32 瞬时不匹配） | 门禁误判主干损坏，或把瞬时状态写进规划 | 低 | 编译门禁以稳定快照为准；单次 `cargo check` 失败先确认是否处于他人编辑窗口；不在 PLAN 里写"编译不过"，待快照稳定后复核 | 单次 check 报错但主干快照通过；同一文件前后两次 check 结果不一致；错误集中在正在编辑的模块 |
| R14 | async 状态机跨热更版本失效：旧协程/任务续接到新版本状态机，状态错位或崩溃 | 热更后异步任务异常、挂起或结果错误 | 中 | 状态机带版本号；大版本不兼容时降级为同步求值并告警；热更边界上不跨版本续接不可序列化的continuation；用例覆盖热更前后 await 续跑 | 热更后 `await` 续跑抛错；任务挂起不返回；新旧状态机字段布局错位 |
| R15 | `.wanglib` ABI 不兼容装载：字段/方法/布局变化后旧实例绑定新模块 | 装载后类型错位、调用失败、脏状态 | 中 | `.wanglib` 带 ABI 版本与校验和；装载前校验，不兼容则拒绝并报明确诊断；卸载旧模块后全量接管，不留共存绑定 | 装载报 ABI 版本不符；旧对象方法分派到新模块；字段读取错位 |
| R16 | 体积目标被语法糖拖大：反射、注解、语法糖膨胀 AOT 产物 | 后端/客户端产物超标，违背"接近 Go"目标 | 中 | 建体积回归基线（R 节 v0.8 测量命令）；按功能裁剪未使用元数据；禁止靠砍泛型/反射换体积；每版对比基线 | AOT 产物相对 Go 对照持续上涨；未引用的反射/注解被打入产物 |

## 6. 并行开发车道（32 条：①–⑳ 保留，新增 ㉑–㉜；并发上限 16）

**公共契约文件**（不得被单车道独占；变更必须先写/改 spec，串行排队）：`ast.rs`、`parser.rs`、`checker.rs`、`builtins.rs`、`manifest.rs`、`lib.rs`（模块注册表）、`main.rs`（CLI 命令接线）。其余文件按下表独占。

| 编号 | 名称 | 范围 | 独占文件所有权 | 依赖前置 | 交付物 | 当前状态（截至 2026-12-07） | 验收命令 / 可观察输出 |
|---|---|---|---|---|---|---|---|
| LX-01 | 语法与 parser | 词法、AST 节点、顶层项/成员/语句/表达式解析与错误文案 | `lexer.rs`、`ast.rs`；`parser.rs`（契约） | 无 | 语法规则与 AST 节点规范 | 进行中；`go` / `interface` / `as` 已接线；已支持泛型函数语法与擦除执行；待办：类型参数约束与错误文案统一 | `cargo check -p wang-core` 退出 0；`target\debug\wang.exe run examples\tour.wang` 输出 7 行 |
| LX-02 | 类型检查器 | 符号解析、类型归约、诊断、类型环境 | `types.rs`、`source.rs`；`checker.rs`（契约） | LX-01 | 检查期拦截类型错误；`CheckedProject` 稳定结构 | 进行中；基础检查通过；待办：方法重载/可见性归约 | `target\debug\wang.exe check examples\hello.wang` 输出 `ok: 1 module(s)...`；类型不匹配在 checker 期报错而非运行时 |
| LX-03 | class 方法与 self | 方法签名归约、self 绑定、参数运算/比较/返回类型闭环 | 无独占文件（跨 `checker.rs`/`interp.rs`，走契约排队） | LX-02、LX-05 | 方法体参数运算正确；self 字段读写闭环 | 已实现；`dbl=8`、`add=3`，`class.wang` 输出 `heal -> 120`、`buff -> 240`；回归测试 `class_methods_dispatch_with_field_mutation` 已入库 | `wang run examples\class.wang` → `heal -> 120`、`buff -> 240`，无类型报错 |
| LX-04 | 协程 go | `go f(args)` 解析、1:1 线程调度、协程隔离、生命周期原语 | 无独占文件（`interp.rs` 协程段，与 LX-05 排队） | LX-02、LX-05 | 协程执行模型与结构化生命周期 | 已起步（基础实现）；`go worker("hi")` 实测输出，1:1 OS 线程、每协程独立 VM；待办：join、取消、共享状态同步、通道 | `cargo run -p wang-cli -- run examples\coroutine.wang` → 两协程交错跑完退出，无死锁/panic |
| LX-05 | 解释器 VM | 帧/作用域/调用栈/控制流/Value 求值分派 | `interp.rs` | LX-02 | 可执行后端 MVP；求值与检查结论一致 | 已起步；hello/tour/coroutine 跑通 | `target\debug\wang.exe run examples\hello.wang` → `hello wang, total = 10`；tour 7 行 |
| LX-06 | hot reload 与模块热卸 | 整包模块卸载/装载、hot var 保留、重载计数、旧对象回收 | `loader.rs` | LX-05 | 模块级热更；状态快照与恢复 | 已实现运行中替换（`--watch`：后台 watcher 200ms 检测 → 发布新 program → 每条语句安全点接管 → 整工程 `load(new, true)` 回卷顶层重启 `main`，hot var 保留、非 hot 全局重置）；`.wanglib` 已实现整包卸载旧模块 + 装载新模块；待办：按单 module 增量 AST 替换 | `wang run x.wang --watch` 运行中改文件 → stdout 出现新代码输出 + stderr `[wang] published new program (N module(s)) in X ms`；`wanglib_reload_unloads_old_module_code` 通过 |
| LX-07 | wang2cpp AOT | `CheckedProject` → C++ 代码翻译、声明/表达式/控制流输出 | `codegen.rs` | LX-02、LX-08 | native 代码生成器 | 已打通；`--target native` 完整编译出 exe 并跑通 tour/hello/class/coroutine | `wang build examples\tour.wang --target native -o dist` 产出 `tour.exe`；输出与解释器 diff 为空 |
| LX-08 | C++ 运行时 | 值类型、Host 绑定、内存管理、对外 C ABI | `crates/wang-core/runtime/`（独占目录，新增 `.h/.cpp`） | 无 | 可被 AOT 链接的 C++ 运行时静态库 | 已随 AOT 打通；待办：运行时接口稳定化与补测试 | runtime 目录独立编译通过；被 LX-07 产物链接后无未定义符号 |
| LX-09 | wasm 目标 | `CheckedProject` → wasm 模块、JS 胶水、后端能力裁剪 | `wasm_bundle.rs`、`crates/wang-wasm/src/lib.rs` | LX-02 | wasm 构建后端 | 已打通；`--target wasm` 出 `index.html`/`wang_wasm.wasm`/`bundle.json`（runtime 1142 KB），C ABI 已导出；待办：浏览器侧 SDK、能力裁剪、体积优化 | `wang build examples\hello.wang --target wasm -o dist\web` → `wang wasm: wrote ...`；目录三件套存在 |
| LX-10 | stdlib 网络 | TCP/UDP/WS 生命周期、超时、错误归一；wasm 桩面 | `net.rs` | LX-05 | 可靠 native 网络后端；后端边界诊断 | 已起步；native TCP/UDP/WS 可用；wasm 桩面未做 | native 回环自测：listen→connect→send→recv 往返一致；wasm 调用返回 `net unavailable on wasm` |
| LX-11 | 序列化 JSON/YAML | Value ↔ JSON/YAML 往返、类型转换、错误诊断 | `value.rs`；`builtins.rs` 中 json/yaml 段（契约） | LX-02 | 双向序列化与 roundtrip 用例 | 已起步；json/yaml 解析通过；往返 roundtrip 用例待补 | tour 的 json/yaml 两行通过；parse→stringify→parse 字段值不变 |
| LX-12 | 打包与 git registry | 依赖解析、lock 写入、缓存布局、校验和、path canonicalize | `manifest.rs`（契约） | 无 | 可复现的包装载链路 | 已起步；get/add/lock 可用；校验和/缓存失效待补 | `wang get` 递归解析并写 `wang.lock`；path 依赖经 `canonicalize`；重复别名报 `duplicate import alias` |
| LX-13 | 并行测试 runner | `@test` 发现、`-j` 并发、BufferHost 捕获、filter/verbose、隔离 | `testing.rs` | LX-05 | 并行测试执行器 | 已实现基础；实测 `8 passed, 1 skipped, 0 failed, 9 total`；待办：夹具/超时/分组/用例隔离 | `wang test -j 16 tests\cases\` 退出 0，汇总 `N passed, 0 failed`；`-v` 打印通过用例捕获输出 |
| LX-14 | task runner | `wang.tasks.toml` 解析、依赖拓扑、`{{vars}}`/`{{args}}` 替换、退出码 | `tasks.rs` | 无（CLI 接线经 LX-16 排队） | Taskfile 式任务入口 | 已实现基础；`--list`、拓扑、`{{vars}}` 展开可用；可从任意子目录向上定位；待办：显式 `--path`、Windows/Unix 命令兼容 | `wang task --list` 列出任务；`wang task test` 执行命令并透传退出码；任意子目录可定位任务文件 |
| LX-15 | 反射/注解与引擎运行时 | MetaType/MetaFn/MetaGlobal 稳定导出、extern 绑定协议、注解读取 | `host.rs`；`checker.rs` reflection 段（契约） | LX-02 | 引擎可按名绑定类型/方法/全局 | 已起步；`reflect.kind/fields/annotations/has/get` 调用通过；引擎 extern 绑定协议待补 | `reflect.kind/fields/annotations/has/get` 调用通过；外部 Host 可 `call_extern` 绑定并回调 |
| LX-16 | 工具链 | CLI 子命令接线、`wang format` 规范、LSP 骨架、VSCode 高亮/配置 | `crates/wang-cli/src/main.rs`（契约）；`editors/vscode/`（独占目录，已交付 TextMate 高亮 + language-configuration）；未来独立 lsp crate | LX-01、LX-02 | 命令行体验、格式化、编辑器支持 | VSCode 高亮已交付（含 interface/implements、async/await）；`wang format` 已交付，禁止 `fmt` 缩写；LSP 待办 | `wang format examples --check` → `0 formatted`；`wang --help` 列出全部子命令；LSP 诊断/跳转响应 <1s |
| LX-17 | async/await + 内存模型 | 参照 C# ETTask 与 Rust Future；无 GC、可池化、零分配异步；值类型 + 所有权/借用 + 显式堆/arena；`Rc<RefCell>` + 循环回收为当前实现，禁止宣称 tracing GC | 无独占文件（`ast.rs`/`parser.rs`/`checker.rs`/`interp.rs` 契约段排队） | LX-02、LX-05 | `openspec/specs/async-await`、`openspec/specs/gc-memory`、`openspec/specs/ownership-memory` | 语法 + 确定性同步求值已实现（`async fn` 含类内方法、嵌套 `await`、`async fn main`）；引用计数 + trial-deletion 循环回收已实现；状态机/调度器/池化/取消、所有权/arena `[planned]` | `wang run examples\async.wang` → `player = Neko, score = 427` + `async/await ok`；`wang run examples\gc.wang` → `reachable collected=0` / `cycle collected=2`；非 async 内 `await` 报 `await is only allowed inside an async fn` |
| LX-18 | `.wanglib` 包与整模块热更 | `.wanglib` 业务代码热更/解释执行；装载语义 = 卸载旧模块 + 装载新模块，新代码完全接管；不做 C# partial 式局部替换 | 无独占文件（`loader.rs`/`manifest.rs` 契约段排队）；`wanglib.rs` 已有 pack/open | LX-06、LX-12 | `.wanglib` 格式定义；装载/卸载协议；ABI 版本与校验 | 打包 + 装载 + 监听替换 + 整包卸载/装载已实现（源码归档，非二进制）；回归测试断言旧模块函数消失、新模块函数可用、hot var 保留；ABI 版本/校验和/依赖闭包 `[planned]` | `wang build-lib examples\tour.wang -o dist\tour.wanglib` → `wanglib: wrote ...`；`wang run dist\tour.wanglib` → `[wanglib] installed tour v0.1.0 ...` + 7 行输出；`cargo test -p wang-core --test language wanglib_reload_unloads_old_module_code` |
| LX-19 | build-bin / build-lib 构建入口 | `wang build-bin` → 原生二进制；`wang build-lib` → `.wanglib`；`wang build` 保留 `--target native\|wasm` 分流 | `crates/wang-cli/src/main.rs` | LX-07、LX-18 | 三条 CLI 入口与产物分流 | 已实现；`--help` 已列出 `build-bin`/`build-lib` | `wang build-bin examples\hello.wang -o dist` → `wang2cpp: built dist\hello.exe`；`wang build-lib examples\tour.wang -o dist\t.wanglib` → `wanglib: wrote ...` |
| LX-20 | 后端运行时（服务端侧） | 客户端 + 后端同语言；后端以业务模块热更为核心场景；体积目标接近 Go（靠简化语法，不靠砍泛型/反射） | 无独占文件（`net.rs`/`builtins.rs`/`loader.rs` 横切） | LX-10、LX-11、LX-18 | 后端服务示例骨架；热更接入点 | `[partial]`；TCP/UDP 与 `.wanglib` 热替换链路已通，尚未提供完整后端示例工程 | 后端示例：TCP 监听 + JSON 协议 + 业务模块热更；`wang task` 启动，改模块后不停进程生效 |
| LX-21 | 官网与静态站 | 首页、文档、playground、下载版本选择器、GitHub/镜像测速、版本回滚 UI | `site/`（独占目录）、`scripts/build-site.ps1`、`scripts/deploy-site.ps1`、`deploy/cloudflare.config.ts`、`tests/site_smoke.mjs` | 无 | `wang.neko233.com` 静态站与 Cloudflare Workers 静态资产 | `[implemented]`；线上首页/docs/playground/404 已通过，下载区已读到 `v0.1.0` | `node tests/site_smoke.mjs`；`.\scripts\deploy-site.ps1`；浏览器打开 `https://wang.neko233.com` |
| LX-22 | 安装器与分发 | Windows/macOS/Linux 安装、升级、保留版本目录、回滚、SHA256、镜像 | `scripts/install.ps1`、`scripts/install.sh`、`docs/install.md` | LX-21 | 三平台安装脚本与 Release 资产契约 | `[implemented]`；`Verify Release` 三平台 CI 实跑安装并运行，Windows junction 回滚通过 | `install.ps1 -List` / `-Use v0.1.0`；`install.sh --list` / `--use v0.1.0`；`gh workflow run verify-release.yml` |
| LX-23 | 交叉编译与发布 | musl 静态 Linux、macOS 双架构、Windows x64/ARM64 MSVC、draft release、体积门禁 | `.github/workflows/release.yml`、`.cargo/config.toml`、`rust-toolchain.toml`、`docs/cross-compilation.md` | LX-19、LX-22 | 六目标产物 + SHA256SUMS + draft release | `[implemented]`；`v0.1.0` 五个平台 job 全绿并发布；Windows ARM64 已入矩阵待 v0.1.1 验证 | `git tag vX.Y.Z` 后六目标 job 全绿；`file` 验证 `statically linked`/`static-pie linked` |
| LX-24 | 后端热更示例 | 长驻 TCP 服务 + JSON 协议 + `.wanglib` 业务模块运行中替换 + 旧版本回滚 | `examples/server/`（独占目录）、`docs/backend-hot-reload.md` | LX-18、LX-20 | 可复跑的后端热更样例与命令 | `[planned]`；v0.1 不阻塞发布 | `wang run examples/server/app.wanglib --watch`，替换归档后连接不断、hot var 保留 |
| LX-25 | interface 契约 | `interface` 声明、`implements`、签名校验、解释器/AOT 动态分派 | 无独占（`lexer.rs`/`parser.rs`/`ast.rs`/`checker.rs`/`interp.rs`/`codegen.rs` 契约段排队） | LX-02 | 名义接口与运行时多态 | `[implemented]`；`examples/interface.wang` 解释器与 AOT 输出一致；dispatch / 缺方法 / `List<Shape>` 回归覆盖 | `wang run examples\interface.wang`；AOT 同输出；缺方法编译失败 |
| LX-26 | 官方日志 | `log` 命名空间、级别过滤、结构化字段、JSON Lines、滚动文件；native/AOT/wasm 平台面 | `logging.rs`（独占）、`wang2cpp_runtime.hpp`（AOT 段契约排队） | LX-04 | 官方日志一等能力 | `[implemented]`；native 与 AOT 文件/console 已实测，wasm console | `wang run examples\logging.wang`；AOT 同输出；滚动测试 |
| LX-27 | 容器工作流 | `wang docker init/build/run`、多阶段 Dockerfile、`.dockerignore` | `wang-cli/src/main.rs`（契约排队）、`docs/docker.md` | LX-19 | 服务端容器交付 | `[partial]`；init 实测，build/run 因本机无 Docker 未实测 | `wang docker init`；有 Docker 主机上 `docker build`/`docker run` |
| LX-28 | 移动端热更 | `.wanglib` target 标记、Android/iOS 宿主契约、平台合规边界 | `wanglib.rs`（契约排队）、`docs/mobile-hot-update.md` | LX-18 | App 业务代码热替换 | `[partial]`；target 元数据 + `mobile/` 桥接源码已通，NDK/Xcode 编译与值编组待补 | `build-lib --target android\|ios`；归档头含 target；未知 target 报错 |
| LX-29 | 可观测性 | `wang pprof` inclusive 调用表；`wang analysis` 堆槽位/栈/profile/错误快照；TCP NDJSON 供 agent 流式读取 | `profiler.rs`、`analysis.rs`、`docs/pprof.md`、`docs/analysis.md`、`openspec/specs/profiler/`、`openspec/specs/runtime-analysis/` | LX-05 | 解释器性能与线上诊断 | `[implemented]` 基础版；AOT/wasm 未插桩，heap 只有存活槽位数，不是字节/RSS | `wang pprof examples\tour.wang --json`；`wang analysis examples\hello.wang --json`；`--serve` 查询 `status/heap/quit` |
| LX-30 | 构建 profile | server / app / lib 三种交付模式、`WANG_MODE_*`、`wang.pack.json`、链接裁剪 | `codegen.rs` 的 `BuildMode`、`crates/wang-cli/src/main.rs`（契约排队） | LX-07、LX-19 | 场景化产物与可追溯打包元数据 | `[implemented]`；app 仍是控制台程序，窗口/GPU 宿主 `[planned]`；`build-bin --mode lib` 已拒绝 | server/app 产物输出一致；`wang.pack.json` 的 mode/target 正确；`build --mode lib` 出 `.wanglib` |
| LX-31 | wangui 原生 UI | mygo 思想的独立 UI/framebuffer 库；窗口、矩形、文本、按钮、纵向堆叠；三平台 CI | `github.com/neko233-com/wangui`（独立仓库，不占 wang 文件所有权） | 无（与 LX-16 解耦） | Wang 官方 UI 宿主库 | `[partial]`；Rust 库 + demo + 截图 + 三平台 CI success（run 47682596737）已通；Wang 绑定、布局引擎、输入控件、wgpu 未实现 | `cargo test` / `cargo build --example demo --release`；CI 三平台 success |
| LX-32 | 第三方库生态（后端优先） | Postgres 驱动、Hibernate 风格 ORM、MongoDB、Kafka client、NATS/RabbitMQ、ES/ClickHouse；每个库独立 Git 仓库 | `docs/library-roadmap.md`（独占文档）、`libraries/libraries.json`；各库目录归各自仓库 | LX-10（网络）、LX-15（反射）；二进制协议另需 B1 hex 传输 | 可独立 clone、解释器/AOT 双通的后端库 | `[planned]`；现有 11 库已交付（74 tests，AOT 全绿）；下一批按路线图 W1–W8 推进，前置为 `net.tcp_*_hex` 与 `reflect.new`/`field_set` | `wang task test-libraries`；`wang task aot-libraries`；每个库独立 repo + tag + README 状态

### 车道依赖顺序与调度规则

**有向依赖序**（上游先完成，下游才可入队）：

- 基础链：LX-01 → LX-02 → LX-05。
- 方法/协程横切：LX-03、LX-04 依赖 LX-02、LX-05。
- 执行后端分支：LX-05 → LX-06（热更）；LX-02 + LX-08 → LX-07（AOT，已打通）；LX-02 → LX-09（wasm）。
- 横切：LX-10/LX-11/LX-15 依赖 LX-02；LX-13 依赖 LX-05；LX-12、LX-14 可先行；LX-16 贯穿，接线变更统一排队。
- 新增车道入队条件：
  - LX-17：依赖 LX-02、LX-05 完成后入队；第一段（语法 + 同步语义）不依赖状态机。
  - LX-18：依赖 LX-06（模块热卸）与 LX-12（打包）完成后入队。
  - LX-29：依赖 LX-05；AOT 插桩需等 LX-07 稳定后再入队。
  - LX-30：依赖 LX-07、LX-19；app 窗口宿主等 LX-31 绑定就绪。
  - LX-31：独立仓库，可与 LX-16 并行；Wang 绑定需等宿主 C ABI 定稿。
  - LX-19：依赖 LX-07（wang2cpp）与 LX-18（wanglib 格式）完成后入队。
  - LX-20：依赖 LX-10（网络）、LX-11（序列化）、LX-18（wanglib 热更）完成后入队。
  - LX-25：依赖 LX-02（类型系统）完成后入队；接口分派必须同时过解释器与 AOT。
  - LX-26：依赖 LX-04（运行时）与 LX-07（AOT）完成后入队。
  - LX-27：依赖 LX-19（构建入口）完成后入队；容器构建验证需要 Docker 主机。
  - LX-28：依赖 LX-18（wanglib 格式）完成后入队；宿主桥接由应用侧集成。
  - LX-32：外部库生态，仓库独立，随时可与主线并行；二进制协议库（Kafka/Mongo/RabbitMQ）先做 B1 `net.tcp_*_hex`，ORM 先做 B2 `reflect.new`/`field_set`；两者属 LX-10/LX-15 的契约改动，需 spec 排队。

**调度规则**：并发上限 16 个 sub agent；共 32 条车道排队执行。每轮只调度"依赖全部完成且无契约冲突"的就绪车道；超出 16 并发上限时，未入队车道在队列等待空位；契约文件相关改动串行排队，不占用并发额度做并行修改。16 路并行是上限，不是必须凑满；发布收口阶段只允许单线程复核。

## 7. 并行执行协议

### 车道切分

1. 按 §6 表认领车道；每车道一个 sub agent，只动自己独占文件；契约文件改动一律不直接提交。
2. 新文件必须落在车道独占目录内（如 LX-08 的 `runtime/`、LX-16 的 `editors/vscode/`）；确需在他人目录加文件，先在本文件 §6 登记所有权。
3. 契约文件（`ast/parser/checker/builtins/manifest/lib/main.rs`）走 spec 先行：先在 `openspec/specs/<capability>/` 改规格 → 评审通过 → 再改代码；变更串行排队，禁止两个车道同时改同一契约文件。

### 合并前检查清单

每车道提交前、合并主干前各跑一遍：

- `cargo check --all` 退出码 0（以稳定快照为准；编辑窗口内的瞬时失败按 R13 处理）。
- `cargo test -p wang-core` 退出码 0；改语言语义时追加 `wang test examples\tests.wang -j 8`。
- `cargo fmt --all --check` 当前非门禁（源码尚未 rustfmt 化）；先记录存量 warning，完成格式化后单独提交再收紧。
- `node tests\site_smoke.mjs` 通过；改 `site/` 时首页/docs/playground 本地 HTTP 无 404。
- 文档同步：语言子集/stdlib 函数表/示例与实现一致；事实口径回写 `PLAN.md` §2 与对应 spec。
- spec 同步：涉及契约变更的，`openspec/changes/` 提案任务已拆解，`openspec/specs/` 已合并。
- 禁区复核：未在 `tests/` 下新建 `.wang`；车道内不擅自 `git push` / 打 tag；发布按 `AGENTS.md` draft release 流程。
- 语义对齐：新增表达式/语句必须在 interp 与目标后端口径一致（R1）。

### 冲突处理

- 同一契约文件出现并行改动：后到者回退，基于最新 spec 重做；不得在分支内私补契约结构。
- 跨车道接口（如 checker 给 interp/AOT 的 `CheckedProject` 字段）变更必须升版本标记，两侧同时改。

## 8. 维护规则

每轮开发完成后必须更新本文件，更新范围：

- §2 当前基线：把本轮从 `[planned]` → `[partial]` / `[implemented]` 的条目改写，附依据文件；已关闭的旧事实在此显式标注关闭。
- §3 里程碑勾选：对应验收项标记通过/未通过，记录实机输出；未达成项不得提前勾掉。
- §5 风险表：新增风险、概率/影响调整、已关闭风险写明关闭依据与触发信号复核结果。
- §6 车道状态：更新各车道 `未起步 / 已起步 / 已实现基础 / 进行中 / 阻塞 / 完成`，阻塞原因与解除条件写在备注。

**每轮更新必须刷新"截至时间"，并复跑四条探测命令留档**：

1. `wang run examples\tour.wang` → 期望 7 行（与 §3 v0.1 清单一致）。
2. `wang test examples\tests.wang -j 8` → 期望 `N passed, 0 failed`。
3. `wang build --target native examples\tour.wang -o dist` → 期望产出可执行文件，且输出与解释器 diff 为空。
4. `wang task --list` → 期望列出全部已注册任务。

### 更新模板（每轮追加到文末"更新记录"）

```markdown
## 更新记录

### R<n> — YYYY-MM-DD HH:MM（基线时间）
- 参与车道: LX-xx, LX-yy
- §2 基线变更: <哪几条状态标签变更，依据文件>
- §3 里程碑: <v0.x 验收项 ✅/⬜，实机输出摘要>
- §5 风险: <新增 / 降级 / 关闭的风险编号与理由>
- §6 车道状态: <LX-xx: 未起步/已起步/已实现基础/进行中/阻塞/完成；阻塞原因、解除条件>
- 探测命令留档:
  - wang run examples\tour.wang → <输出摘要>
  - wang test examples\tests.wang -j 8 → <passed/failed 摘要>
  - wang build --target native examples\tour.wang -o dist → <产物摘要，diff 是否为空>
  - wang task --list → <任务清单摘要>
- 合并前检查: cargo check --all ⬜ / cargo test -p wang-core ⬜ /
  node tests\site_smoke.mjs ⬜ / 文档同步 ⬜ / spec 同步 ⬜
- 遗留问题: <未完成项与下一轮交接>
```

## 9. 与 OpenSpec 的配合

目录约定（`openspec/`）：

- `openspec/changes/<change-id>/proposal.md`：提案，讲清动机、影响范围、后端兼容性。
- `openspec/changes/<change-id>/tasks.md`：任务拆解，逐条映射到 §6 车道。
- `openspec/changes/<change-id>/design.md`：设计取舍、数据结构、向后兼容决策（可选）。
- `openspec/specs/<capability>/spec.md`：已冻结的能力规格（语言核心、检查器、装载、stdlib、网络、反射、工具链、async-await、ownership-memory 等）。

流程：

1. **提案**：新能力先建 `changes/v0-1-foundation`（或后续 `changes/<id>`），写 proposal + tasks；任务必须可映射到车道编号。
2. **任务**：tasks.md 每条标注负责车道、依赖前置、验收命令；契约改动在 proposal 里说明对 `specs/` 的影响。
3. **实现**：按 §7 并行协议开发；实现过程中 spec 与代码不一致时，以 spec 先行修订为准。
4. **归档**：change 全部验收通过后，把落地的规格合并进对应 `specs/<capability>/spec.md`，change 移入 `openspec/changes/archive/`；被取代的旧规格在归档记录里标注废弃原因。

关系：`changes/` 描述"将要改什么"，`specs/` 描述"当前是什么"；本 PLAN.md 是路线图与执行编排，OpenSpec 是规格与变更留痕，三者口径必须一致。

## 10. 发布节奏与官网（硬约束）

发布不是开发完成的自动动作，而是独立的收口阶段。顺序固定：

1. 代码门禁：`cargo check --workspace`、`cargo test --workspace`、AOT diff、Wasm Node 冒烟、`wang test -j 8` 全绿。
2. 文档门禁：README / AGENTS / PLAN / docs / OpenSpec 状态一致，`[planned]` 不得写成已可用。
3. 站点门禁：`node tests/site_smoke.mjs`，本地 HTTP 检查首页、docs、playground；下载选择器能读取 Release。
4. 安装器门禁：Windows / macOS / Linux 各装一次，`-List` / `-Use` 回滚成功，SHA256 校验通过。
5. 打 tag：release workflow 只产出 draft release；六目标（v0.1.0 为五平台） + `SHA256SUMS` + 安装脚本齐全。
6. 人工发布：draft 核对通过后才 publish；官网下载区随后自动出现新版本与旧版本。
7. 回滚：安装器切旧版本，或撤回 release 后重打 tag；已发布资产禁止覆盖。

官网部署只允许 `cf` CLI（Cloudflare 官方 CLI），禁止 wrangler。cf 1.0 已移除 legacy Pages 的 `pages deploy`，静态站走 assets-only Worker：`.\scripts\deploy-site.ps1` 或 `cf deploy wang`，配置 `deploy/cloudflare.config.ts`。域名 `wang.neko233.com`，源码 `site/`。每次发布后必须验证线上首页、docs、playground 与下载链接，不以本地通过代替线上。发布后执行 `gh workflow run verify-release.yml -f tag=vX.Y.Z`，三平台下载、校验、安装与运行必须全绿。
