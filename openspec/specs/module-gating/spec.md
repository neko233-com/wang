# module-gating — 项目级模块开关、编译期裁剪与 capability 校验

> 范围：`wang.toml [modules]` 声明、profile 选择、check 阶段拒绝、可达性裁剪、产物证明、运行时 capability 断言、`.wanglib` 插件 capability gating。
> 不含：内置包自身实现（见 `stdlib-platform` / `stdlib-network`）、AOT 代码生成内部（见 `aot-wang2cpp` / `aot-plugin-host`）。
> 实现现状基线：2026-12-08。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| M1-manifest-model | `[modules]` allow/deny/profiles 清单结构 | [implemented] |
| M2-policy-resolution | deny 优先、profile 覆盖、未列即禁用的解析语义 | [implemented] |
| M3-check-rejection | 禁用模块在 check 阶段结构化报错 | [implemented]（部分：import 与 builtin 命名空间调用；反射按名取 / 插件 manifest 仍 planned） |
| M4-reachability-prune | 入口静态可达性扫描 + 未用禁用模块不进产物 | [planned] |
| M5-artifact-proof | 产物符号 / 字符串扫描证明禁用模块未进入产物 | [planned] |
| M6-runtime-capability | VM 启动校验引用模块集合 ⊆ 允许集合，越界结构化拒绝 | [implemented]（VM 装载回查；完整注册表枚举仍 planned） |
| M7-plugin-gating | `.wanglib` manifest 声明所需模块，装载前校验 | [implemented 装载链路；宿主工程策略覆盖 pending] |

---

### M1-manifest-model — 清单结构 [implemented]

`wang.toml` MUST 支持 `[modules]` 段：`allow`（模块名数组）、`deny`（模块名数组）、`profiles`（命名 profile 表，每项同样含 `allow` / `deny`）。

- 依据：`crates/wang-core/src/manifest.rs`（`ModulePolicy` / `ModuleProfile`）
- 序列化：与 `[dependencies]` / `[build]` 同级；缺省时为空策略集合。

#### 场景
- **Given** 清单写 `allow = ["core", "http"]`、`deny = ["gpu"]`，**When** 解析清单，**Then** 策略模型保留两组名单与 profile 表，不报错。

### M2-policy-resolution — 策略解析语义 [implemented]

`ModulePolicy::is_allowed(module, profile)` MUST 按以下规则判定：

1. 选中 profile 存在时，其 `allow` 替换默认 `allow`；否则用默认 `allow`。
2. 生效 `deny` = 默认 `deny` ∪ 选中 profile 的 `deny`；deny 始终优先于 allow。
3. 模块不在生效 allow 集合中视为禁用；命中 deny 一律禁用。
4. 策略解析层面：未知 profile 名回退默认集合。CLI 层 `--profile <name>` 在 `validate_profile` 中前置校验，未知名直接报错并列出可用 profile（不静默回退）。

- 依据：`manifest.rs::ModulePolicy::effective_allow` / `is_allowed`；`Project::is_module_allowed` 暴露给调用方。
- 测试：`crates/wang-core/tests/test_module_policy.rs`（默认 / profile / 未知 profile / 同名单 deny 压 allow 四组用例）。

#### 场景
- **Given** 默认 allow `core/http/json`、deny `gpu`；profile `server` allow `core/http/db/otel`，**When** 分别在默认与 `server` 下判定，**Then** `json` 在默认下允许、在 server 下禁用；`gpu` 两种口径均禁用。

### M3-check-rejection — check 阶段结构化拒绝 [implemented]（部分）

被禁用模块的引用在 `check` 阶段产出结构化错误：错误码 `E_MODULE_DENIED` + 模块名 + 声明处 span + 允许列表 note；退出非 0；**不**静默跳过或回退解释器运行。

已落地（2026-12-08 实测）：

- `import <mod>;` 外部包导入：`loader.rs` 在进入模块图前判策略；编译内置包（`builtin_packages::lookup` 命中，如 `datetime` / `cron`）绕过策略。
- `mod.*` 形式的 builtin 命名空间调用：`checker.rs::check_call` 在 `check_builtin` 之前判策略，禁用则返回 `Type::Error`。
- 诊断结构：`source.rs::Diagnostic` 新增 `code: Option<String>`；`Diagnostic::error_code(...)` 构造；渲染首行 `error: [E_MODULE_DENIED] <message>`。`code` 为 `None` 时既有诊断格式不变，保持兼容。

仍 planned：

- 反射入口按字符串名取被禁用模块的函数 / 类型：静态不可判定，需运行时反射拦截（随 M6 处理）。
- 插件 manifest 声明所需模块：随 M7 插件车道接入。

- 错误文案是接口一部分：拒绝时带模块名、引用位置与允许列表（note: `allowed modules: ...`）。
- 实测：`--profile web` 下 `http.get(...)` 报 `builtin module \`http\` is disabled...`（span 指向调用处）；默认策略下 `json.parse(x)` 同样报错；空策略（无 `[modules]` 段）整体放行，不限制任何模块。

### M4-reachability-prune — 可达性裁剪 [planned]

构建期 MUST 从入口函数做静态可达性扫描；不可达且被禁用的模块代码不进入产物。

- 与 AOT 车道约定接口（待 AOT 实现）：`Build::prune_modules(&HashSet<String>)` —— CLI / core 把裁剪后保留的用户模块集合传入；AOT 侧据此剔除对应代码。本车道**不得**改动 `crates/wang-aot/**`。
- 解释器 / VM bundle 侧：裁剪边界另行约定，不得宣称已做代码剔除。

### M5-artifact-proof — 产物证明 [planned]

裁剪生效后，必须能扫描产物（PE / ELF 符号 + 字符串）确认被禁用模块名与其 builtin 绑定字符串不出现。

- 验收脚本（待写）：`tests/module-prune.ps1`，流程为 build → dumpbin / `findstr`（或等价字符串扫描）→ 断言禁用模块标识缺失；附裁剪前后产物体积对比（MB，两位小数）。

### M6-runtime-capability — 运行时 capability 断言 [implemented]（部分）

VM 装载完成后回查：被加载程序引用的模块集合（从 `CheckedProject.resolutions` 的 `Res::Builtin` 命名空间提取）MUST ⊆ 注入的允许集合；越界 MUST 返回结构化诊断（`E_MODULE_DENIED`）并终止装载，不允许只打印警告继续跑。

- 接线：`Vm::set_allowed_modules(Option<&BTreeSet<String>>)`（`None` = 不设限）；`Vm::load` 在装载全局初始化前回查，违例回滚旧工程并返回 `Vec<Diagnostic>`。CLI `wang run` 从 `Build.allowed_modules` 注入。
- 测试：`crates/wang-core/tests/test_runtime_gate.rs`（受限 VM 拒绝越界模块；不设限放行）。

仍 planned：

- **完整注册表枚举**：builtins 命名空间 / stdlib 包 / 反射暴露模块的全量注册表当前未集中登记（`builtins.rs` 无注册表清单）；运行时只能回查程序静态引用集合。待运行时车道在启动路径注册一份模块清单后，再做“已注册 ⊆ 允许”的全量断言。
- 宿主嵌入 / `.wanglib` 装载路径注入：`wang-host/**` 由插件车道接入；CLI 侧已注入，host 侧接口（`Vm::set_allowed_modules`）见跨车道备忘。

### M7-plugin-gating — 插件 capability gating [implemented 装载链路；宿主工程策略覆盖 pending]

`.wanglib` header 携带 `required`（所需模块集合）与烘焙 `policy` 快照；`open` 装载前用 `ModulePolicy::is_allowed` 校验，超集拒绝并诊断 `module <X> not allowed by profile <Y>`，旧模块继续服务。

- 依据：`wang-core/src/wanglib.rs`（`LibHeader.required/policy`、`check_capabilities`）、`tests/wanglib_gate.rs`、`tests/hotswap-smoke.ps1` gate 档；ABI 升至 2。
- 遗留 [pending]：宿主进程把自身工程 manifest 策略作为 `host_policy` 覆盖传入（当前 AOT/嵌入宿主未携带工程清单）；check 阶段对禁用模块引用的结构化报错仍属 M3。

## 诊断机器可读

`Diagnostic.code` 携带稳定错误码，命名规范 `E_<UPPER_SNAKE>`。当前已落地 / 待登记：

| 错误码 | 类别 | 状态 |
|---|---|---|
| `E_MODULE_DENIED` | 模块策略拒绝（import / builtin 命名空间 / 运行时越界） | [implemented] |
| `E_TYPE` | 类型不匹配 | [planned] |
| `E_UNDEFINED` | 未定义符号（变量 / 函数 / 别名） | [planned] |
| `E_ARITY` | 调用参数个数或类型不匹配 | [planned] |
| `E_AOT_UNSUPPORTED` | AOT 后端不支持的构造 | [planned] |

`wang check` / `wang run` 支持 `--error-format json`；每条诊断输出一行 JSON，字段固定：

```json
{"code":"E_MODULE_DENIED","severity":"error","message":"...","file":"main.wang","line":2,"column":5,"end_line":2,"end_column":13,"notes":[]}
```

- 无位置信息时 `file` / `line` / `column` / `end_line` / `end_column` 为 `null`。
- 同一输入两次运行 JSON 必须逐字节相同（字段顺序、notes 顺序固定）；确定性由 `tests/test_diagnostic_json.rs` 断言。
- 默认文本格式不变；`--error-format` 缺省为 `text`。

## 跨车道接口备忘

- core 已暴露：`Project::is_module_allowed(module: &str, profile: Option<&str>) -> bool`；`ModulePolicy::effective_allow(profile) -> BTreeSet<String>`。
- 待 AOT 车道实现：`Build::prune_modules(&HashSet<String>)`（按保留模块集合剔除代码）。
- 已接入：loader 导入判定、checker builtin 命名空间调用判定（M3 主体）；VM 装载回查（M6）。
- 待反射 / 运行时车道：反射按名取禁用模块的拦截；集中登记 builtin 命名空间 / stdlib 包 / 反射模块全量注册表。
- 待 host / 插件车道：宿主嵌入与 `.wanglib` 装载路径调用 `Vm::set_allowed_modules(...)`；`.wanglib` 装载前 capability 校验（M7）。
