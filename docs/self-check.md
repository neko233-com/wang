# 2026-12-07 深度自检（历史记录）

> 以下命令与结果只属于当时的版本。现行构建默认严格 Cranelift，显式 VM 才打包解释器；旧 C++ 入口不可用。见[当前构建和迁移](aot.md)。

> 目的：用可复现命令核对仓库声明与实机行为，找出文档、站点、CLI 与后端的偏差。
> 口径：解释器是语义基准；AOT 与 Wasm 必须对齐解释器。状态标签仍按 `openspec/project.md`。

## 1. 结论

本轮自检没有发现会阻塞解释器、AOT、Wasm、`.wanglib`、`pprof`、`analysis` 或 server/app/lib 打包的回归。发现并修复了七个实际问题：

1. **Windows 诊断路径带 `\\?\` 前缀**：`wang check` 的 `-->` 行现在输出 `C:\...`，不会是 `\\?\C:\...`；UNC 路径保留为 `\\server\share`。
2. **`wang docker init` 的 Dockerfile 只拉 x86_64**：加入 Docker `TARGETARCH` 分支，`arm64` 自动拉 `aarch64-unknown-linux-musl`。
3. **`wang build-bin --mode lib` 静默产出 `.wanglib`**：现在显式拒绝，并提示改用 `build-lib`；`build --mode lib` 仍保留。
4. **无类型标注数组字面量无法统一数字字面量**：`let xs = [1, 2, 3]` 之前被推断成 `Array<1>` 并报 `expected 1, found 2`；现在同类型整数/浮点字面量会归一到 `int` / `float64`，混合 `[1, 2.5]` 归一到 `float64`，解释器与 AOT 输出一致。新增回归 `untyped_array_literals_unify_integer_and_float_elements`。
5. **注解位置参数只能用 `"0"` 读取**：Java 风格 `@route("/player")` 现在可用 `Reflect.Get("Player", "route", "value")` 读取；带命名 `value` 时仍优先命名参数。新增回归 `annotation_positional_value_is_readable_as_value`。
6. **`wang analysis` 长驻业务堆计数长期为 0**：`live_slots` 之前只在 `Vm::invoke` 每 128 次刷新，主循环只调用 builtin 时永远不刷新。现在启用 analysis 后每 16 条语句采样一次堆槽位；`examples` 的 1000 次 push 探针可从 `0` 变为 `1`（槽位数，不是元素数）。
7. **`uuid` 引入 `wasm-bindgen` 依赖，破坏独立 wasm 运行时**：改为使用 VM 自带的 `random_u64` 生成 UUID 字节，移除 `uuid` crate；wasm bundle 不再出现 `__wbindgen_placeholder__` 导入，Node 冒烟恢复。

本轮同时拆分构建入口：`wang build-cpp` 专指 wang2cpp → C++ → 原生二进制；`wang build-bin` 改为复制执行运行时并追加 `.wanglib` + trailer 的快速自包含包，不再调用 wang2cpp 或 C++ 编译器。`build-bin` 当前执行模型仍是 VM，性能边界已在 README、`docs/aot.md`、`docs/packages.md` 与本文件标注。

站点同时补上了 `wang pprof`、`wang analysis`、server/app/lib 打包模式、独立 `wangui` 仓库入口、UUID/密码学/压缩/HTTP 标准库卡片，以及 AOT 宿主插件（内嵌 `wang_host`、单文件产物）说明。

本轮另落地：AOT 内置 `uuid`/`crypto`（SHA-256/512、HMAC、PBKDF2、Base64、Hex）并与解释器向量对比；`class Box<T>` / `Pair<T, U>` 泛型类在解释器与 AOT 按类型擦除跑通；AOT `Http.Serve`、TCP/UDP、WebSocket `ws://`、泛型函数、PBKDF2 与 HTTP 路由 helper 已实机验证。

## 2. 实机结果

| 检查 | 命令 | 结果 |
|---|---|---|
| workspace 编译 | `cargo check --workspace` | 通过 |
| 全部测试 | `cargo test --workspace` | 通过；workspace 共 59 个测试 |
| 格式化 | `wang format . --check` | `53 file(s) checked, 0 formatted` |
| 示例检查 | `wang check` 逐个跑 `examples/**/*.wang` | 20 个全部通过 |
| 并行测试 | `wang test examples\tests.test.wang -j 8` | 13 passed，1 skipped，14 total |
| 数组字面量 | `let xs = [1, 2, 3]` / `[1, 2.5, 3]` | 解释器输出 `2` / `3.5`；AOT 同输出；新增 core 回归 |
| 解释器样例 | hello / tour / async / gc / interface / logging | 输出与文档基线一致 |
| AOT 对齐 | hello / class / tour / gc / interface / logging / generics | 七类 stdout 与解释器逐字节一致 |
| AOT 协程 | coroutine | 线程交错不同，事件集合一致 |
| Wasm | hello / tour / async + `node tests/wasm_smoke.mjs` | 三例均 `wang wasm ok (abi 1)` |
| `wang pprof` | `wang pprof examples\tour.wang --top 5`、`--json` | 文本表与 `wang-pprof/1` 均正常 |
| `wang analysis` | `--json`；`--serve 127.0.0.1:19997` 查询 status/heap/quit | 单 JSON 文档；NDJSON 返回 `status` / `heap` / `bye` |
| server/app 打包 | `wang build-cpp examples\hello.wang --mode server/app` | 两个 exe 均输出 `hello wang, total = 10`，`wang.pack.json` 的 `mode` 正确 |
| `build-bin` | `CXX` 指向不存在程序时 `wang build-bin examples\hello.wang`；复制产物到仓库外运行；`examples\hotpatch` 两模块 | 全部通过；`hello.exe` / `hotpatch.exe` 独立运行，未调用 C++ 编译器 |
| lib 打包 | `wang build --mode lib`；`wang build-lib --target server/android/ios` | 归档可运行；三种 target 写入成功；未知 target 拒绝 |
| docker | 临时包内 `wang docker init` | 生成 Dockerfile 与 `.dockerignore`；拒绝覆盖已有 Dockerfile |
| 包依赖 | 临时 lib + `path` 依赖；本地 git 仓库 + `tag = "v0.1.0"` | `path` 与 git tag 两种依赖均输出 `42`，退出码 0 |
| 热重载 | `wang run app.wang -w`，运行中改源码 | 先输出 `watch v1`，发布新 program 后输出 `watch v2` |
| 本地 musl 交叉编译 | `cargo build --release -p wang-cli --target x86_64-unknown-linux-musl` | 本机缺 `x86_64-linux-musl-gcc`，无法本地复跑；CI release 负责六目标构建 |
| Windows MSI | CI `windows-msi` job；本地 WiX 5.0.2 构建 x64 / ARM64 | x64 MSI 在 CI 构建、`msiexec /a` 解包并运行 `wang version` 与 `hello.wang`；ARM64 MSI 本机构建通过 |
| 官方扩展库 | `wang run examples\stdlib_ext.wang` | uuid v4/v7、SHA-256、Base64、Hex、gzip/zlib 往返通过，输出 `stdlib ext ok` |
| HTTP 客户端/服务端 | 本地 `python -m http.server` + `Http.Get`；`https://example.com/`；`postman-echo.com/post`；`Http.Serve(18081, "hello")` | 本地 200/`hello-http`；HTTPS 200；POST 200，body 非空；服务端返回 200/`hello http` |
| AOT 标准库 | `wang build-cpp` 含 `Crypto.Sha256` / `Uuid.New()` 的程序 | 构建运行成功；SHA-256 `abc` 向量正确，UUID 为 v4 格式 |
| AOT 标准库边界 | `wang build-cpp examples/stdlib_ext.wang`；AOT `Http.Get("http://127.0.0.1:18082/hello.txt")`；`examples/http_server.wang`；`examples/http_router.wang` | compress 往返与 PBKDF2 向量通过；AOT HTTP 返回 `status=200`/`hello-http`；AOT `Http.Serve` 编译运行并以 200 返回 `hello from wang`；路由 helper 与解释器逐字节一致 |
| AOT 宿主插件 | `wang build-bin examples\hello.wang`；`WANG_PLUGIN=tour.wanglib WANG_PLUGIN_ONCE=1 hello.exe` | 宿主嵌入可执行文件、无伴随 DLL；插件输出 tour 的 7 行，退出码 0；未设置插件时仍跑原生 hello |
| AOT TCP / UDP | `wang build-cpp examples/net.wang` 后运行 | `tcp got=ping`、`udp got=pong` |
| AOT WebSocket | AOT `examples/ws_echo.wang` 服务端 + `examples/ws_client.wang` 客户端 | 服务端 `recv=hello`，客户端 `reply=echo:hello`，退出码 0 |
| AOT 泛型类 | `class Box<T>` / `Pair<T,U>` 编译 native | AOT 输出 `42`，与解释器一致 |
| mock | `wang test examples\mock.test.wang -j 3`；`mock_registry_replaces_values` | 3 passed；`Mock.Set/get/has/clear` 通过 |
| 内置官方包 | `wang test crates\wang-core\stdlib\tests -j 4` 递归发现 datetime / cron / cli / stopwatch 的 `*.test.wang` + 解释器 / AOT / Wasm / `.wanglib` | datetime 7 + cron 5 + cli 3 + stopwatch 4 通过；`examples/stdlib_datetime_cron.wang` 与 `examples/stdlib_cli.wang` 解释器与 AOT 输出逐行一致；Wasm smoke 通过（含 cli） |
| Go 风格语法 | `examples\syntax_style.wang` 解释器 + AOT；`cargo test -p wang-core --test language` | 解释器与 AOT 均输出 `alive: Neko`、`count=3 token=255 ratio=1.5`；43 个语言测试通过；class 字段 `;`、`if (cond)`、`int`/`byte`/`float64`、`any`、`readonly`、只读集合已可用；指针仍 `[planned]` |
| 外部官方库 | 5 个库的 `wang test` + AOT smoke | redis 3 / mysql 3 / cache 3 / guava 6 / dborm 6 通过；外部库 AOT smoke 通过（mysql 仅 SQL builder，dborm 仅 pool/session/builder，wire client 均未实现）；redis 真实 TCP mock 在 AOT 下输出 `PONG`/`bar`/`true` |
| 官方库目录 | `.\scripts\sync-libraries.ps1`；`git -C libraries/<lib> log/tag` | 5 个外部仓库均 `[keep]`，`main` 与 tag 已推送 GitHub；`wang-datetime` / `wang-cron` / `wang-cli` 为冻结镜像，不在同步清单 |
| 站点 | `node tests/site_smoke.mjs` | `site smoke ok: 3 pages, wasm 1217 KB` |
| 线上部署 | `.\scripts\deploy-site.ps1` | `cf deploy wang` 成功；Version ID `3fd6a5fa-4d1b-4c2d-97a9-8da3c8c87855` |
| 线上验证 | 请求 `wang.neko233.com` 首页 / docs / playground | 三个页面均 HTTP 200；首页含“内置”、`wang-guava`、`wang-dborm` 与 21 个外部库测试说明 |

## 3. 仍然缺的能力

这些是产品目标的一部分，但**不能**在当前版本写成已支持：

| 能力 | 状态 | 缺口 |
|---|---|---|
| 用户自定义泛型 | `[implemented]（擦除）` | 泛型类与泛型函数按类型擦除在解释器/AOT 跑通；约束、单态化未实现 |
| Go 风格指针 | `[planned]` | `*T` / `&value` / `*pointer` / `nil` 未实现；需先定 GC 追踪、生命周期、三后端一致语义；当前用 class 引用语义 |
| async 无 GC 状态机与调度器 | `[planned]` | `async fn` / `await` 仍是确定性同步求值，不挂起、不切线程 |
| AOT `net.*` / `ws.*` | `[implemented]`（`ws://`） | TCP/UDP 与 WebSocket 客户端/服务端已内置 C++ 实现；`wss://`/TLS 仍拒绝 |
| AOT `compress.*` / `http.*` | `[partial]`（TLS 边界） | compress 已内置 stored DEFLATE 往返；`Http.Get/post` 与 `Http.Serve` 支持 `http://`；`https://`/TLS 仍拒绝；uuid/crypto 已内置 C++ 运行时 |
| HTTP 路由 / streaming / HTTP/2 | `[planned]` | `Http.Serve` 只有单连接串行 handler，没有路由、streaming、HTTP/2 |
| 一等公民 mock 库 | `[planned]` | 当前支持 `assert` / `assert_eq` / `assert_ne`、`@skip` 与“接口 + 假类”替换（`examples/mock.test.wang`）；自动 mock 生成需闭包/函数值 |
| CSPRNG UUID | `[planned]` | `Uuid.New` / `Uuid.V7` 当前用 VM 进程 RNG，不是密码学安全随机源 |
| Wasm 网络 / 协程 | `[planned]` | wasm 只保证纯计算与 console 日志 |
| Android / iOS 宿主桥接 | `[partial]` | target-tagged `.wanglib` 已通；`mobile/android` Kotlin+JNI C、`mobile/ios` Swift 桥接源码已提供；NDK/Xcode 打包与签名由 App 负责 |
| `app` 模式的窗口 / GPU | `[planned]` | 当前 app 产物仍是控制台程序；窗口 UI 在独立 `wangui` |
| `wangui` 的 Wang 绑定 | `[planned]` | Rust UI 库和 demo 可用；Wang 侧宿主绑定契约已写、未实现 |
| LSP / 语义高亮 | `[planned]` | 只有 VS Code TextMate 语法高亮，没有 LSP |
| `wang docker build/run` 实机 | `[partial]` | 命令已接线；本机没有 Docker，未跑镜像 |
| `wang-mysql` wire client | `[partial]` | 独立工作树在 Kiri Linux x86_64 的隔离 MySQL 8.4.13 通过文本查询、服务端参数绑定、二进制结果、回滚及非空 native password 验证。未支持 TLS、完整 SHA-2 认证、连接池 |
| `wang-redis` 协议广度 | `[partial]` | RESP2 常用命令可用；RESP3、cluster、Sentinel、事务、Lua、连接池、二进制安全值未实现 |
| 按单 module 增量 AST 热替换 | `[planned]` | 当前是 `.wanglib` 整包卸载/装载 |

## 4. 发布门禁

`v0.1.1` 之前必须重跑 `AGENTS.md` 的完整 checklist；本次自检只覆盖代码与站点，不等于发布验收。特别是：

- Linux 双架构必须由 musl 目标构建，并用 `file` 确认静态链接。
- Windows ARM64 资产首次进入矩阵，必须在真机或 CI 上跑安装脚本。
- `wangui` 三平台 CI 已 success（run `47682596737`）；Linux 无 X11/Wayland 头文件时 `cargo check --examples` 仍可能失败，需持续验证。
- 站点部署后要检查首页、`/docs/`、`/playground/` 无 404，再刷新 `releases.json`。




