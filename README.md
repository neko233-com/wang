# Wang

Wang 是一门面向游戏行业设计的编程语言：客户端与后端同一门语言，含热更新、注解元数据；协程基础版已落地。解释器为基准实现，wang2cpp（AOT）native 已完整编译并运行，Wasm web bundle 已可产出；后端业务模块以 `.wanglib` 归档、可被 `run` 装载并热替换。官网与下载：[`wang.neko233.com`](https://wang.neko233.com)。完整状态见下方特性矩阵。

## 为什么为游戏而生

- **热重载**：`hot var` 全局跨重载保留状态；`wang run -w` 在运行中检测变更，于下一条语句安全点整工程换入新 program 并重启 `main`，长驻服务无需退出进程。`.wanglib` 同机制，适合后端业务模块热替换。
- **注解即元数据**：`@name(k = v)` 可标在 class/struct、字段、函数、全局上，`reflect.*` 内置命名空间可在运行时读取注解与类型结构，用于游戏对象与系统注册。
- **多后端执行**：解释器当前可用；wang2cpp native 已打通编译与链接，四类示例构建并运行通过；Wasm web bundle 可产出（`index.html` / `wang_wasm.wasm` / `bundle.json`）；最终要求各后端与解释器语义对齐。
- **异步模型**：参照 C# ETTask 与 Rust Future，目标是无 GC、可池化、零分配的异步模型，对后端热更友好。`async fn` / `await` 语法与确定性同步求值已落地（`await` 当前同步求值、不切线程）；无分配状态机、调度器、取消/超时仍为规划项。并发手段当前仍是 `go`。
- **内存模型方向（规划）**：值类型 + 所有权/借用 + 显式堆/arena 分配，尽可能无 GC；现有 `Rc<RefCell>` 引用计数仅作过渡。
- **Git tag 包管理，免私服**：依赖以 `git` + `tag`（或 `branch` / `path`）声明在 `wang.toml`，浅克隆到包缓存并生成 `wang.lock`。
- **内置网络与数据格式**：TCP / UDP / WebSocket 内置可用（native 目标），JSON / YAML 解析与序列化内置可用。

## 核心特性矩阵

状态随源码演进，探测命令见下方快速开始与 CLI 表。以下状态口径截至 2026-12-06 22:10 构建实测；标签含义：`[implemented]` 已实现并实机通过；`[partial]` 部分实现；`[planned]` 规划中或未接线。不要把 `partial` / `planned` 项当作生产可用。

| 能力 | 状态 | 入口或源码 / 实测依据 |
|---|---|---|
| 语法解析 / 类型检查 / 解释执行 | `[implemented]` | `crates/wang-core/src/parser.rs`、`checker.rs`、`interp.rs`；hello/tour 实机通过 |
| class/struct + 字段 + 注解 | `[implemented]` | `parser.rs`、`ast.rs`；`tour.wang`、`class.wang` |
| class 方法（隐式 self，参数参与运算） | `[implemented]（缺回归测试）` | 21:25 实测 `dbl(x) = x * 2` → `dbl=8`，`add(a, b) = a + b` → `add=3`；方法相关回归测试尚未入库 |
| 注解与反射 `reflect.*` | `[implemented]` | `checker.rs` 元数据；`builtins.rs` reflect 命名空间；`reflect.has/get/fields/field_type` 实机通过 |
| 热重载（hot var 保留状态，`run -w`） | `[implemented]` | 运行中后台重建 → `publish_reload` → VM 语句安全点整工程换入并重启 `main`；`interp.rs`、`main.rs`；实测 `src1` → `src2` 热替换 |
| 模块级热卸载 / 增量装载 | `[partial]` | `loader.rs` 全量重解析 + VM 重装，无按模块替换 |
| 热更模块（可独立热替换的模块） | `[partial]` | 同上，依赖增量装载落地 |
| go 协程 | `[implemented]（基础）` | `go worker(1, 3)` 实测可并发执行；调度为 `std::thread::spawn` 级，无结构化生命周期 / 取消机制 |
| `async fn` / `await`（语法与同步求值） | `[implemented]（截至 2026-12-06 22:10 构建实测）` | 语法 + 确定性同步求值已落地；`await` 当前同步求值、不切线程。实测 `run examples\async.wang` → `player = Neko, score = 427` / `async/await ok`。见 `openspec/specs/async-await/spec.md` |
| async 状态机与调度器 | `[planned]` | 尚未实现；含无分配状态机、调度、取消/超时、结构化生命周期。见 `openspec/specs/async-await/spec.md` |
| AOT / wang2cpp 原生编译 | `[implemented]` | hello / class / coroutine / tour 四类示例 AOT 构建并运行通过；验收方式 = 同一 `.wang` 在 AOT 产物与解释器下 stdout 逐字节一致 |
| 二进制品（原生二进制） | `[implemented]` | 经 `wang build-bin` / `wang build --target native` 产出 `*.exe`（AOT 已通） |
| Wasm web bundle | `[implemented]（Node 实测）` | `--target wasm` 产出 `index.html` / `wang_wasm.wasm` / `bundle.json`，内嵌预编译运行时；`node tests/wasm_smoke.mjs` 实跑 hello/tour/async 通过；浏览器需静态 HTTP 服务 |
| 并行测试 `wang test` | `[implemented]（基础）` | `@test` 函数被收集，`-j` 指定并行线程数；实测 `running 4 test(s) with 4 thread(s)`，4 passed |
| Taskfile 式 `wang task` | `[implemented]（基础）` | 根目录 `wang.tasks.toml` 可用，`task --list` 正常，`{{vars}}` 展开已支持 |
| Git tag 包管理 + `wang.lock` | `[implemented]` | `manifest.rs`；`wang get` |
| TCP | `[implemented]`（native） | `net.rs` |
| UDP | `[implemented]`（native） | `net.rs` |
| WebSocket | `[partial]`（native） | `builtins.rs` ws 命名空间（tungstenite）；未做端到端回环，`wss://` TLS 未启用 |
| JSON | `[implemented]` | `builtins.rs` json 命名空间（serde_json） |
| YAML | `[implemented]` | `builtins.rs` yaml 命名空间（serde_yaml） |
| 泛型容器 List/Map/Set/Queue | `[implemented]` | `types.rs`；`builtins.rs` |
| 用户自定义泛型 | `[planned]` | `parse_struct` 不接受类型参数 |
| `as` 类型转换 | `[implemented]` | `7 as f64`、`3.9 as i32` 解释器/AOT/Wasm 均通过；`parser.rs` 后缀 `as` + `ExprKind::Cast` |
| 内存 / GC | `[partial]` | 现行为 `Rc<RefCell<..>>` 引用计数过渡方案，无循环引用回收；目标是无 GC 内存模型（值类型 + 所有权/借用 + 显式堆/arena）。见 `openspec/specs/ownership-memory/spec.md` |
| `.wanglib` 热更包 | `[implemented]` | `build-lib` 产出源码归档 `.wanglib`，`run` 可装载执行；装载语义 = 卸载旧模块 + 装载新模块、新代码完全接管，不做 C# partial 式新旧同名类型共存。实测 `build-lib examples\tour.wang` → `1 module(s), 1 KB`，`run *.wanglib` 输出 tour 7 行。见 `openspec/specs/wanglib-packaging/spec.md` |
| 官网 / Playground / 下载版本选择 | `[implemented]（已上线）` | [`wang.neko233.com`](https://wang.neko233.com)；首页、docs、真实 wasm playground；GitHub / ghfast.top / gh-proxy.com 自动测速；旧版本可选；Cloudflare Workers 静态资产部署 |
| 安装 / 升级 / 回滚 | `[implemented]（脚本）` | `scripts/install.ps1` / `install.sh`；版本目录 + `current`，`-List` / `-Use`、`--list` / `--use`；SHA256 校验 |
| 交叉编译 / 发行矩阵 | `[implemented]（待首次 CI 实跑）` | Linux 双架构 musl 静态、Windows MSVC、macOS 双架构；`release.yml` 五目标 + draft release；单二进制 8 MiB 预算 |
| 体积目标（接近 Go） | `[implemented]（预算）` | release CLI 单文件 ≤ 8 MiB；AOT 示例产物约 385–449 KB；Wasm runtime 约 929 KB |
| LSP / 语法服务器 | `[planned]` | 无 |

## 安装

Release 提供五个平台的静态单文件：Windows x64、macOS arm64/x64、Linux x64/arm64（musl 静态，不依赖 glibc）。首个公开版本 [`v0.1.0`](https://github.com/neko233-com/wang/releases/tag/v0.1.0) 已发布；官网 [`wang.neko233.com`](https://wang.neko233.com) 会自动识别平台并从 GitHub / 镜像测速下载，GitHub API 限流时回退站点内置 `releases.json`。

```powershell
# Windows
irm https://wang.neko233.com/install.ps1 -OutFile install.ps1
.\install.ps1

# 查看 / 回滚到已安装版本
.\install.ps1 -List
.\install.ps1 -Use v0.1.0
```

```sh
# macOS / Linux
curl -fsSL https://wang.neko233.com/install.sh | sh

curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --list
curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --use v0.1.0
```

安装器保留 `versions/v<version>/`，切换 `current` 即升级或回滚；SHA256 校验失败不切换。交叉编译与发行细节见 [`docs/cross-compilation.md`](docs/cross-compilation.md)，安装细节见 [`docs/install.md`](docs/install.md)。发布后用 `gh workflow run verify-release.yml -f tag=vX.Y.Z` 复验三平台下载、校验、安装与运行。

## 快速开始（从源码构建）

环境：Rust 工具链（workspace，edition 2021）。以下命令在仓库根目录执行，PowerShell 可直接复制。

```powershell
# 构建，产物为 target\debug\wang.exe
cargo build

# 运行示例（单文件模式）
.\target\debug\wang.exe run examples\hello.wang
.\target\debug\wang.exe run examples\tour.wang

# 类型检查（对文件路径；仓库根目录不是 Wang 包，不要写 wang check .）
.\target\debug\wang.exe check examples\hello.wang

# 列出 wang.tasks.toml 中定义的任务
.\target\debug\wang.exe task --list

# 运行 Wang 一致性测试套件（-j 指定并行线程数）
.\target\debug\wang.exe test examples\tests.wang -j 8

# 运行 async/await 示例（语法 + 确定性同步求值）
.\target\debug\wang.exe run examples\async.wang

# 打包 .wanglib 并装载运行
.\target\debug\wang.exe build-lib examples\tour.wang -o build\tour.wanglib
.\target\debug\wang.exe run build\tour.wanglib

# AOT 原生二进制（wang2cpp + MSVC/g++）
.\target\debug\wang.exe build-bin examples\tour.wang -o build

# Wasm web bundle，并用 Node 实跑验证
.\target\debug\wang.exe build examples\tour.wang --target wasm -o build\wasm
node tests\wasm_smoke.mjs build\wasm

# TCP + UDP 回环
.\target\debug\wang.exe run examples\net.wang

# AOT 构建 native 产物，再运行产物与解释器输出逐字节比对
.\target\debug\wang.exe build --target native examples\tour.wang -o dist
.\dist\tour.exe

# 查看版本
.\target\debug\wang.exe version
```

已验证输出（debug 构建，截至 2026-12-06 22:10 构建实测）：

- `wang 0.1.0`
- `hello wang, total = 10`
- `tour.wang` 输出 7 行：List / Map / Set / Queue / JSON / YAML 全通
- `check examples\hello.wang`：`ok: 1 module(s), 1 function(s), 0 struct(s)`
- `task --list`：列出 build / check / fmt / run / test 五个任务
- `test examples\tests.wang -j 8`：`running 4 test(s) with 4 thread(s)`，`result: 4 passed, 0 failed, 4 total`
- `run examples\async.wang`：`player = Neko, score = 427` / `async/await ok`
- `build-lib examples\tour.wang`：`wanglib: wrote ...tour.wanglib (1 module(s), 1 KB)`；`run *.wanglib` 先打印 `[wanglib] installed tour v0.1.0 ...`，再输出 tour 7 行
- `build --target native examples\tour.wang -o dist`：产出 `tour.exe`，运行输出与解释器 tour 逐行一致；hello / class 同样 AOT 构建运行通过；coroutine 线程交错顺序不确定，事件集合一致
- `build --target wasm examples\hello.wang -o <dir>`：`wang wasm: wrote <dir> (bundle: 1 module(s), runtime: 929 KB)`，产物 `index.html` / `wang_wasm.wasm` / `bundle.json`
- `node tests\wasm_smoke.mjs dist\wasm-tour`：tour 7 行 + `wang wasm ok (abi 1)`
- `run examples\net.wang`：`tcp got=ping`、`udp got=pong`
- `run examples\watch.wang --watch`：运行中改文件后输出新代码，stderr `[wang] published new program (N module(s)) in X ms`
- `run app.wanglib --watch`：打印 `[wanglib] unload old + install new: ...`，新代码接管且 hot var 保留

## CLI 子命令

| 子命令 | 参数 | 状态 |
|---|---|---|
| `wang run [PATH]` | `-w/--watch`、`-- args...` | `[implemented]` 解释器执行；watch 进程内重载 |
| `wang check [PATH]` | — | `[implemented]` 打印 module/function/struct 计数 |
| `wang build [PATH]` | `--target native\|wasm`、`-o`、`--emit-cpp` | `[implemented]` 兼容入口：`--target native` 出二进制，`--target wasm` 出 web bundle；语义同 `build-bin` |
| `wang build-bin [PATH]` | `-o`、`--emit-cpp` | `[implemented]` AOT 出原生二进制 `*.exe`（wang2cpp） |
| `wang build-lib [PATH]` | `-o` | `[implemented]` 打包源码归档 `.wanglib`，可被 `run` 装载并热替换 |
| `wang test [PATH] [FILTER]` | `-j/--jobs`（默认 4）、`-v` | `[implemented]（基础）` `@test` 收集 + 并行执行 |
| `wang task [NAME]` | `--list`、`-- args` | `[implemented]（基础）` 读 `wang.tasks.toml`，`{{vars}}` 展开 |
| `wang new PATH` | `--lib` | `[implemented]` 生成 `wang.toml` + `src/` + `.gitignore` |
| `wang get [PATH]` | — | `[implemented]` 递归解析依赖并写 `wang.lock` |
| `wang add NAME` | `--git`、`--tag`、`--path`、`--project` | `[implemented]` 写 `[dependencies]` |
| `wang clean [PATH]` | — | `[implemented]` 删 `build/`、`dist/` |
| `wang version` | — | `[implemented]` |

## 目录结构

```
wang/
├── Cargo.toml                  # workspace：wang-core / wang-cli / wang-wasm
├── wang.tasks.toml             # Taskfile 式任务定义（check/fmt/build/test/run）
├── .cargo/config.toml          # Linux musl 静态链接（+crt-static）
├── rust-toolchain.toml         # stable + wasm32 + 双 musl target
├── crates/
│   ├── wang-core/
│   │   └── src/
│   │       ├── lexer.rs        # 词法：24 个关键字（含 async / await）、运算符、字符串插值、raw string、注释
│   │       ├── ast.rs          # 语法树节点（StructDecl 含 fields + methods）
│   │       ├── parser.rs       # 语法解析；公共契约
│   │       ├── checker.rs      # 类型检查 + 反射元数据（MetaType/MetaFn/MetaGlobal）；公共契约
│   │       ├── interp.rs       # 解释器 Vm：执行、hot 全局保留、reload_count
│   │       ├── builtins.rs     # 内置命名空间/函数/方法分派；公共契约
│   │       ├── loader.rs       # 模块装载：文件路径与包路径解析
│   │       ├── manifest.rs     # wang.toml / wang.lock / 包缓存；公共契约
│   │       ├── types.rs        # 类型系统（原始类型 + 内置容器）
│   │       ├── value.rs        # 运行时值
│   │       ├── driver.rs        # build() 编排：解析 → 检查 → CheckedProject
│   │       ├── host.rs          # 宿主接口（引擎嵌入 / 标准输出缓冲）
│   │       ├── source.rs        # 源文件、Span、Diagnostic 渲染
│   │       ├── net.rs           # TCP/UDP（仅 native 目标编译）
│   │       ├── codegen.rs       # wang2cpp 代码生成：产出 C++ 并调 MSVC 链接 native 可执行文件
│   │       ├── testing.rs       # 并行测试运行器（基础版：@test 收集 + -j 并行）
│   │       ├── tasks.rs         # wang.tasks.toml 任务运行器（基础版）
│   │       └── wasm_bundle.rs   # Wasm web bundle 打包（内嵌预编译运行时）
│   ├── wang-cli/src/main.rs     # CLI 入口（clap；当前源码 12 个子命令）
│   └── wang-wasm/src/lib.rs     # Wasm 运行时导出（wang_run / wang_run_bundle 等 ABI）
├── examples/                    # hello.wang / tour.wang / class.wang / coroutine.wang / tests.wang / async.wang
├── tests/cases/                 # 集成测试用例目录（由测试车道维护）
├── docs/                        # 语言参考、stdlib、AOT/Wasm/热更、安装与交叉编译
├── openspec/                    # 规格：project.md + specs/<capability>/spec.md + changes/
├── site/                        # 官网、文档页、Wasm playground 与安装器副本
├── scripts/                     # 站点构建/部署、跨平台安装器
├── deploy/                      # Cloudflare Workers 静态站点配置
└── editors/                     # 编辑器集成（vscode 高亮等）
```

## 示例

以下片段取自 `examples/tour.wang`，仅使用当前已实现子集；表达式语句、`let`/`var`/`return` 语句均以 `;` 结尾：

```wang
@version("1")
struct Player {
    name: string,
    hp: i32,
}

fn greet(p: Player) -> string {
    return "Player({p.name}, hp={p.hp})";
}

fn main() {
    let p = new Player { name: "Neko", hp: 100 };
    io.println(greet(p));

    let xs: List<i32> = list.new();
    for i in 1..6 {
        xs.push(i * i);
    }
    io.println("list len={xs.len()}");

    let doc = json.parse(r#"{"name":"wang","stars":5}"#);
    io.println("json name={json.as_string(json.get(doc, "name"))}");
}
```

已知边界：`for` 仅支持 `for i in 0..n` 区间形态，无 for-each；用户自定义泛型参数尚未开放（内置容器已泛型化）。

## 状态与路线图

总体规划见 `PLAN.md`，条目化路线图见 `docs/roadmap.md`。下一步：

1. 为 class 方法参数运算补回归测试入库，锁定当前行为。
2. 模块级增量装载：按模块替换 AST 与绑定，替代全量重解析 + VM 重装。
3. async 无分配状态机、调度器与取消/超时（语法 + 确定性同步求值已落地）。
4. `.wanglib` 增量热替换：旧模块卸载 + 新模块装载、新代码完全接管（归档与基础装载已通，不做新旧类型共存）。
5. 所有权/借用与 arena 内存模型，替换过渡性引用计数，朝无 GC 目标收敛。
6. 协程结构化生命周期与取消机制；并行测试补齐断言输出与名称过滤。
7. 用户自定义泛型类型参数；产物体积向 Go 量级对齐（靠简化语法，不砍泛型/反射）。

## 文档索引

- `docs/language-reference.md` — 语言参考（语法、类型、语句与表达式全量）
- `docs/stdlib.md` — 内置命名空间、函数与容器方法全量
- `docs/roadmap.md` — 路线图与里程碑
- `docs/aot.md` — wang2cpp AOT、原生二进制与已知边界
- `docs/wasm.md` — Wasm web bundle 与 JS API
- `docs/hot-reload.md` — 运行中整工程换入与 `.wanglib` 热替换
- `docs/install.md` — 安装、升级、回滚与镜像
- `docs/cross-compilation.md` — 五平台交叉编译与静态校验
- `openspec/project.md` — 项目范围与约束
- `openspec/specs/<capability>/spec.md` — 各能力规格
- `openspec/specs/async-await/spec.md` — 异步模型（语法/同步语义、状态机与调度器）
- `openspec/specs/wanglib-packaging/spec.md` — `.wanglib` 热更包与装载语义
- `openspec/specs/ownership-memory/spec.md` — 所有权/借用与无 GC 内存模型
- `editors/README.md` — 编辑器集成说明

## License

MIT，版权所有 (c) 2026 neko233-com。详见 `LICENSE`。

仓库：https://github.com/neko233-com/wang
