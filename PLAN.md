# Wang 1.0 执行计划（重写版）

> 生效：2026-12-08。本文件**完全替代**旧版 32 车道计划；`AGENTS.md` 的契约、文档、门禁规则继续有效，冲突时以本文件的优先级、波次和车道数为准。
>
> 唯一目标：以最短路径把 Wang 做到可交付的 1.0.0：**纯 Wang AOT、插件大版本热更、跨平台单文件、内存/性能接近 Go、agent 可高速迭代**。
>
> 不做的：历史兼容、旧语法别名、为了“看起来完整”而保留的 VM 回退、GitHub Actions、未经确认的 release/tag。
>
> 未来规划见 [`PLAN-2.0.md`](./PLAN-2.0.md)：BlackEngine 引擎、无 GC 模式、模块裁切、DLL import、Go 对等加密库、HybridCLR 式热更。本文件只负责 1.0 交付，2.0 能力不得提前当成已支持。

---

## 0. 接手先做这 5 件事

```powershell
cd C:\Users\14170\Desktop\Code\neko233-Projects\wang
git status --short
git log --oneline -8
cargo check --workspace
cargo test --workspace
```

当前事实：

- HEAD：`55bee39`；版本：`1.0.0`；`main` 已有 1.0.0 提交，但**尚未发布**。
- 工作区**不干净**：上一轮 AOT、embed、linker、docs 还有约 28 个修改文件和未跟踪文件。**禁止 `git reset --hard` / `git clean`**，先确认、补测、提交或明确丢弃。
- 基准文档：`docs/benchmarks.md`、`docs/aot-cranelift.md`、`AGENTS.md`。文档里的 `[planned]` 不得改成 `[implemented]`，除非有本轮原始输出。

接手顺序：**先读 `AGENTS.md` → 本文件 §2/§3 → 对应 spec → 再改代码**。不要从旧 PLAN 的 32 条车道继续排队。

---

## 1. 1.0 硬门禁

只有下面 7 条全过，才允许讨论发布。任何一条未过，状态只能是 `[partial]` / `[blocked]`。

| 门禁 | 通过标准 | 证据 |
|---|---|---|
| G1 纯 Wang AOT | `build-bin --backend native --no-plugins` 不调用 MSVC/cc/C++/Rust/cgo；Windows x64/ARM64、Linux x64/ARM64 musl、macOS x64/ARM64 均产出可运行单文件 | 干净 PATH 构建日志 + `file` + 运行输出 |
| G2 AOT 语言面 | `struct/class`、方法、`List/Map/Set/Queue`、数组、`json`、`DateTime`、`interface`、全局变量、字符串方法全部 lowering；`wang test . --native` 24/24 文件通过 | `native: N passed, 0 unsupported` |
| G3 内存/字符串 | `strings` 1e6/5e6 不崩溃、不线性增长；同场景 peak RSS ≤ Go 的 2 倍；耗时 ≤ Go 的 3 倍；AOT/解释器输出逐字节一致 | `benchmarks/run.ps1` 原始输出 |
| G4 插件热更 | v1→v2 可新增/删除字段、改方法、改业务逻辑；状态迁移、失败回滚、并发请求不中断；游戏服务器动态切插件实测 | 热更脚本 + 298/298 并发用例 |
| G5 工程/模块/宿主 | `wang.project.toml` 单仓库递归 N 项目；`[modules]` 禁用后编译、LSP、AOT 产物、运行时四层都不可见；`std.fs/std.os` 沙箱；Unity C ABI 多实例/单线程 | `wang check --all`、`E_MODULE_DENIED`、embed 测试 |
| G6 生态 | 官方库 ≥27，OpenTelemetry 可导出；`bytemsg233`、`qcp` 有 Wang 适配或明确阻塞 | 每库测试 + AOT smoke + OTel collector |
| G7 Agent DX | 结构化 JSON 诊断、`*.test.wang` 递归、秒级增量检查、改完即生效、线上 pprof/OTel 可查 | 命令输出 + 时延数据 |

**发布不是开发完成自动动作**。本轮只做代码和证据；`v1.0.0` tag/release 必须等用户明确说“发布”。

---

## 2. 当前真实基线

状态标签只认源码 + 实机输出；以下为 2026-12-08 交接快照。

| 域 | 状态 | 证据 / 缺口 |
|---|---|---|
| 语言/解释器 | `[implemented]` | `wang test .` 227 passed / 1 skipped；`cargo check --workspace` 通过 |
| 测试门禁 | `[blocked]` | `cargo test --workspace` 当前 1 失败：`build_bin_outputs_a_standalone_executable`。默认 plugins 的 `build-bin` 只要源码含 `for` 循环就 `0xC0000005`；`--no-plugins` 同源码正常 |
| 1.0 无兼容重构 | `[implemented]` | 字段只认 `;`；类型只认 `int/int64/byte/float64`；`i32/i64/f64` 与逗号兼容已删 |
| AOT 自研链接器 | `[partial]` | Windows x64 `hello` 已用自研 COFF→PE32+ 链接器在干净 PATH 链出 0.01 MB 可执行文件；仅单例切片 |
| AOT 语言覆盖 | `[blocked]` | `tour`/`gc` 在代码生成阶段报 `AOT does not support type 'Player'`；struct/class/List/Map/JSON/DateTime 未 lowering |
| AOT 原生测试 | `[blocked]` | `wang test . --native` 24 个测试文件全 unsupported，根因同上 |
| 字符串内存 | `[partial]` | 旧版 54.8 GB → 本轮 1e6 约 514.66 MB（≈Go 515.75 MB）；但 2e6 仍 `0xC0000005` AV，未根因 |
| 字符串性能 | `[partial]` | `strings` AOT 63,255 ms vs Go 8,598 ms（7.36×）；`.len()` 等字符串方法未在 AOT 可用 |
| 输出一致性 | `[partial]` | 解释器 LF，AOT Windows 文本模式 CRLF；语义一致但裸字节不一致；`wang-http` 同问题 |
| 插件热更 | `[implemented: VM]` / `[blocked: AOT]` | 字段级迁移、`@default`、ABI 2、并发 v1=345/v2=240；AOT 宿主插件未打通 |
| 模块门禁 | `[partial]` | 编译期 `E_MODULE_DENIED` + VM 回查已通；AOT tree-shake 与产物符号证明仍 `[planned]` |
| `std.fs/std.os` | `[partial]` | 沙箱 capability、原子写、越界测试 41 绿；跨进程锁、locale、Unity VFS 未完成 |
| Unity 嵌入 | `[partial]` | C ABI v1、9 导出、8/8 测试；容器值跨边界、真 WebGL 构建未完成 |
| 跨平台 | `[blocked]` | Linux ELF/musl、macOS Mach-O、ARM64 未实跑；`--target` 直接失败 |
| MSI/安装 | `[blocked]` | WiX 7 CLI 不匹配；`install.ps1` 被默认 ExecutionPolicy 拦截 |
| 官方库 | `[implemented]` | 27 条清单，169 tests；bytemsg233/qcp 是 Go 仓库，无 `wang.toml`，需适配或标阻塞 |
| 观测 | `[partial]` | pprof 跨 worker 聚合；OTel 有 sink；AOT 插桩、OTLP 网络导出未完成 |

---

## 3. 速度优先的执行规则

1. **最多 6 条并行工作流 + 1 个集成 owner**。不再开 32 条车道；每条工作流只做一条可验收的主线。
2. **P0 停线**：G3（内存/字符串）和 G2（AOT 类型）未过，不启动新库、新语法、新站点功能。
3. **30–60 分钟一个合并批次**：每批必须可编译、可跑一条验收命令；不接受“先写三天再集成”。
4. **一个文件一个 owner**。公共契约 `ast.rs` / `parser.rs` / `checker.rs` / `builtins.rs` / `manifest.rs` / `main.rs` 由集成 owner 统一收口，其他车道提交 patch，不直接并发改。
5. **禁止假完成**：`cargo check` 过、产物存在、截图好看都不算；必须“命令 + 原始输出 + 数据”。
6. **阻塞 2 小时必须升级**：写清命令、错误、已排除项、需要谁/什么环境；不要静默卡住。
7. **先证据后优化**：性能修复必须先有复现脚本和基线，再改实现，再复跑同一脚本。
8. **不引入 VM 回退掩盖 native 失败**；语言特性不支持就硬失败并修，`auto` 只能对工具链缺失降级。

---

## 4. 六条工作流

### W1 — 内存 / 字符串（P0，第一优先）

**目标**：把字符串路径从“能跑”修到“敢对外说接近 Go”。

范围：

- `crates/wang-aot/src/runtime.c`：对象/缓冲区 free-list、concat 容量增长、临时句柄释放、arena 与引用计数边界。
- `crates/wang-aot/src/lib.rs`：字符串 lowering、临时值生命周期、`str.len` / `substring` / `contains` 等最小方法。
- `crates/wang-aot/src/runtime_types.c`：如字符串对象布局变更，同步类型运行时。
- `benchmarks/wang/strings.wang`、`benchmarks/run.ps1`、`docs/benchmarks.md`。

必须修：

1. `n≥2,000,000` 的 `0xC0000005`；给出根因（代码生成临时句柄 / 回收顺序 / 容量溢出 / 对齐）。
2. 1e6、5e6 两次长跑 RSS 不线性增长；目标 ≤2× Go。
3. AOT 输出统一 LF；去掉 Windows 文本模式转换；`wang-http` 同步。
4. 字符串 `+`、插值、比较、`.len()` 与解释器逐字节一致；补 `*.test.wang`。

验收：

```powershell
pwsh benchmarks\run.ps1 -SkipInterpreter
.\target\debug\wang.exe test benchmarks\wang\strings.wang --native
```

通过线：无 AV；1e6/5e6 均完成；RSS ≤2× Go；耗时 ≤3× Go；输出 diff 为空。

---

### W2 — AOT 类型系统 / 原生测试（P0）

**目标**：把 AOT 从“标量切片”扩到完整游戏业务子集。

范围：

- `crates/wang-aot/src/lib.rs` 的 `ClTy`、表达式/语句 lowering、方法/字段/索引/构造。
- `crates/wang-aot/src/runtime_types.c`。
- `crates/wang-core/src/checker.rs` 只由集成 owner 改契约段。
- `crates/wang-cli/src/native_test.rs` 的用例汇总。

必须 lowering：

- `struct` / `class` / `interface` / 枚举。
- `List<T>` / `Map<K,V>` / `Set<T>` / `Queue<T>` / 数组 / 下标读写。
- 字段访问、方法调用、构造字面量、`self`。
- `json` 值、`DateTime`、字符串方法。
- 全局可变变量、`main(args: [string])`。

验收：

```powershell
.\target\debug\wang.exe test . --native -j 8
.\target\debug\wang.exe build-bin examples\tour.wang --backend native --no-plugins -o build\aot-tour
.\build\aot-tour\tour.exe
```

通过线：24/24 文件通过、0 unsupported；`tour` / `gc` / `interface` / `class` 与解释器逐字节一致。

---

### W3 — 自研链接器 / 全平台（P1，Windows 先通）

**目标**：目标机不装 MSVC/cc/Rust/cgo，也能由 `wang` 自己产出原生单文件。

范围：

- `crates/wang-aot/src/linker/coff.rs`、`elf.rs`、`macho.rs`、`mod.rs`。
- `crates/wang-aot/src/chkstk.asm`、`build.rs`、`scripts/build-aot-runtime.ps1`。
- 运行时目标文件改为**可复现构建**，不再把手工 `.obj` 当唯一资产。

顺序：

1. Windows x64 完整 PE：多段、导入、重定位、静态数据、字符串表、取消/异常路径；`tour/gc/interface` 全过。
2. Windows ARM64：同结构，先交叉产物 + 运行验证。
3. Linux x64/ARM64 musl：ELF 头、段、动态/静态链接、入口、syscall 运行时。
4. macOS x64/ARM64：Mach-O、load commands、符号表、入口。

通过线：六目标产物在干净环境启动；`file` 显示静态/目标格式正确；无外部 C/C++/Rust 工具链调用。没有本机环境的平台用 QEMU/容器/交叉产物验证，不能只写 `[planned]`。

---

### W4 — 插件 / 热更（P1）

**目标**：游戏服务器不重启，直接切 v2 业务插件；可增删字段/方法/逻辑，可回滚。

范围：

- `crates/wang-core/src/loader.rs`、`wanglib.rs`、`interp.rs` 热更段。
- `crates/wang-aot` 的插件宿主/装载槽。
- `agent-rule/specs/hot-reload-modules/spec.md`、`docs/hot-reload.md`。

必须：

1. 先修默认 plugins 的 `build-bin` 崩溃：任意 `for` 循环 + `WANG_PLUGINS` 代码生成产出 `0xC0000005`；现状 `--no-plugins` 才能跑。这是 `cargo test --workspace` 的唯一红灯，优先于新功能。
2. v1→v2：新增字段取 `@default` 或零值；删除字段告警；类型不兼容拒载并保旧模块。
3. 方法新增/删除/签名变更；旧活跃帧安全返回；失败回滚。
4. 并发请求下切换不掉连接、不脏读；AOT 宿主可装载 `.wanglib`。
5. 游戏服务器示例：TCP + JSON + 插件切换，压测记录。

验收：`cargo test -p wang-core --test language`、热更三脚本、并发 298/298、AOT 插件 smoke。

---

### W5 — 工程 / 模块 / FS·OS / 宿主嵌入（P1）

**目标**：单 Git 仓库递归 N 个 Wang 项目；模块可禁用且产物真裁掉；Unity/Web 可嵌入。

范围：

- `wang.project.toml` 递归发现、`--all`、锁文件、build lifecycle plugin + template。
- `crates/wang-core/stdlib/fs.wang`、`os.wang`、`builtins.rs` 的 `sys.*`。
- `crates/wang-embed` C ABI、`values_abi.rs`、`examples/embed/`。
- `[modules]` allow/deny/profile。

必须：

1. `wang.project.toml` 单仓库发现 `apps/*`、`libs/*`、嵌套目录；`wang check/build/test --all` 逐个成员输出。
2. 禁用模块四层生效：编译期 `E_MODULE_DENIED`、LSP 不提示、AOT tree-shake 不打包、运行时 capability 拒绝。
3. `std.fs/std.os` 沙箱：路径穿越、symlink 逃逸、未授权读写删、原子写；Unity/Web 走宿主 VFS。
4. Unity C ABI：多实例、domain reload、host function、容器值跨边界、单线程协作调度；不需要真 Unity，但要有宿主模拟。
5. `wang new --template plugin` 生成可运行工程；build before/after/on_fail 生命周期可跑。

验收：`wang check --all`、`wang test .`、模块禁用反例、embed 8/8、Unity 模拟宿主脚本。

---

### W6 — 生态 / 观测 / 安装（P2，随 P0/P1 并行）

**目标**：常用库可用、线上可查、Windows 安装不再被 ExecutionPolicy 卡死。

范围：

- `libraries/` 独立仓库、`libraries.json`、`docs/libraries.md`。
- OTel sink/OTLP、AOT 插桩、pprof 跨 worker。
- `scripts/install.ps1`、新增 `install.cmd` 引导、`docs/install.md`、`site/`。
- WiX MSI 脚本。

必须：

1. 27 库状态逐个审计；`bytemsg233`、`qcp` 若仍是 Go 仓库，做 Wang 适配层或写清阻塞 API。
2. OTel collector 实测导出；AOT 函数进入/退出/分配事件可选插桩，默认关闭。
3. `install.ps1` 无法自我绕过 ExecutionPolicy：提供 `install.cmd` 或官方 `-ExecutionPolicy Bypass` 一行命令；README/站点写清。
4. MSI x64/ARM64 在 WiX 5/7 兼容层下实际产出并安装验证；不发布也要有本地产物。
5. 文档/站点只写已验证状态；体积统一 MB 两位小数。

---

## 5. 波次（按合并批次，不按日历）

### Wave 0 — 收口（今天，1–2 小时）

- 确认 dirty worktree 归属；能过的先提交 WIP，不能过的写 `BLOCKERS.md`（临时，不提交也可）。
- 跑 `cargo check --workspace`、`cargo test --workspace`、`wang test . -j 8`，把失败点登记到本文件 §2。
- 冻结 `main.rs`、`Cargo.toml`、`.gitignore` 给集成 owner。

### Wave 1 — P0（最先合并）

- W1 字符串内存/AV/CRLF。
- W2 AOT struct/class/List/Map/JSON/DateTime。
- W3 只做 Windows x64 完整 PE。
- W4 只做 v1→v2 字段/方法迁移回归。
- W5 只做 `wang.project.toml` + 模块门禁。
- W6 只做库审计 + install 引导。

**Wave 1 出口**：G3 全过、G2 至少 `tour/gc/interface/class` 原生过、`wang test . --native` 从 0/24 提到 ≥20/24。

### Wave 2 — 跨平台 / 插件 AOT / 宿主

- W3 Linux musl + macOS + ARM64。
- W4 AOT 插件宿主、并发切换、回滚。
- W5 Unity C ABI 容器值 + VFS + 单线程。
- W6 OTel + MSI。

**Wave 2 出口**：六目标可构建；插件 AOT smoke；embed 全绿；MSI 本地产物。

### Wave 3 — 1.0 收口

- 全门禁复跑；性能表重跑；文档/站点/安装器一致。
- 只修阻塞，不加新功能。
- 用户明确说“发布”才打 tag；否则停在可发布候选。

---

## 6. 文件所有权

| 角色 | 独占范围 | 规则 |
|---|---|---|
| 集成 owner | `Cargo.toml`、`Cargo.lock`、`.gitignore`、`crates/wang-cli/src/main.rs`、`PLAN.md`、`AGENTS.md`、构建脚本 | 所有公共契约改动经此收口；每批合并前跑全量门禁 |
| W1 | `crates/wang-aot/src/runtime.c`、字符串 lowering 段、`benchmarks/wang/strings.wang` | 不改 checker/parser；需要时向集成 owner 提 patch |
| W2 | `crates/wang-aot/src/lib.rs` 类型 lowering 段、`runtime_types.c`、`native_test.rs` | `checker.rs` 契约段只走集成队列 |
| W3 | `crates/wang-aot/src/linker/*`、`build.rs`、`chkstk.asm`、`scripts/build-aot-runtime.ps1` | 不改 CLI 参数；目标矩阵由集成 owner 接线 |
| W4 | `loader.rs`、`wanglib.rs`、`interp.rs` 热更段、hot-reload specs | 不改 `main.rs`；AOT 插件改动与 W3 协调 |
| W5 | `stdlib/fs.wang`、`stdlib/os.wang`、`sys.*`、`wang-embed/*`、project manifest | `builtins.rs` / `manifest.rs` 契约段排队 |
| W6 | `libraries/*`、`docs/libraries.md`、`docs/install.md`、`scripts/install.*`、`site/*`、MSI 脚本 | 不碰核心 Rust；库状态必须可复跑 |

**公共契约队列**：`ast.rs`、`parser.rs`、`checker.rs`、`builtins.rs`、`manifest.rs`、`main.rs`。同一时间只允许一个批次改；改前先写 spec，改后全量 `cargo test`。

---

## 7. 门禁命令

每批合并前至少跑：

```powershell
cargo check --workspace
cargo test --workspace
.\target\debug\wang.exe test . -j 8
```

按改动追加：

```powershell
# AOT 类型/字符串
.\target\debug\wang.exe test . --native -j 8
.\target\debug\wang.exe build-bin examples\tour.wang --backend native --no-plugins -o build\aot-tour
.\build\aot-tour\tour.exe

# 性能/内存
pwsh benchmarks\run.ps1 -SkipInterpreter

# 插件
cargo test -p wang-core --test language
# 并发热更脚本按 docs/hot-reload.md

# 工程/模块
.\target\debug\wang.exe check . --all
.\target\debug\wang.exe check <project> --profile unity

# 嵌入
cargo test -p wang-embed

# 安装/MSI
powershell -NoProfile -ExecutionPolicy Bypass -File .\scripts\install.ps1 -List
```

验收记录格式固定：`命令 → 原始输出摘要 → 通过/失败 → 证据文件`。没有原始输出的“已修复”不算。

---

## 8. 交接协议

- 换 agent 前：当前 agent 必须留下 `git status`、最近 commit、未提交文件清单、最后一条失败命令。
- 新 agent 第一轮只做 §0 + §2 复核，不改代码；确认 dirty tree 归属后再开 W1/W2。
- 分支：`w1-memory`、`w2-aot-types`、`w3-linker`、`w4-hotswap`、`w5-embed`、`w6-ecosystem`；集成 owner 合 `main`。
- 提交：Conventional Commits；一个批次一个主题；不把多个车道的公共契约混在一个 commit。
- 推送：默认本地 commit；用户明确说“发布/推送”才 push。禁止 tag/release。
- 不留“半成品资产”：生成的 `.obj`、`.exe`、`build/` 必须被 `.gitignore` 覆盖；运行时二进制要么可复现构建，要么明确标注临时。

---

## 9. 风险与停线规则

| 风险 | 信号 | 处理 |
|---|---|---|
| 字符串 AV 根因不清 | 2e6 仍 `0xC0000005`，或修复只靠加大 arena | 停 W2 新类型，先用最小 repro + ASAN/页保护定位；不接受“看起来好了” |
| AOT 类型爆炸 | 每加一种类型都改 lowering 大段 | 先做统一值表示/运行时对象模型，再批量接类型；禁止逐个打补丁 |
| 自研链接器范围失控 | 只支持 hello，遇到导入/重定位就退回外部链接器 | Windows PE 先闭环；ELF/Mach-O 复用同一目标文件抽象；不许偷偷调 cc |
| 平台环境缺失 | Linux/macOS/ARM64 无本机 | 用交叉产物 + QEMU/容器验证；没有证据就标 `[blocked]`，不写 implemented |
| 契约冲突 | 两个车道同时改 `checker.rs`/`main.rs` | 集成 owner 排队；后到者回退重做，不私补结构 |
| 假完成 | 文档写 implemented，但命令跑不出 | 回滚状态标签；把失败命令贴进 §2 |

**2 小时规则**：同一阻塞超过 2 小时，必须写“命令 + 错误 + 已排除 + 需要什么”，交给集成 owner 或用户决策；不要静默重试。

---

## 10. 完成定义

1. §1 七条门禁全部有本轮原始证据。
2. `cargo test --workspace` 全绿；`wang test .` 全绿；`wang test . --native` 无 unsupported。
3. AOT 六目标至少“构建 + 启动 + hello”通过；Windows x64 再跑 `tour/gc/interface/class`。
4. 字符串 1e6/5e6 无 AV，RSS ≤2× Go，耗时 ≤3× Go；输出逐字节一致。
5. 插件 v1→v2 字段/方法/逻辑切换、回滚、并发切换全过。
6. `wang.project.toml` 递归多项目、模块禁用四层、Unity C ABI 模拟宿主全过。
7. 文档/站点/安装器只写已验证状态；版本保持 `1.0.0`，等用户明确发布。

---

## 11. 一句话执行顺序

**先修字符串内存/AV 和 AOT 类型（W1/W2）→ 再把 Windows 自研链接器闭环（W3）→ 同时收插件 v1→v2（W4）与工程/模块/嵌入（W5）→ 最后补跨平台、OTel、MSI、安装引导（W3/W6）。**
