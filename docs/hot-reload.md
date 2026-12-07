# 热重载与模块装卸

> 状态口径：`[implemented]` 的部分有源码依据且可复现；`[planned]` 的部分是目标设计，不得当作已有能力。
> 嵌入 API 见 [`./embedding.md`](./embedding.md)；规格目录约定见 `../openspec/specs/hot-reload-modules/spec.md`（规划路径）。

## 1. 已实现机制 [implemented]

源码依据：`crates/wang-core/src/interp.rs`（`Vm::load`、`reload_count`）、`crates/wang-core/src/parser.rs` 与 `checker.rs`（hot 约束）、`crates/wang-cli/src/main.rs`（`wang run -w` 轮询与重装循环）。

### 1.1 `hot var` 声明规则

- 热更全局只能用 `var` 声明，语法为 `hot var <名>: <类型> = <初始化>;`。
- 写成 `hot let` 或非可变声明时编译期报错：
  - parser 错误原文：`` `hot` globals must be declared with `var` so their state can be restored ``（`parser.rs`）；
  - checker 错误原文：`` `hot` globals must be mutable ``（`checker.rs`）。
- 普通 `var` / `let` 全局不是 hot，重载时按非 hot 处理（见第 2 节）。

```wang
hot var hp: int = 100;      // 热更保留
var tick: int = 0;          // 非 hot，重载重置
let MAX_LEVEL = 60;         // 不可变全局，重载后按初始化表达式重建
```

### 1.2 重装时的值保留规则

`Vm::load(project, preserve_hot)` 在 `preserve_hot = true` 时（`interp.rs`）：

1. 先克隆旧工程的全局表；旧工程中 `hot = true` 的全局进入候选保留集。
2. 遍历新工程全局：
   - hot 全局：若旧值存在且类型匹配（`value_type_matches`），保留旧值并**跳过初始化表达式**；类型不匹配则回退默认值。
   - 非 hot 全局：取类型默认值，再执行初始化表达式。
3. 初始化失败时回滚：旧工程、旧全局表、旧函数表、旧结构体表与旧 `reload_count` 全部恢复，本次重装不生效。
4. `reload_count` 在旧工程存在的前提下每次成功 `load` 加 1；首次加载不计数。

类型匹配判定（`value_type_matches`）覆盖：`bool`、各宽度整型/无符号型、`float32`/`float64`、`string`、`json`、数组、`List`、`Map`、`Set`、`Queue`、结构体对象；其余组合不匹配，回退默认值。

### 1.3 CLI 文件监听与运行中整工程换入

`wang run [PATH] -w`（`main.rs` `cmd_run`）的流程：

1. 首次 `build(path)` 成功后 `vm.load(program, false)`，主线程进入持久执行（可以是 `while true` 服务循环）。
2. 启动后台 watcher 线程：每 **200ms** 对参与构建的文件列表取快照（路径 → 修改时间，`take_snapshot`）。
3. 快照变化时重新 `build(path)`（**全量重建**：loader 重新解析全部模块，见第 4 节），成功后通过 `Vm::publish_reload(slot, program)` 把新 program 放入共享槽，不直接改 VM。
4. VM 在执行每条语句前调用 `take_pending_reload()`。取到新 program 后立即 `load(new_program, true)` 保留 hot 全局，并抛出一个带 `reload` 标记的内部错误，沿当前调用栈回卷到 `Vm::run()` 顶层。
5. `Vm::run()` 捕获 reload 标记后重新查找新工程的 `main` 并进入；旧 `main` 的栈帧与旧函数表被丢弃，新代码完全接管。
6. watcher 打印发布日志：

```text
[wang] published new program (N module(s)) in MS ms
```

7. 重建失败时打印诊断并刷新监听文件列表，旧 program 继续运行；`await`/`io` 输出不受影响。

这条路径已用长驻循环实测：运行中把 `src1` 改为 `src2`，stdout 从 `src1 n=1` 切到 `src2 n=1`，证明不是等程序退出后才重跑。

### 1.4 `reload_count`

`Vm.reload_count: u64`（pub 字段）记录成功换入次数。嵌入方可读取它判断脚本是否发生过热更，或在日志中关联第几次热修。

### 1.5 `.wanglib` 整模块热替换 [implemented]

`wang run app.wanglib --watch` 使用同一套安全点机制，区别只在加载源：

1. 启动时 `wanglib::open(path)` 读取归档、校验 ABI、重建 `CheckedProject`，再 `vm.load(program, false)`。
2. watcher 监控 `.wanglib` 文件的 mtime；变化时重新 `open` 并 `publish_reload`。
3. VM 在安全点整工程换入，日志为：

```text
[wanglib] unload old + install new: <name> v<version> (N module(s)) in MS ms
```

4. 归档损坏或 ABI 不匹配时打印 `[wanglib] reload rejected: ...`，旧模块继续运行。

`vm.load(new_program, true)` 的实际装载语义：

- 旧工程的函数表、类型表、非 hot 全局全部丢弃；旧模块独有的函数在新工程中不可见。
- 新工程的函数、类型、全局全部装入；新代码完全接管。
- `hot var` 按 §1.2 的类型匹配规则保留旧值。
- 不做 C# `partial` 式新旧同名类型共存，也不保留旧模块函数供旧调用链继续执行。

回归测试 `crates/wang-core/tests/language.rs::wanglib_reload_unloads_old_module_code` 验证：第一个 `.wanglib` 定义 `old_only` 与 `hot var generation = 1`，运行输出 `a:1:1`；第二个 `.wanglib` 定义 `new_only` 与 `generation = 2`，替换后输出 `b:1:2`（hot 值保留 1、新代码执行 2），并断言 `old_only` 已从 `project.functions` 消失、`new_only` 存在。

CLI 双版本实测：`wang run app.wanglib -w` 先输出 `v1:1:1`；把同一路径替换为 v2 归档后，stderr 打印 `[wanglib] unload old + install new: v2 v0.1.0 ...`，stdout 切到 `v2:1:2`（`generation` 保留 1，新函数返回 2），旧函数不再执行。

`.wanglib` 是源码归档 + 解释执行，不是二进制；ABI 当前为 1，magic 为 `WANGLIB\x01` 后接 JSON header（entry/files/links）。

## 2. 语义边界：重载时各类状态的命运

| 状态位置 | 示例 | 重载（`preserve_hot = true`）时的命运 | 依据 |
|---|---|---|---|
| hot 全局 | `hot var hp: int = 100;` | 类型匹配则保留旧值，跳过初始化；不匹配回退默认值 | `interp.rs` `load` / `value_type_matches` |
| 非 hot 可变全局 | `var tick: int = 0;` | 重置为类型默认值，重新执行初始化表达式 | `interp.rs` `load` |
| 不可变全局 | `let MAX_LEVEL = 60;` | 重载后按新工程的初始化表达式重建，不保留旧值 | `interp.rs` `load` |
| 局部变量 | 函数体内 `let k = 3;` / `var y = 2;` | 不跨重载保留；换入后从新 `main` 重新开始，旧栈帧在安全点回卷时丢弃 | `interp.rs` 作用域表；`Vm::run` reload 分支 |
| 方法栈 / 在途调用帧 | 正在执行的函数调用链 | 在语句安全点检测到新 program 后，当前调用链以 reload 标记回卷并丢弃；不会出现旧帧继续执行旧函数体的长期共存 | `interp.rs` `exec_stmt` / `run`；watcher `publish_reload` |

> 已知边界：当前重载是**整工程替换**。若脚本在持有资源（网络连接、文件句柄、协程）的状态下被替换，旧资源的析构时机没有专门保证。协程在 wasm32 下不可用（见 [`./wasm.md`](./wasm.md)）；native 下协程由独立线程跑独立 VM 实例。

## 3. 一致性规则

### 3.1 hot 变量的约束 [implemented 机制，约束为使用规范]

能放进 `hot var` 的状态应满足：

- **可复制、可比较**：保留路径只做类型匹配与值克隆，不做深序列化；容器内若持有循环引用，克隆行为受 `Rc<RefCell<..>>` 引用计数约束。
- **幂等**：重载后脚本从 `main` 重新进入，hot 变量承载的是跨轮次必须延续的状态（血量、累计计数、缓存）；不承载只能在单次运行内推导的临时量。
- **类型稳定**：热修时不要改 hot 变量的类型；改类型会命中"不匹配 → 回退默认值"，等于状态清零。

### 3.2 版本化迁移钩子 [planned]

> 尚未实现。规划注解形式：`@hot_migrate(version = 2)`。

- 每个 hot 全局带一个版本号；旧值进入新工程时，若版本落后，按注册的迁移钩子从旧版本值转换到新版本值，而不是直接回退默认值。
- 钩子链按版本顺序执行；无法迁移的值回退默认值并产生诊断。
- 该能力依赖第 4 节的模块级元数据与反射表（`checker.rs` 的 `Reflection`）落地。

## 4. 模块装载/卸载设计 [基础实现 completed，按模块增量 planned]

### 4.1 现状：整包模块替换已实现，CLI 监听为全量重建

`.wanglib` 路径已实现“旧模块卸载 + 新模块安装”的整包替换（§1.5）：`vm.load(new_program, true)` 丢弃旧函数表/类型表/非 hot 全局，装入新工程，`hot var` 保留。回归测试断言旧模块独有函数消失、新模块函数可调用。

`wang run -w` 每次检测到变化仍调用 `build(path)`：`loader::load` 从入口文件开始**重新解析全部模块**，checker 重新检查整个工程，再由 VM 在语句安全点整体替换函数表、结构体表、全局表并重启 `main`。这条路径是整工程重建，不是按单 module 粒度的 AST 局部替换，也没有旧模块析构回调与跨模块引用失效检测。

### 4.2 目标设计：按模块增量装卸（在整包替换之上）

> 以下为规划方案 [planned]，对应 `openspec/specs/hot-reload-modules/spec.md`。

**模块标识与符号表版本**

- 每个模块有稳定 `module id`（文件路径 + 包名派生），模块内符号以 `模块 id + 符号名` 为键。
- 每个模块维护符号表版本号；重建时只对内容哈希变化的模块重新检查，产出新版本符号表。

**两阶段切换**

1. **装载阶段**：编译新模块版本，构建新符号表；先不替换 VM 中的旧表。
2. **校验阶段**：检查跨模块引用——被调用函数签名、被实例化结构体字段、被访问全局是否兼容；不兼容则拒绝本次热更并保留旧版本。
3. **切换阶段**：无在途帧占用旧模块时，把旧模块符号表替换为新版本；旧模块进入析构流程（释放其持有的宿主资源回调）。

**活跃帧保护**

- 记录每个函数帧所属的模块版本；旧版本模块只要仍有在途帧，就保留代码与数据直到帧退出。
- 新调用一律走新版本；跨版本调用通过符号表版本路由，不允许旧帧直接进入新函数体。

**引用失效检测**

- 结构体字段增删、函数签名变更属于不兼容变更：校验阶段报错，提示需要走重启流程或迁移钩子。
- 兼容变更（函数体修改、内部局部变量调整、新增可选字段）允许模块级替换。

### 4.3 验收标准（模块级热更）[planned]

- 工程含两个以上模块；只修改其中一个模块的函数体，触发热更后：
  - 仅该模块被重新检查与替换，其他模块的 VM 帧与符号表不失效；
  - 其他模块中正在执行的调用链继续使用旧版本直到帧退出；
  - `reload_count` 增加，日志标明替换的模块 id；
  - 输出与手动重启后的结果在兼容变更下一致。
- 不兼容变更（签名/字段变更）被校验阶段拒绝，旧版本继续运行并给出诊断。

## 5. 后端与客户端热更场景

### 5.1 游戏服务器 [planned 场景落地，hot var 机制已实现]

| 场景 | hot var 放什么 | 不能热更 / 需走重启的部分 |
|---|---|---|
| 战斗逻辑热修 | 房间内玩家血量、连击数、战斗阶段标记等跨轮次状态 | 协议结构、网络消息序列化格式；连接句柄本身 |
| 配置热更 | 缓存的数值表副本（热更后由脚本重新加载配置覆盖） | 配置文件 schema 的不兼容变更 |
| 脚本化 AI |  AI 状态机当前状态、仇恨目标引用、累计仇恨值 | 行为树节点签名变更；与原生引擎交互的 extern 接口签名 |

策略：服务器进程常驻，逻辑模块走模块级热更（第 4 节）；hot var 只存必须延续的会话状态。不兼容改动（函数签名、字段增删、协议字段）不在热更内处理，按发版重启流程发布。

### 5.2 客户端 [planned 场景落地，hot var 机制已实现]

| 场景 | hot var 放什么 | 不能热更 / 需走重启的部分 |
|---|---|---|
| UI 脚本 | 当前面板状态、输入焦点、暂存的表单值 | UI 控件原生类型、布局树结构、引擎侧组件绑定 |
| 数值表 | 运行中缓存的表数据，热更后刷新 | 表结构字段增删；与存档格式耦合的持久化字段 |

策略：客户端热更限于脚本层表现逻辑与数值；原生对象、场景资源、存档结构不随脚本热更。签名变更或字段增删一律提示重启客户端。

### 5.3 变更类型处理策略（通用）

| 变更类型 | 处理 |
|---|---|
| 函数体修改（签名不变） | 兼容，允许热更（当前实现为整工程替换；模块级替换见第 4 节） |
| 新增函数 / 新增可选字段 | 兼容，校验通过后可热更 |
| 修改函数参数类型 / 返回类型 | 不兼容，拒绝热更，需重启或迁移钩子 |
| 删除/重命名字段、改变字段类型 | 不兼容，拒绝热更，旧存档/对象需迁移 |
| hot 全局改类型 | 不兼容；当前实现回退默认值，规划走 `@hot_migrate` |

## 6. 实操：验证进程内热重载

> 用仓库已构建的 `target\debug\wang.exe`，或先 `cargo build`。下列步骤不创建测试文件，脚本内容直接写在你自己的工程目录里。

1. 准备一个单文件脚本 `hot.wang`：

```wang
hot var counter: int = 0;
var log: string = "boot";

fn main() {
    counter += 1;
    io.println("tick = {counter}, log = {log}");
}
```

2. 第一个终端启动监听：

```powershell
.\target\debug\wang.exe run hot.wang -w
```

首轮输出 `tick = 1, log = boot`，随后等待文件变化。

3. 第二个终端修改 `log` 的初始值（或函数体内输出文本），保存。观察第一个终端出现类似：

```text
[wang] reloaded 1 module(s) in 3 ms (reload #1)
tick = 2, log = edited
```

4. 核对行为：
   - `counter`（hot）跨重载累加：第二次为 2，第三次为 3；
   - `log`（非 hot）每次重载回到新文件中的初始值；
   - 再改 `hot var counter` 的类型（例如改成 `float64`），类型不匹配，保留路径失效，计数回退默认值。

5. 验证失败回滚：在脚本里写一个初始化即报错的全局（如除零），重载时旧工程状态不被替换，诊断通过 `render_diagnostics` 输出。
