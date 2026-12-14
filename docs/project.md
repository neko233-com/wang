# 多项目工作区、构建钩子与工程模板

> 源码依据：`crates/wang-core/src/project.rs`（工作区发现）、`crates/wang-core/src/manifest.rs`（`[build]` 钩子配置）、`crates/wang-cli/src/main.rs`（`--all`、生命周期包装、`new --template`、`build-bin --backend`）。
> 包与依赖规则见 [`./packages.md`](./packages.md)；任务运行器见 [`./libraries.md`](./libraries.md) 与 [`../openspec/specs/task-runner/spec.md`](../openspec/specs/task-runner/spec.md)。

状态锚点：2026-12-07 debug 构建实测；下文标注 `[implemented]` 的条目均在本机跑通。

## 1. `wang.project.toml` 工作区 `[implemented]`

### 1.1 文件格式

仓库根放一个 `wang.project.toml`，用 `[workspace]` 段声明成员包：

```toml
[workspace]
members = ["apps/*", "libs/foo"]
```

| 字段 | 类型 | 默认值 | 说明 |
|---|---|---|---|
| `members` | string 数组 | `[]` | 成员包相对路径；条目可含 `*` 通配符（匹配单段目录名） |

- 路径相对工作区根解析；支持显式目录（`libs/foo`）与通配目录（`apps/*`）。
- 通配符只匹配**一段**目录名；`*` 不跨路径分隔符。
- 命中的基目录会继续**递归向下**收集所有含 `wang.toml` 的嵌套 Wang 项目；`build` / `dist` / `target` / `.git` / `.deploy` 目录跳过。

### 1.2 命令与输出

`check` / `build` / `test` 支持 `--all`，在当前路径向上查找 `wang.project.toml`：

```text
wang check --all
wang build --all
wang test --all
```

- 逐个成员执行；每个成员打印一行：`member <name> (<relative-path>) ... ok` 或 `... failed: <原因>`。
- 末尾打印汇总行：`workspace: <N> member(s), <M> ok, <K> failed`。
- 任一成员失败，命令退出码非 0；其余成员仍继续跑完。
- **没有** `wang.project.toml` 时，行为与单包完全一致（`Project::discover` 原路径不变）。

### 1.3 边界

- 工作区只做发现与逐个执行；**不解析**成员之间的依赖拓扑，不做成员级构建排序。
- 成员包自身的 git / path 依赖解析规则不变（见 [`./packages.md`](./packages.md) §3）。
- `--all` 仅支持 `check` / `build` / `test`；`run` / `pprof` / `analysis` / `build-bin` / `build-lib` 不批量执行。
- 显式成员路径不存在时直接报错；通配符无命中视为空成员集，不报错。

## 2. 构建生命周期钩子（Wang 脚本）`[implemented]`

`wang.toml` 支持 `[build]` 段，声明在构建 / 测试 / 打包前后由**解释器**执行的 Wang 脚本：

```toml
[package]
name = "mygame"
version = "0.1.0"
entry = "src/main.wang"

[build]
before = "scripts/before.wang"
after = "scripts/after.wang"
on_fail = "scripts/on_fail.wang"
```

| 字段 | 说明 |
|---|---|
| `before` | 主操作开始前执行；失败即中止，不进入主操作 |
| `after` | 主操作成功后执行；失败按操作失败处理 |
| `on_fail` | 主操作失败后执行；其失败不覆盖原始错误 |

语义：

- 钩子脚本路径相对包根解析；脚本本身也是 Wang 程序，`fn main()` 返回非零整数即失败，运行时错误同样失败。
- 钩子失败透传退出码：`before` 失败 → 中止后续；主操作失败 → 先跑 `on_fail`，再返回原始错误；`after` 失败 → 返回钩子错误。
- **只允许 Wang 脚本**；不提供、也不允许在 `wang.toml` 里塞外部 shell 命令。
- 挂载点：`build`（含 `build-cpp` / `build` native）、`test`、打包（`build-bin`、`build-lib`）。`check` 不挂钩子。

示例脚本 `scripts/before.wang`：

```wang
fn main() {
    Io.Println("[hook] before build");
}
```

失败钩子示例（退出码 1）：

```wang
fn main() -> int {
    Io.Println("[hook] failing on purpose");
    return 1;
}
```

## 3. `wang new --template` `[implemented]`

```text
wang new <path>                  # 默认最小工程（应用或 --lib 库包）
wang new <path> --template plugin # 可运行热更插件工程
wang new labels --template extension # Wang 语言扩展库（已写待验），见 language-extensions.md
```

`plugin` 模板生成：

| 文件 | 作用 |
|---|---|
| `wang.project.toml` | 工作区描述，`members = ["."]` |
| `wang.toml` | 包清单，含 `[build]` before / after 钩子示例 |
| `src/main.wang` | 入口，引用热更模块 |
| `src/plugin.wang` | 热更模块：`hot var` + 导出函数 |
| `tests/main.test.wang` | `@test` 用例；测试文件后缀固定为 `*.test.wang` |
| `scripts/before.wang` / `scripts/after.wang` | 生命周期钩子示例 |
| `.gitignore` | 忽略 `build/` / `dist/` |

生成后在工程目录直接可用：

```text
wang test            # 收集 *.test.wang 并发执行
wang test --native   # 用原生 AOT 二进制跑 *.test.wang；不支持的构造计入 unsupported
wang run             # 解释执行入口
```

## 4. `build-bin` 后端选择 `[implemented: core subset]`

`wang build-bin` 新增 `--backend auto|native|vm`，默认 `auto`；旧的 `--vm` 标志保留，等价于 `--backend vm`。

| 后端 | 行为 |
|---|---|
| `auto` | 先试原生 AOT（`wang_aot::build_bin`）；失败时先打印 `[wang] build-bin: native AOT unavailable: <原因>`，再打印 `[wang] build-bin: falling back to the vm bundle backend`，然后走 VM 包 |
| `native` | 只走原生 AOT；失败即非 0 退出，错误附带可执行修复建议（含 AOT 报告的 suggestion），不降级 |
| `vm` | 直接打包运行时 + `.wanglib` 负载，不尝试 AOT |

错误分类以 `wang-aot` 的类型化 `AotError` 为准（`kind()` / `is_degradable_to_vm()`）：

- 仅工具链类问题（`ToolchainMissing` / `ToolchainFailure`）允许在 `auto` 下降级到 VM 包。
- 不支持的语言特性（`UnsupportedFeature`）与配置错误（`Config`）**不降级**：`auto` 与 `native` 一样显式报错，避免用解释器包掩盖原生后端缺口。
- `--target` 交叉编译仍只走 AOT 路径；bundle 产物仅限本机。

## 5. 模块能力开关 `[modules]`（check 拒绝 + VM 装载回查 + native AOT 裁剪已落地）

`wang.toml` 可声明允许 / 拒绝的模块集合，用于按 profile 限制可用模块：

```toml
[modules]
allow = ["core", "http", "json"]
deny = ["gpu"]

[modules.profiles.server]
allow = ["core", "http", "db", "otel"]
```

解析语义（已落地，见 `manifest.rs::ModulePolicy`）：

- `deny` 优先于 `allow`：同一模块同时出现在两边时按禁用处理。
- 命名 profile 覆盖默认 `allow`；profile 的 `deny` 与默认 `deny` 取并集。
- 未出现在任何生效 allow 列表里的模块视为禁用。
- `check` / `build` / `test` / `build-bin` / `run` 均支持 `--profile <name>`；未知 profile 前置报错并列出可用 profile。
- 清单无 `[modules]` 段（空策略）时整体放行，不限制任何模块。

编译期拒绝（2026-12-08 实测）：被禁用模块的外部包 `import` 与 `mod.*` builtin 命名空间调用在 `check` 阶段报 `E_MODULE_DENIED`（错误码 + 模块名 + span + 允许列表 note），退出非 0，不静默回退解释器。

**内置包授权变更（已写待验）**：内置包免写依赖声明，不再免模块授权。受限工程应把实际使用的内置包和传递依赖加入生效 allow，并保留各自的宿主命名空间授权。例如 `import bigint as wide;` 检查 `bigint`，不是 `wide`；选中 profile 的 deny 仍压过 allow。文件路径导入不根据同名文件推断包权限。无策略工程无需改动。

内存构建按导入取嵌入源码；VM 在迁移旧状态前同时回查原始包名和宿主命名空间。新生成的 `.wanglib` 保存构建所选 profile 的生效快照，非整个工程的可选 profile 列表；打开时将头部 required 与实际导入包名取并集。该行为不等于完整宿主授权或归档签名校验。

运行时回查：VM 装载完成后比对程序引用的模块集合 ⊆ 允许集合；越界返回结构化 `E_MODULE_DENIED` 诊断并终止，不打印警告继续跑。`wang run` 从构建结果注入允许集合；宿主嵌入 / `.wanglib` 装载路径由 host 车道接入同一接口。

native AOT 裁剪（2026-12-10 实测）：`build-bin --backend native` 把清单 `[modules].deny`（含选中 profile 的 `deny` 并集）连同 CLI `--prune=<name>,...` 一起作为裁剪集合注入 `Build.pruned_modules`。AOT 后端按模块可达性处理：被裁模块的用户函数体、模块全局 / 静态数据不发射；可达扫描一旦碰到被裁模块的函数，或代码生成碰到被裁 builtin 命名空间调用，**编译期直接报错**（不生成调用、不拖到链接期崩）。`--profile` 透传不变。VM bundle（`--backend vm` / `build-lib`）不做代码剔除，仍走 check 拒绝 + VM 装载回查。

> 已写待验：native 构建按实际生成的调用声明运行时导入，并在 `wang.pack.json` 记录[保留路径与对象、映像证据](native-retention.md)。能证明调用被拒、对象未声明某个符号和最终制品没有对应代码或数据，是三件不同的事。

诊断机器可读：`check` / `run` 支持 `--error-format json`，每条诊断一行 JSON（`code` / `severity` / `message` / `file` / `line` / `column` / `end_line` / `end_column` / `notes`）；默认文本格式不变，同一输入两次 JSON 逐字节一致。

> 边界：反射按字符串取模块、完整能力注册表及插件宿主权限仍要分别核验。按需导入不是运行时安全边界，见 [module-gating](../openspec/specs/module-gating/spec.md)。

## 6. 已知缺口

- 工作区不提供成员间依赖排序、并行执行或成员级环境变量覆盖。
- 钩子目前在 CLI 进程内用解释器串行执行；不支持钩子参数注入与钩子间共享状态。
- `build-bin` 原生后端仍是 core subset，语言面缺口见 [`./aot-cranelift.md`](./aot-cranelift.md)。
