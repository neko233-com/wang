# 任务：v0-1-foundation

> 勾选规则：任务必须**可观察地通过**才能勾选；验收命令一律在仓库根目录执行。
> 源码推进（AOT、`go`、test/task、方法修复）由 MainAgent 车道完成，本变更负责把它们写进契约与文档。
> 编号 `T<阶段>-<序号>`，勾选后不得重排。

## 阶段 0 — 基线确认

- [x] **T0-1** 主干可跑：`wang run examples\hello.wang` → `hello wang, total = 10`；`wang run examples\tour.wang` → 7 行；`wang check examples\hello.wang` → `ok: 1 module(s), 1 function(s), 0 struct(s)`
- [x] **T0-2** 记录基线事实：关键字 22 个（现为 24，见 T2-6）；表达式/`let`/`var`/`return`/`import` 必须以 `;` 结尾；`as` 未接线；`cargo fmt --all --check` 失败（非门禁）

## 阶段 1 — 契约（OpenSpec）

- [x] **T1-1** `agent-rule/project.md`：三态标签、19 个 capability 索引、单条需求格式、验证入口
- [x] **T1-2** `specs/language-core/spec.md`（R1–R15）
- [x] **T1-3** `specs/{type-system-generics,annotations-reflection,interpreter,aot-wang2cpp,wasm-target,hot-reload-modules,package-registry-git}`
- [x] **T1-4** `specs/{stdlib-network,stdlib-serialization,testing-runner,task-runner,coroutines,gc-memory,engine-runtime,tooling-lsp}`
- [x] **T1-5** `specs/{async-await,wanglib-packaging,ownership-memory}`（2026-12-06 产品方向追加；async 与 wanglib 现已 `[implemented]`，ownership-memory 仍 `[planned]`）
  - 验收：每包含 ≥4 条需求；`wanglib-packaging` 写清"卸载旧模块 + 装载新模块、不做 C# partial"
- [x] **T1-6** `changes/v0-1-foundation/{proposal,design,tasks}.md`（proposal 含 A1–A8 与第 7 节目标契约；design 含 D1–D10）

## 阶段 2 — 使用者文档

- [x] **T2-1** `README.md`：定位、特性矩阵、快速开始（含 `task --list`、`test -j`）、CLI 表、目录树、示例、路线图、文档索引、License
- [x] **T2-2** `PLAN.md`：北极星、基线快照、里程碑、ASCII 架构、风险表、16 车道 + 4 条新增车道、并行协议、维护模板
- [x] **T2-3** `AGENTS.md`：必读顺序、改动纪律、语义对齐、门禁（含 AOT 逐值一致）、提交规范、发布流程、禁止清单
- [x] **T2-4** `docs/{language-reference,packages,stdlib,style-guide}.md`
- [x] **T2-5** `docs/{embedding,hot-reload,aot,wasm,roadmap}.md`
- [x] **T2-6** 文档同步 2026-12-06 第三次基线（22:10 构建实测）：AOT / wasm 打包 / `.wanglib` 装载 / `build-bin`·`build-lib` / `async`·`await` 全部 `[implemented]`；关键字 24 个；`as` 与 async 状态机/调度器仍 `[planned]`
- [x] **T2-7** 交叉链接自检：`README.md`、`PLAN.md`、`docs/**`、`agent-rule/**`、`editors/**` 内相对链接无死链
  - 实测：全仓 37 个 `.md`（排除 `target/`）相对链接扫描 0 命中 MISSING

## 阶段 3 — 工具链

- [x] **T3-1** `editors/vscode`：`package.json`、`language-configuration.json`、`syntaxes/wang.tmLanguage.json`、`README.md`、`LICENSE`、`.vscodeignore`
- [x] **T3-2** `editors/README.md`：编辑器支持总览
- [x] **T3-3** 语法高亮覆盖 2026-12-06 追加项：`async`、`await`、`go`、`hot var`、`@注解`、`r#"..."#`
  - 实测：`wang.tmLanguage.json` 命中 `async`/`await`，`ConvertFrom-Json` 通过
- [ ] **T3-4** 安装验证：`vsce package` 或复制到 `%USERPROFILE%\.vscode\extensions\`，打开 `examples/tour.wang` 与 `examples/coroutine.wang` 观察高亮

## 阶段 4 — 交付流水线

- [x] **T4-1** `.github/workflows/ci.yml`：三平台矩阵、fmt 非门禁、clippy 注释、smoke 断言、docs warning
- [x] **T4-2** `.github/workflows/release.yml`：tag 触发、四目标、zip、`action-gh-release`
- [x] **T4-3** `LICENSE`（MIT / neko233-com）+ `.gitignore`
- [ ] **T4-4** CI 接入 AOT 校验（2026-12-06 追加）：ubuntu job 跑 `wang build --target native examples\tour.wang -o dist` 并与解释器输出 `diff`
  - 验收：diff 为空；失败即非零

## 阶段 5 — 收尾

- [x] **T5-1** 全仓检索虚假声明：`tracing GC`、`自动回收`、`AOT 链接失败`（作为当前状态）均不应出现
  - 实测：仅剩否定句与"已作废"条目，无正向虚假声明
- [x] **T5-2** 回归：`run hello` / `run tour` / `test examples\tests.wang -j 8` / `task --list` 四条重跑，输出不变
  - 实测：`hello wang, total = 10`；tour 7 行；`4 passed, 0 failed, 4 total`；task 列表正常
- [ ] **T5-3** 输出改动文件清单（`README.md PLAN.md AGENTS.md LICENSE .gitignore docs/ agent-rule/ editors/ .github/`）

## 阶段 6 — 2026-12-06 产品方向（T6-1/3/4/7 已落地并实测；其余仍 `[planned]`）

- [x] **T6-1** `async-await` 契约落地：`async fn` 声明 + `await` 同步语义（v0.1）；状态机/调度器/取消标 planned
  - 实测：`wang run examples\async.wang` → `player = Neko, score = 427` / `async/await ok`；非 async 内 `await` 报 `` `await` is only allowed inside an `async fn` ``
- [ ] **T6-2** `ownership-memory` 契约：值类型 + 所有权/借用 + arena；`Rc` 降级为过渡；文档禁止出现 tracing GC
- [x] **T6-3** `wanglib-packaging` 契约：`.wanglib` 包结构、ABI 版本校验、"卸载旧模块 + 装载新模块"
  - 实测：`wang build-lib examples\tour.wang -o dist\tour.wanglib` → `wanglib: wrote ... (1 module(s), 1 KB)`；`wang run dist\tour.wanglib` → `[wanglib] installed tour v0.1.0 (1 module(s), entry tour.wang)` + 7 行输出；ABI 版本校验仍 `[planned]`
- [x] **T6-4** `build-bin` / `build-lib` 入口：`build` 保留 `--target native|wasm` 分流
  - 实测：`wang --help` 已列出两子命令；`build-bin` → `wang2cpp: built hello.exe`；`build-lib` → `wanglib: wrote ...`
- [ ] **T6-5** 后端运行时示例：TCP + JSON + 业务模块热更，`wang task` 启动
  - 验收（目标）：改模块后不停进程生效
- [ ] **T6-6** 体积指标：AOT 产物大小对比同功能 Go 程序，记录测量方式与阈值（接近 Go）
- [x] **T6-7** `PLAN.md` 四条新车道（⑰ async/无GC、⑱ wanglib/热更、⑲ build-bin/build-lib、⑳ 后端运行时）与依赖顺序入表

## 后续变更（登记）

| 变更 | 对应规格 | 首批任务 |
|---|---|---|
| `v0-2-checker-fix` | `type-system-generics` | 方法回归用例入库；`new T { }` 字段完整性校验补测 |
| `v0-3-async` | `async-await` | `async`/`await` 词法 + 语法；同步语义；状态机设计 |
| `v0-4-wanglib` | `wanglib-packaging` | `.wanglib` 容器格式；`build-lib`；装载/卸载与 ABI 校验 |
| `v0-5-backend` | `engine-runtime` / `hot-reload-modules` | 后端运行时骨架；模块热替换演练 |
| `v0-6-wasm` | `wasm-target` | 解释器编 wasm32；浏览器加载页 |

## 附录 A：链接自检命令（PowerShell）

```powershell
$root = "C:\Users\14170\Desktop\Code\neko233-Projects\wang"
Get-ChildItem $root -Recurse -Include *.md | Where-Object { $_.FullName -notmatch '\\target\\' } | ForEach-Object {
  $file = $_
  $text = Get-Content $file.FullName -Raw
  foreach ($m in [regex]::Matches($text, '\]\((\.{1,2}/[^)\s#]+\.md)')) {
    $rel = $m.Groups[1].Value
    if (-not (Test-Path (Join-Path $file.DirectoryName $rel))) {
      "MISSING: $($file.FullName) -> $rel"
    }
  }
}
```

## 附录 B：JSON 校验命令

```powershell
foreach ($f in @("editors\vscode\package.json","editors\vscode\language-configuration.json","editors\vscode\syntaxes\wang.tmLanguage.json")) {
  Get-Content (Join-Path "C:\Users\14170\Desktop\Code\neko233-Projects\wang" $f) -Raw | ConvertFrom-Json | Out-Null
  "$f OK"
}
```
