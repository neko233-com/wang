# 语言完整性矩阵（parity）

> 快照：2026-12-10，Windows x64，debug CLI `wang 1.0.0`。
> B4 / C6 后续源码状态：普通 JSON 根替换、路径方法与复制语义已写待验，见 [JSON](json.md)。原快照中 C++ 缺失 `Json.Set` 的错误保留作历史对照。
> 后续源码变更（已写待验）：wang2cpp 参数、平台、时钟、标准流和文件读写见 [os](os.md) 与 [fs](fs.md)。下表 C5 等为历史探针结果，不是新候选的实测结论。
> 探针目录：`build/parity/`（gitignored，不提交）；输出留档 `build/parity/out/`。
> 规格：[`../openspec/specs/parity/spec.md`](../openspec/specs/parity/spec.md)。

## 1. 完整性定义

**完整 = 对每个已公开的语法/内置能力，在四个执行面上行为一致；不能一致的能力必须显式拒绝并给出错误文本。任何一面静默差异（静默成功、静默降级、返回伪造默认值）都算缺陷。**

四个执行面：

| 代号 | 面 | 命令 |
|---|---|---|
| I | 解释器 | `wang run <file>.wang` |
| N | Cranelift native AOT | `wang build-bin <file>.wang --backend native` |
| C | wang2cpp 体验版（历史快照，暂停维护） | `wang build-cpp <file>.wang` |
| W | Wasm | `wang build <file>.wang --target wasm` + Node 冒烟 |

单元格四态：`一致` / `不一致: <描述>` / `显式拒绝: <错误文本>` / `未实现: [planned]`。

基准实测：

- 解释器套件：`wang test . -j 8` → `result: 251 passed, 1 skipped, 0 failed, 252 total`。
- Cranelift native 套件：`wang test . --native -j 8` → `native: 243 passed, 0 failed, 1 unsupported, 42 file(s)`。
- Wasm 冒烟：`node tests/wasm_smoke.mjs <dir>`，hello / tour 通过。

## 2. 矩阵

### 统计（A/B/C 三表，共 336 个四面孔）

| 状态 | 格子数 |
|---|---|
| 一致 | 261 |
| 不一致 | 19 |
| 显式拒绝 | 34 |
| 未实现: [planned] | 15 |
| 未验证 | 7 |

> D 表（工具链）不是四执行面孔，不计入上表。统计脚本：`build/parity/count.ps1`。

### A. 语法

| # | 能力 | I 解释器 | N Cranelift | C wang2cpp | W wasm | 证据 / 位置 |
|---|---|---|---|---|---|---|
| A1 | 行注释 `//`、嵌套块注释 `/* */` | 一致 | 一致 | 一致 | 一致 | `lexer.rs`；全部探针编译通过 |
| A2 | 数字字面量 dec/hex/bin/`_` 分隔 | 一致 | 一致 | 一致 | 一致 | `lexer.rs`；language-reference §2.3 |
| A3 | 字符串、转义、插值 `{expr}` | 一致 | 一致 | 一致 | 一致 | `p01_arithmetic` / `p03_string` 两端 identical |
| A4 | raw string `r"..."` / `r#"..."#` | 一致 | 一致 | 一致 | 一致 | `p09_json` 内嵌 `r#"..."#`，N/C 一致 |
| A5 | 算术 / 比较 / 逻辑运算符 | 一致 | 一致 | 一致 | 一致 | `p01_arithmetic` |
| A6 | 语句分隔符 `;` | 一致 | 一致 | 一致 | 一致 | `parser.rs`，共享语法面 |
| A7 | `fn` 声明、参数类型、返回类型 | 一致 | 一致 | 一致 | 一致 | `p01` / `p07_class` |
| A8 | `let` / `val` 不可变绑定 | 一致 | 一致 | 一致 | 一致 | `p01_arithmetic` |
| A9 | `var` 局部可变绑定 | 一致 | 一致 | 一致 | 一致 | `p01` / `p02_control` |
| A10 | 顶层 `var` 全局可变 | 一致 | 显式拒绝: `AOT cannot assign unknown variable counter` | 一致 | 一致 | `r05_global_var.wang`；`wang-aot/src/lib.rs` 全局槽位段 |
| A11 | `hot var` 热更全局 | 一致 | 未实现: [planned]（全局可变槽位未放开） | 一致 | 一致 | `docs/hot-reload.md`；aot-cranelift §3.2 |
| A12 | `if` / `else if` / `else` | 一致 | 一致 | 一致 | 一致 | `p02_control` |
| A13 | `while` 循环 | 一致 | 一致 | 一致 | 一致 | `p02_control` |
| A14 | `for i in start..end` 区间 | 一致 | 一致 | 一致 | 一致 | `p02_control`；`examples/hello.wang` |
| A15 | `break` / `continue` | 一致 | 一致 | 一致 | 一致 | `p02_control` |
| A16 | `return`（含无值） | 一致 | 一致 | 一致 | 一致 | `p02_control` |
| A17 | 裸块作用域 | 一致 | 一致 | 一致 | 一致 | `p02_control` |
| A18 | 一元 `-` / `!` | 一致 | 一致 | 一致 | 一致 | `p01_arithmetic` |
| A19 | 字符串拼接 `+` | 一致 | 一致 | 一致 | 一致 | `p01` / `p03_string`；别名回归（VM / native）：`tests/string_alias.test.wang` |
| A20 | 调用 / 字段访问 / 索引 | 一致 | 一致 | 一致 | 一致 | `p03` / `p07` / `p08` |
| A21 | 数组字面量 `[T]` | 一致 | 显式拒绝: `AOT does not support type \`[int32]\` yet` | 一致 | 一致 | aot-cranelift §9；`examples/tour.wang` 的 `tags: [string]` |
| A22 | 类构造字面量 `new T { ... }` | 一致 | 一致 | 一致 | 一致 | `p07` / `p08` / `tour` |
| A23 | `as` 类型转换 | 一致 | 一致 | 一致 | 一致 | `p01_arithmetic`；language-reference §7.6 |
| A24 | class 字段 / 方法 / 隐式 `self` | 一致 | 一致 | 一致 | 一致 | `p07_class` |
| A25 | `interface` / `implements` 动态分派 | 一致 | 一致 | 一致 | 一致 | `p08_interface`；`examples/interface.wang` |
| A26 | 注解 `@name(k = v)` | 一致 | 一致 | 一致 | 一致 | `p13_reflect`；`checker.rs` 元数据注册 |
| A27 | 可见性 `pub` / 大小写约定 | 一致 | 一致 | 一致 | 一致 | `parser.rs` / `checker.rs` 共享 |
| A28 | `import` 文件 / 包 | 一致 | 一致（内置包 import 实测 2–3 module；本地跨文件 import 未验证） | 一致 | 一致 | `p20_os` / `p21_stopwatch` / `stdlib_datetime_cron`；`loader.rs` |
| A29 | `wang func` 协程 | 一致 | 一致 | 一致 | 不一致: W 单线程 FIFO 协作队列，不并行、不抢占（by-design） | `examples/coroutine.wang`；language-reference §12 |
| A30 | `channel.*` / `task.*` / `cancel.*` | 一致 | 一致 | 一致 | 一致（单线程协作） | `p15_channel.wang`：I/N/C 均 `value=41 joined=true`，native 复测 3/3；回归用例 `Task.Join::launch_join_completes_and_state_visible` |
| A31 | `async fn` / `await`（同步求值） | 一致 | 显式拒绝: `AOT does not support \`await\` yet` | 一致（同步求值） | 一致 | `r06_async.wang`；`examples/async.wang` |
| A32 | 泛型类 / 泛型函数（类型擦除） | 一致 | 显式拒绝: `AOT cannot interpolate value of type \`<generic>\`` | 一致 | 一致 | `p16_generics.wang` |
| A33 | 扩展方法 UFCS | 一致 | 显式拒绝: `AOT cannot resolve this call target` | 一致 | 一致 | `p24_ufcs.wang`；language-reference §17.1 |
| A34 | 集合查询 `where/map/any/all/count/first` | 一致 | 显式拒绝: `AOT cannot resolve variable \`is_even\`` | 一致 | 一致 | `p04_list.wang` |
| A35 | 指针 `*T` / 取址 `&` | 未实现: [planned] | 未实现: [planned] | 未实现: [planned] | 未实现: [planned] | `r07_pointer.wang`: `unexpected \`&\`; use \`&&\``；language-reference §4.4 |
| A36 | `extern fn` | 显式拒绝: `extern function \`native_add\` is not bound by the host`（运行期） | 显式拒绝: `native AOT backend failed: extern function \`native_add\` is not bound by the host`（构建期，退出码 1） | 显式拒绝: `extern function \`native_add\` is not supported by wang2cpp`（运行期） | 显式拒绝: 经宿主注册表，未绑定报错 | `r02_extern.wang`；回归用例 `extern_unbound_fails_with_function_name`；边界：把未绑定 extern 当函数值（`FnRef`）传递的路径尚未拦截 |

### B. 类型系统

| # | 能力 | I | N | C | W | 证据 / 位置 |
|---|---|---|---|---|---|---|
| B1 | 整数族 int/int8..64/uint*/byte/rune | 一致 | 一致（标量） | 一致 | 一致 | `types.rs`；`p01` / `p10_math` |
| B2 | float / float32 / float64 | 一致 | 一致 | 一致 | 一致 | `p10_math` |
| B3 | bool / string / void | 一致 | 一致 | 一致 | 一致 | `p01_arithmetic` |
| B4 | `json` 动态值 | 一致 | 一致 | 不一致: `Json.Set` 运行期未实现（`builtin \`Json.Set\` is not implemented by the wang2cpp runtime yet`） | 一致 | `p09_json.wang` |
| B5 | `any` 动态类型 + 下转校验 | 一致 | 显式拒绝: `AOT cannot cast this value to int`（checked any cast 未 lowering；对象下转与 `Reflect.IsType` 同被 C17 阻塞） | 一致 | 一致 | `p22_any` / `p23_any_cast.wang`；language-reference §4.5 |
| B6 | `List<T>` | 一致 | 不一致: 谓词/函数引用操作拒绝（见 A34）；直用方法已通 | 一致 | 一致 | `p04_list` / `p06_set_queue` |
| B7 | `Map<K, V>` | 一致 | 显式拒绝: `AOT does not support \`Map.values\` yet` | 一致 | 一致 | `p05_map.wang` |
| B8 | `Set<T>` | 一致 | 一致 | 一致 | 一致 | `p06_set_queue` |
| B9 | `Queue<T>` | 一致 | 一致 | 一致 | 一致 | `p06_set_queue` |
| B10 | `ReadOnlyList/Map/Set` 契约 | 一致 | 一致（`ReadOnlyList` 实测；`ReadOnlyMap/Set` 未验证） | 一致 | 一致 | `p25_readonly.wang`；language-reference §4.6 |
| B11 | 定长数组 `[T]` | 一致 | 显式拒绝: 同 A21 | 一致 | 一致 | A21 |
| B12 | 泛型约束 / 单态化 | 未实现: [planned] | 未实现: [planned] | 未实现: [planned] | 未实现: [planned] | language-reference §4.3 |
| B13 | 短类型名 `i64` / `f64` 等 | 显式拒绝: `unknown type` 并提示全称 | 显式拒绝: 同 | 显式拒绝: 同 | 显式拒绝: 同 | 共享 `checker.rs`；AGENTS.md 风格基线 |
| B14 | 数组元素类型不一致 | 显式拒绝: 检查期类型错误 | 一致（共享 checker 前置） | 一致 | 一致 | language-reference §7.5 |
| B15 | `byte[]` / `memview` 二进制一等公民 | 一致（下标读写 / slice / view / 写穿透 / 转换） | 显式拒绝: `AOT does not support type \`byte[]\` yet (supported: void, bool, integers, floats, string, objects, containers)` | 显式拒绝: `byte[] literal is not supported by the C++ backend` | 未验证: `b"..."` 在 wasm 编译期报 `expected \`;\` after variable declaration`，疑 wasm 编译器资产落后 | `b01_bytes.wang`；`docs/bytes.md` §8；`lib.rs:1813` |

### C. 标准库命名空间

| # | 能力 | I | N | C | W | 证据 / 位置 |
|---|---|---|---|---|---|---|
| C1 | `Io.Print/println/eprintln/flush` | 一致 | 一致 | 一致 | 一致 | `p01`；`runtime.c` Io.Print* |
| C2 | `Io.ReadLine` | 一致 | 未实现: [planned] | 一致 | 显式拒绝: EOF/None 宿主 | `builtins.rs`；wasm.md §4 |
| C3 | `fs.*` 旧内置 + `import fs;` | 一致 | 不一致: `sys.fs_*` 部分通过；Writer/Reader 类封装 native AV | 一致 | 显式拒绝: `` `fs.<op>` is not available in the WebAssembly runtime `` | `r10_fs.wang`；aot-cranelift 2026-12-10 复测；`builtins.rs:3947` |
| C4 | `import io;` 句柄门面 open/read/write/seek/close | 一致 | 不一致: 类封装句柄 native AV（裸 `sys.*` 正常） | 一致 | 显式拒绝: 同 fs 桩 | `docs/io.md`；aot-cranelift §复测 |
| C5 | `Os.Getenv/args/platform/cwd` | 一致 | 一致（`Sys.OsArgs/os_platform/os_cwd` 已接线，`p20_os` 两端 `argc=2 platform=windows cwd_len=49`） | 不一致: 旧内置 `Os.Platform`/`Os.Args` 已接线（`p17_misc` cpp `platform=windows`）；新包 `Sys.OsPlatform` 未实现报 `builtin \`Sys.OsPlatform\` is not implemented by the wang2cpp runtime yet`，`Sys.OsArgs` 返回空 `argc=0`（argv 未喂入 `w_args`） | 不一致: 由 JS 注入参数表，非直读环境 | `p20_os.wang` / `p17_misc.wang`；`lib.rs:209/214/2846`；`hpp:3092/3116/3190` |
| C6 | `json` 自由函数 / 值方法 | 一致 | 一致 | 不一致: `Json.Set`（见 B4） | 一致 | `p09_json` |
| C7 | `Yaml.Parse/stringify` | 一致 | 一致 | 一致 | 一致 | `p09_json`；`wang-aot/src/lib.rs:3058` |
| C8 | `math.*` 已接线集合（abs/iabs/min/max/imin/imax/floor/ceil/round/sqrt/pow/exp/log/sin/cos/tan/atan2/pi） | 一致 | 一致 | 一致 | 一致 | `p10_math.wang` 18 行两端 identical |
| C9 | `Math.Random` / `Random.Int` / `Random.Float` | 一致 | 显式拒绝: `AOT does not support builtin \`Math.Random\` yet` | 一致 | 一致（VM 内 PRNG） | `r01_random.wang`；`builtins.rs:1015` |
| C10 | `Math.Asin/acos/hypot` | 未实现: [planned]（解释器本身未暴露） | 未实现: [planned] | 未实现: [planned] | 未实现: [planned] | `r08_asin.wang`: `builtin namespace \`math\` has no function \`asin\`` |
| C11 | `Time.NowMs` / `sleep_ms` | 一致 | 一致 | 一致 | 不一致: sleep 为协作让出点，不保证时长（by-design） | `builtins.rs:1017`；wasm.md §5 |
| C12 | `Thread.Id/available_parallelism/yield_now` | 一致 | 显式拒绝: `AOT does not support builtin \`Thread.Id\` yet` | 一致 | 不一致: id 恒 0、parallelism 恒 1（by-design） | `p26_thread.wang`；`hpp:2936-2942`；wasm.md §5.1 |
| C13 | `net.tcp_*` / `net.udp_*` | 一致 | 一致（Windows winsock2；交叉目标未接线） | 一致 | 显式拒绝: `` `<name>` is not available in the WebAssembly runtime `` | `r09_net.wang`；`lib.rs:220-233`；`builtins.rs:3775` |
| C14 | `WebsocketListen/accept/connect/send/recv` | 一致（ws:// + wss:// rustls） | 显式拒绝: `AOT does not support builtin \`WebsocketConnect\` yet` | 不一致: wss:// 运行期拒绝 `WebsocketConnect: only ws:// is available in the AOT backend yet`；ws:// 可用 | 显式拒绝: 同 net 桩 | `r04_wss.wang` / `r12_ws_plain.wang`；`wang2cpp_runtime.hpp:1977` 邻近 |
| C15 | `Http.Get` / `Http.Post` | 一致（含 https rustls） | 显式拒绝: `AOT does not support builtin \`Http.Get\` yet` | 不一致: https:// 构建期拒绝 `builtin \`Http.Get\` does not support https:// in the AOT backend yet`；http:// 可用 | 显式拒绝: `` `http` is not available in the WebAssembly runtime `` | `r03_https.wang` / `r11_http_plain.wang`；`codegen.rs:1188`；`builtins.rs:1948` |
| C16 | `Http.Serve` + method/path/query/header/response | 一致 | 未实现: [planned] | 一致 | 显式拒绝: `` `Http.Serve` is not available in the WebAssembly runtime `` | `builtins.rs:1906`；stdlib.md §18 |
| C17 | `reflect.*` | 一致 | 显式拒绝: `AOT does not support builtin \`Reflect.Kind\` yet` | 一致 | 一致 | `p13_reflect.wang` |
| C18 | List/Map/Set/Queue 构造函数 | 一致 | 一致（构造函数；方法面见 B6/B7） | 一致 | 一致 | `p04` / `p05` / `p06` |
| C19 | string 方法族 len/contains/starts/ends/substr/split/trim/upper/lower/replace/index_of | 一致 | 一致 | 一致 | 一致 | `p03_string.wang` |
| C20 | 循环回收 / `gc.collect` | [removed] 收集器、阈值、内置函数均拆，环为设计内泄漏 | [removed] 无 collector 符号、无 `wang_gc_collect` 桩 | [blocked] 遗留 `w_gc_collect` trial-deletion 待对齐拆除 | [removed] 随解释器编入，无收集器 | `examples/gc.wang` 新输出 `reachable children=1` / `plain len=2`；aot-cranelift §3.2.1 |
| C21 | `Uuid.New` / `Uuid.V7` | 一致 | 一致 | 一致 | 一致 | `p19_uuid.wang`，两端 len=36 |
| C22 | `crypto.*` | 一致 | 不一致: `Crypto.Sha512` 等未接线（`AOT does not support builtin \`Crypto.Sha512\` yet`）；sha256/hmac/hex/base64 已通 | 一致 | 一致 | `p11_crypto.wang`；`wang2cpp_runtime.hpp` |
| C23 | `compress.*` gzip/zlib | 一致 | 显式拒绝: `AOT does not support builtin \`Compress.GzipBase64\` yet` | 一致 | 一致 | `p12_compress.wang` |
| C24 | `datetime` 内置包 | 一致 | 一致（样例 5 行两端一致） | 一致 | 未验证: 未单独跑 wasm 探针 | `examples/stdlib_datetime_cron.wang` I/N 对照 |
| C25 | `cron` 内置包 | 一致 | 一致（同 datetime 样例） | 一致 | 未验证: 未单独跑 wasm 探针 | 同上 |
| C26 | `cli` 内置包 | 一致 | 一致（表格 / 进度条 / spinner 两端一致） | 一致 | 未验证: 未单独跑 wasm 探针 | `examples/stdlib_cli.wang` I/N 对照 |
| C27 | `stopwatch` 内置包 | 一致 | 一致（`p21_stopwatch` 两端 `running=true elapsed=true`） | 一致 | 未验证: 未单独跑 wasm 探针 | `p21_stopwatch.wang`；`docs/stopwatch.md` |
| C28 | `log.*` 日志 | 一致 | 显式拒绝: `AOT does not support builtin \`Log.Configure\` yet` | 一致 | 不一致: 文件 sink 拒绝，控制台可用 | `examples/logging.wang`；`builtins.rs:1370` |
| C29 | `Mock.Set/get/has/clear` | 一致 | 一致（标量键已接线；复杂类型未覆盖） | 未验证: 未单独实测 | 一致 | aot-cranelift 2026-12-09 复测 |
| C30 | `parse_i32/i64/f64`、`to_string` | 一致 | 未验证: `to_string` 已接线；parse_* 未在 native 实测 | 一致 | 一致 | `p17_misc.wang`；`lib.rs:2998` |
| C31 | `assert/assert_eq/assert_ne` | 一致 | 一致 | 一致 | 一致 | aot-cranelift §4.2 |
| C32 | `panic` | 不一致: 文案 `runtime error: boom` | 不一致: 文案 `wang: boom`（abort 行为对齐） | 不一致: 文案 `wang: runtime error: boom` | 一致 | `p18_panic.wang` |
| C33 | uuid / crypto / compress 在 Wasm | 一致 | 不一致: 见 C22/C23 | 一致 | 一致（VM 内实现，无宿主依赖） | wasm.md §5 注 |

### D. 工具链

| # | 命令 / 能力 | 状态 | 证据 / 位置 |
|---|---|---|---|
| D1 | `wang run` 解释器 | 基准面；本机 252 total | `wang test . -j 8` |
| D2 | `wang check` 共享 checker | 四端前置同一 checker，语法/类型错误一致 | `checker.rs` |
| D3 | `wang format` | 一致（CLI 侧，`wang format . --check`） | `formatter.rs` |
| D4 | `wang test` 解释器套件 | 251 passed / 1 skipped / 0 failed / 252 total | `wang test . -j 8` |
| D5 | `wang test --native` | 243 passed / 0 failed / 1 unsupported / 42 files | `wang test . --native -j 8` |
| D6 | `wang build-cpp`（wang2cpp） | 已实现，需 C++ 工具链 | `docs/aot.md` |
| D7 | `wang build-bin --backend native`（Cranelift） | 已实现，core subset，需 MSVC/cc | `docs/aot-cranelift.md` |
| D8 | `wang build-bin --backend vm` | 完整语言面（内嵌解释器 bundle，零工具链） | aot-cranelift §0 |
| D9 | `wang build --target wasm` | 已实现 `[experimental]`；hello/tour Node 冒烟通过 | `docs/wasm.md`；`tests/wasm_smoke.mjs` |
| D10 | `wang build-lib` `.wanglib` | 装载执行一致；原生函数级热补丁 `未实现: [planned]` | `docs/wanglib-packaging`；aot-cranelift §5 |
| D11 | `wang pprof` | 仅解释器插桩；N/C/W `未实现: [blocked]` | `docs/observability.md`；`wang pprof examples\tour.wang --top 8` |
| D12 | `wang analysis` | 仅解释器；其余面 `未实现: [planned]` | `docs/observability.md` |
| D13 | `wang new` / `wang init` | 一致 | CLI 脚手架；AGENTS.md |
| D14 | `wang get` / `wang add` git tag 依赖 | 一致 | `manifest.rs`；`docs/packages.md` |
| D15 | `wang task` 任务运行器 | 一致（基础） | `docs/project.md` |
| D16 | `wang docker` | 一致（调外部 docker） | `docs/docker.md` |
| D17 | 交叉编译目标 | host windows-x64 ready；其余 5 目标 missing compiler | `wang targets` |
| D18 | LSP / 语法服务器 | `未实现: [planned]` 四面 | language-reference §16；`specs/tooling-lsp` |

## 3. 缺口清单

> 编号只增不改；修复后回矩阵改状态。工作量：小 < 1 天，中 1–3 天，大 > 3 天。

### P0 — 影响真实项目落地

#### PARITY-P0-1 ~~未绑定 `extern fn` 在 Cranelift native 静默返回 0~~ — 已修复（2026-12-10）

- **修复前现象**：native 构建成功，运行打印 `0`；I/C 均显式报错。
- **现状实测**：`build-bin --backend native` 构建期失败，退出码 1：
  ```text
  native AOT backend failed: extern function `native_add` is not bound by the host
  ```
- **回归用例**：`extern_unbound_fails_with_function_name`。
- **遗留边界（P1 级）**：只拦截**直接调用**；把未绑定 extern 当函数值（`FnRef`）传递的路径尚未拦截。
- **原改动文件**：`crates/wang-aot/src/lib.rs` 调用表达式分派；对照 `crates/wang-core/src/codegen.rs:651`。

#### PARITY-P0-2 ~~`Task.Join()` 在 Cranelift native 返回值与解释器不一致~~ — 已修复（2026-12-10）

- **修复前现象**：I/C `joined=true`，N `joined=false`，3 次稳定复现。
- **现状实测**：`p15_channel.wang` 三端均 `value=41 joined=true`，native 复测 3/3。
- **回归用例**：`Task.Join::launch_join_completes_and_state_visible`。
- **遗留边界（P1 级）**：join 只报告完成状态，不复制任务返回值；freestanding 取消轮询仍是部分实现。
- **原改动文件**：`crates/wang-aot/src/runtime.c::wang_task_join`（返回 `done && !cancelled ? 1 : 0`）；`crates/wang-aot/src/lib.rs` 任务 thunk 段。

#### PARITY-P0-3 顶层 `var` 全局可变在 Cranelift native 不可用

- **现象**：`r05_global_var.wang` 在 I/C/W 正常（输出 `1`）；native 构建期报 `AOT cannot assign unknown variable counter`。
- **复现**：`.\target\debug\wang.exe build-bin build\parity\src\r05_global_var.wang --backend native -o build\parity\bin\r05_global_var`。
- **影响面**：真实项目普遍写全局状态；native 下整类程序无法构建。
- **改动文件**：`crates/wang-aot/src/lib.rs` 全局变量槽位分配、初始化与赋值 lowering。
- **工作量**：大。

#### PARITY-P0-4 Cranelift native 类型系统面缺口（数组 / 函数引用谓词 / 泛型 / Map.values / 反射 / 部分内置）

- **现象**：业务测试文件卡在类型面，不是单个 builtin 缺口。已实测拒绝：
  - 数组 `[T]`：`AOT does not support type \`[int32]\` yet`（A21）。
  - 命名函数引用谓词：`AOT cannot resolve variable \`is_even\``（A34，`p04_list`）。
  - 泛型擦除插值：`AOT cannot interpolate value of type \`<generic>\``（A32，`p16_generics`）。
  - `Map.values`：`AOT does not support \`Map.values\` yet`（B7，`p05_map`）。
  - `reflect.*`：`AOT does not support builtin \`Reflect.Kind\` yet`（C17，`p13_reflect`）。
  - `Crypto.Sha512`、`compress.*`、`WebsocketConnect`、`Http.Get`、`Log.Configure` 同属未接线（见 C 表）；`Os.Args/platform/cwd` 已在本轮复测通过。
- **复现**：逐个 `build\parity\src\p04_list.wang` / `p05_map.wang` / `p13_reflect.wang` / `p16_generics.wang` 走 `build-bin --backend native`；普查 `wang test . --native -j 8`。
- **影响面**：除标量算术 + 字符串 + 直用容器方法外的业务程序，native 构建即失败。
- **改动文件**：`crates/wang-aot/src/lib.rs`（`cl_type`、符号解析、`expr_type`、内置分派表）；`crates/wang-aot/src/runtime_types.c`（容器/对象槽位）。
- **工作量**：大。分拆子项：P0-4a 数组类型 lowering；P0-4b 函数值 / 命名谓词解析；P0-4c 泛型擦除插值。

### P1 — 只影响特定场景

#### PARITY-P1-1 wang2cpp `Json.Set` 运行期未实现

- **现象**：`p09_json.wang` 在 I/N 通过；C 在 `Json.Set` 处中止：`builtin \`Json.Set\` is not implemented by the wang2cpp runtime yet`。`Json.Get/parse/stringify/put/push` 已通。
- **复现**：`.\target\debug\wang.exe build-cpp build\parity\src\p09_json.wang -o build\parity\cpp\p09_json; .\build\parity\cpp\p09_json\p09_json.exe`。
- **改动文件**：`crates/wang-core/src/wang2cpp_runtime.hpp` json 节点写路径。
- **工作量**：中。

#### PARITY-P1-2 文档与后端口径漂移：net/ws/http 标"AOT 可用"未分后端

- **现象**：`docs/stdlib.md` §9/§10 的"AOT 可用"指 wang2cpp；Cranelift 下 `WebsocketConnect` / `Http.Get` 整组拒绝（r11/r12 实测）。读者会误以为两条 AOT 后端覆盖相同。
- **复现**：对照 `p11_crypto`/`p12_compress` 的后端拒绝文本与 stdlib 表备注。
- **改动文件**：`docs/stdlib.md`、`docs/aot-cranelift.md`（分列 N/C/W 覆盖）；不改源码。
- **工作量**：小。

#### PARITY-P1-3 `async/await` 在 Cranelift native 构建期拒绝

- **现象**：I/C/W 同步求值可用；N 报 `AOT does not support \`await\` yet`（r06）。现状语义就是同步直调， lowered 难度不高。
- **改动文件**：`crates/wang-aot/src/lib.rs` async 函数体 lowering（按同步直调对齐即可，状态机仍 [planned]）。
- **工作量**：中。

#### PARITY-P1-4 Wasm 宿主桥接未闭环：JS 封装层 [planned]，fs/net/ws/http 运行期拒绝

- **现象**：W 下 `Net.TcpConnect` / `Fs.Exists` 显式拒绝（r09/r10 实测文本见 C13/C3）；`rt.run/call/takeOutput` JS API 未稳定，浏览器侧取不到返回值。`Time.SleepMs` 不保证时长、`Thread.Id` 恒 0（by-design）。
- **改动文件**：`crates/wang-wasm`、`tests/wasm_harness.mjs`、`docs/wasm.md`。
- **工作量**：大。

#### PARITY-P1-5 io 门面 Reader/Writer 类封装在 native AV

- **现象**：裸 `sys.fs_*` / `sys.os_*` 调用正常；把句柄包进类实例的 stdlib 封装（`fs.open_writer` / `Writer.write_chunk` / `Reader.read_chunk`）native 下访问违例。
- **复现**：`wang test crates\wang-core\stdlib\tests\fs.test.wang --native`（streaming 用例 AV）。
- **改动文件**：`crates/wang-aot/src/runtime_types.c` 句柄包装对象生命周期。
- **工作量**：中。

### P2 — 体验

#### PARITY-P2-1 `panic` 诊断文案三端不一致

- **现象**：I `runtime error: boom`；N `wang: boom`；C `wang: runtime error: boom`。abort 行为对齐，仅前缀/文案不一。
- **复现**：`p18_panic.wang` 三面对照。
- **改动文件**：`crates/wang-aot/src/lib.rs:2993`（panic_str）、`wang2cpp_runtime.hpp`、`interp.rs` 错误前缀归一。
- **工作量**：小。

#### PARITY-P2-2 `Math.Asin/acos/hypot` 解释器本身未暴露

- **现象**：`r08_asin.wang` 报 `builtin namespace \`math\` has no function \`asin\``；stdlib.md §7 未列，但属能力缺口。
- **改动文件**：`crates/wang-core/src/builtins.rs` 分派 + `checker.rs` 签名。
- **工作量**：小。

#### PARITY-P2-3 `Math.Random` / `Random.Int` / `Random.Float` 在 Cranelift native 拒绝

- **现象**：N 报 `AOT does not support builtin \`Math.Random\` yet`；两端随机源都不是 CSPRNG（文档已注明）。
- **改动文件**：`crates/wang-aot/src/lib.rs` 随机接线，或在文档显式标注 N 不支持。
- **工作量**：小。

#### PARITY-P2-4 指针模型整体 [planned]

- **现象**：`*T` / `&` 取址四端均未实现；parser 把 `&` 报成 `use &&`。属语言层规划项，非后端缺陷。
- **改动文件**：独立规格 `ownership-memory`；落地前保持 [planned]。
- **工作量**：大（独立规划）。

## 4. 已核实的一致项（实测证据）

> 命令口径：解释器 `.\target\debug\wang.exe run <probe>`；native `build-bin --backend native` 产物；cpp `build-cpp` 产物。`Compare-Object` 为空记 `identical`。

| # | 探针 / 样例 | 面对照 | 结论 | 输出摘要 |
|---|---|---|---|---|
| 1 | `examples/hello.wang` | I vs N | identical | `hello wang, total = 10` |
| 2 | `examples/interface.wang` | I vs N | identical | `circle:12.56636` / `rect:12.0` |
| 3 | `examples/tour.wang` | I vs N | identical | 7 行：Player/list/map/set/queue/json/yaml |
| 4 | `p01_arithmetic.wang` | I vs N / I vs C | identical | `10 2 24 1 2`；`false true false false true true`；`f=3.5`；`cast=7.0`；`trunc=3` |
| 5 | `p02_control.wang` | I vs N / I vs C | identical | `pos` / `zero` / `neg`；`while=10`；`for=2`；`inner=7` |
| 6 | `p03_string.wang` | I vs N / I vs C | identical | `trim_len=8`；`upper=WANGLANG`；`sub=ell`；`join=x-y` |
| 7 | `p06_set_queue.wang` | I vs N / I vs C | identical | `add1=true`；`add2=false`；`front=1 len=2`；`deq=1` |
| 8 | `p07_class.wang` | I vs N / I vs C | identical | `dbl=8`；`add=5`；`bump=6` |
| 9 | `p08_interface.wang` | I vs N / I vs C | identical | `circle:12.56636` / `rect:12.0` |
| 10 | `p09_json.wang` | I vs N | identical | `name=wang`；`stars=5`；`keys=4`；`arrlen=2`；JSON stringify 一致 |
| 11 | `p10_math.wang` | I vs N / I vs C | identical | 18 行：abs/iabs/min/max/imin/imax/floor/ceil/round/sqrt/pow/exp/log/sin/cos/tan/atan2/pi |
| 12 | `p19_uuid.wang` | I vs N / I vs C | identical | `v4=36` / `v7=36`（只比对长度，不比对取值） |
| 13 | `p04_list.wang` | I vs C | identical | len/get/set/insert/remove/pop/contains/where/map/any/all/count/first |
| 14 | `p05_map.wang` | I vs C | identical | `len=2`；`get=10`；`get_or=99`；`rm=2`；`after_rm=1` |
| 15 | `p11_crypto.wang` | I vs C | identical | `sha256=ba7816bf…015ad`；`b64=d2FuZw==`；`hex=616263` |
| 16 | `p12_compress.wang` | I vs C | identical | `gunzip=hello wang`；`unzlib=abc` |
| 17 | `p13_reflect.wang` | I vs C | identical | `kind=type`；`has=true`；`get=10`；`fields=2`；`ftype=string` |
| 18 | `p15_channel.wang` | I vs N / I vs C | identical | `value=41 joined=true`；N 复测 3/3（P0-2 已修复） |
| 19 | `p16_generics.wang` | I vs C | identical | `box=42`；`id=7` |
| 20 | `p17_misc.wang` | I vs C | identical | `i32=42`；`i64=42`；`f64=3.14`；`platform=windows`；`type=string` |
| 21 | `examples/hello.wang` | I vs W | identical | Node 冒烟输出 `hello wang, total = 10`，`wang wasm ok (abi 1)` |
| 22 | `examples/tour.wang` | I vs W | identical | Node 冒烟 7 行与解释器一致 |
| 23 | `p20_os.wang` | I vs N | identical | `argc=2`；`platform=windows`；`cwd_len=49`（C 侧不一致，见 C5） |
| 24 | `p21_stopwatch.wang` | I vs N | identical | `running=true`；`elapsed=true` |
| 25 | `p25_readonly.wang` | I vs N | identical | `count=2`（ReadOnlyList 契约） |
| 26 | `examples/stdlib_datetime_cron.wang` | I vs N | identical | 5 行：format/ISO8601/闰年差/分钟对齐 |
| 27 | `examples/stdlib_cli.wang` | I vs N | identical | 表格 4 行 + 进度条 30% + spinner 帧 |

原文摘录（逐条可复现）：

```text
# 1. hello — I 与 N
$ .\target\debug\wang.exe run examples\hello.wang
hello wang, total = 10
$ .\build\parity\bin\hello\hello.exe
hello wang, total = 10
```

```text
# 11. p10_math — I 与 N 逐行一致（节选）
abs=5.5
iabs=7
sqrt=4.0
pow=8.0
atan2=0.7853981633974483
pi=3.141592653589793
```

```text
# P0-2 修复后：p15_channel 三端一致
I:  value=41 joined=true
N:  value=41 joined=true
C:  value=41 joined=true
```

```text
# P0-1 修复后：r02_extern native 构建期拒绝（退出码 1）
$ .\target\debug\wang.exe build-bin build\parity\src\r02_extern.wang --backend native -o build\parity\bin\r02_extern
native AOT backend failed: extern function `native_add` is not bound by the host
```

```text
# 当前仍未对齐的实测拒绝（非一致项）
# B4 / C6：wang2cpp Json.Set
wang: runtime error: builtin `Json.Set` is not implemented by the wang2cpp runtime yet

# B15：byte[] native / cpp 显式拒绝
native: AOT does not support type `byte[]` yet (supported: void, bool, integers, floats, string, objects, containers)
cpp:    byte[] literal is not supported by the C++ backend

# A33：UFCS native 构建期拒绝
native: AOT cannot resolve this call target
```

Wasm 拒绝类实测文本：

```text
$ node build\parity\wasm_probe.mjs build\parity\wasm\r09_net
error: runtime error: `Net.TcpConnect` is not available in the WebAssembly runtime
[wasm-probe] exit=1

$ node build\parity\wasm_probe.mjs build\parity\wasm\r10_fs
error: runtime error: `Fs.Exists` is not available in the WebAssembly runtime
[wasm-probe] exit=1
```

## 5. 不可字面兑现的说明

- **语言没有终点**：本表是 2026-12-10 的当前快照 + 缺口编号，不是"100% 完成"声明。新能力落地、后端补齐、文档修正后，矩阵行状态随之更新。
- **by-design 差异不是回归**：Wasm 单线程协作队列（A29/C11/C12）、Cranelift bump arena 无 tracing GC（C20）是设计口径，矩阵标 `不一致` 并注明；不按缺陷计数，但必须写清。
- **随机值不可逐字节比对**：`Uuid.New` / `Math.Random` / `random.*` 两端算法不同，只比对形状、长度或报错行为。
- **未逐项实跑的格子**：W 列除 hello/tour/r09/r10 外，依据 `builtins.rs` 的 `cfg(target_arch = "wasm32")` 桩与 `docs/wasm.md` §5 标注；标 `未验证` 的格子下次审计补 Node 探针。`byte[]` 在 wasm 编译期即报 parse 错误，疑内嵌 wasm 编译器资产落后于宿主 parser。

### 下次审计入口命令

```powershell
# 套件基线
.\target\debug\wang.exe test . -j 8
.\target\debug\wang.exe test . --native -j 8

# 探针四面对照（产物落 build\parity\out\，探针不提交）
pwsh -File build\parity\run_interp.ps1
pwsh -File build\parity\run_native.ps1
pwsh -File build\parity\run_cpp.ps1
pwsh -File build\parity\compare.ps1
pwsh -File build\parity\evidence.ps1

# wasm 冒烟
.\target\debug\wang.exe build examples\hello.wang --target wasm -o build\parity\wasm\hello
node tests\wasm_smoke.mjs build\parity\wasm\hello
```

## 6. 附：探针清单

| 探针 | 覆盖行 |
|---|---|
| `p01_arithmetic.wang` | A3/A5/A8/A9/A18/A19/A23, B1/B2/B3, C1 |
| `p02_control.wang` | A12/A13/A14/A15/A16/A17 |
| `p03_string.wang` | A3/A4/A20, C19 |
| `p04_list.wang` | B6, A34 |
| `p05_map.wang` | B7 |
| `p06_set_queue.wang` | B8/B9 |
| `p07_class.wang` | A7/A20/A22/A24 |
| `p08_interface.wang` | A25 |
| `p09_json.wang` | A4, B4, C6/C7 |
| `p10_math.wang` | B1/B2, C8 |
| `p11_crypto.wang` | C22 |
| `p12_compress.wang` | C23 |
| `p13_reflect.wang` | A26, C17 |
| `p15_channel.wang` | A30 |
| `p16_generics.wang` | A32, B12 |
| `p17_misc.wang` | C5/C30 |
| `p18_panic.wang` | C32 |
| `p19_uuid.wang` | C21 |
| `r01_random.wang` | C9 |
| `r02_extern.wang` | A36 |
| `r03_https.wang` | C15 |
| `r04_wss.wang` | C14 |
| `r05_global_var.wang` | A10 |
| `r06_async.wang` | A31 |
| `r07_pointer.wang` | A35 |
| `r08_asin.wang` | C10 |
| `r09_net.wang` | C13, W 拒绝 |
| `r10_fs.wang` | C3, W 拒绝 |
| `r11_http_plain.wang` | C15 |
| `r12_ws_plain.wang` | C14 |
| `b01_bytes.wang` / `b02_bytes2.wang` | B15 |
| `p20_os.wang` | C5, A28 |
| `p21_stopwatch.wang` | C27, A28 |
| `p22_any.wang` / `p23_any_cast.wang` | B5 |
| `p24_ufcs.wang` | A33 |
| `p25_readonly.wang` | B10 |
| `p26_thread.wang` | C12 |
