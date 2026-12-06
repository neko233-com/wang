# AGENTS.md — Wang 项目贡献规则

本文件面向后续 AI 与人类贡献者。改动前先读，遵守可执行命令与边界。事实口径以仓库内规格与实机验证为准；不确定的能力标 `[planned]`，不得写成已可用。

## 开工前必读顺序

1. `README.md` — 项目定位、特性矩阵、CLI 与目录结构
2. `openspec/project.md` — 项目范围、约束与非目标
3. `openspec/specs/<capability>/spec.md` — 所改能力的规格
4. `docs/language-reference.md` — 语法与类型参考

改动某能力前，先读完对应 spec；spec 缺失或与源码冲突时，先补 spec 再写代码。

## 改动纪律

- 任何语法 / 语义改动必须三处同步：`openspec/specs/` 规格、`docs/` 文档、测试用例。只改源码不改文档，不予合入。
- **解释器语义是基准**：`crates/wang-core/src/interp.rs` 的行为定义语言语义；AOT（wang2cpp）与其他后端必须与解释器对齐。
- **AOT 验收标准**：同一 `.wang` 在解释器与 AOT 产物下 stdout 逐字节一致——退出码、`io` 输出、全局状态（含 hot var 重载后的值）逐项比对；任一不一致即验收失败。
- AOT 现状（截至 2026-12-06 构建实测）：hello / class / coroutine / tour 四类示例 native 构建并运行通过；门禁以稳定快照为准，后端对齐回归不得回退。
- 新增内置函数 / 命名空间：先在 `docs/stdlib.md` 登记签名与行为，再实现。
- 报错文案是接口的一部分：改错误提示前检查是否被测试或文档引用。

## 文件所有权与并行开发

- 并行车道划分见 `PLAN.md`（16 路车道）；每车道独占自己负责的文件，车道之间不得互相改动对方文件。
- 以下为 **公共契约** 文件，任何车道改动都必须评估对其他车道的影响，并在提交说明中列出受影响车道：
  - `crates/wang-core/src/ast.rs`
  - `crates/wang-core/src/parser.rs`
  - `crates/wang-core/src/checker.rs`
  - `crates/wang-core/src/builtins.rs`
  - `crates/wang-core/src/manifest.rs`
- 禁止事项：
  - 不得跨车道修改对方独占文件；确需改动先协调归属车道。
  - 不得在公共契约上做不兼容改名 / 删字段而不更新全部引用。
  - 不得在 `tests/` 目录下新建 `.wang` 用例（测试用例由测试车道维护）。

## 质量门禁

提交前必须在仓库根目录跑通：

```powershell
cargo check --workspace
cargo test
```

- `cargo check --workspace` 必须通过。
- `cargo test` 必须通过。
- **Wang 一致性测试已可用**：`wang test` 基础版落地，`@test` 函数收集与 `-j` 并行已通；改动语言语义后应跑：

  ```powershell
  .\target\debug\wang.exe test examples\tests.wang -j 8
  ```

- **任务运行器已可用**：`wang task` 基础版落地，读根目录 `wang.tasks.toml`；可用 `wang task check`、`wang task build`、`wang task test` 代替手敲对应命令（`wang task test` 内含 Rust 测试 + Wang 一致性套件）。
- **fmt / clippy 当前非门禁**：`cargo fmt --all --check` 当前失败，源码尚未 rustfmt 化；不得在文档或 CI 中声称 fmt 通过。后续计划：先补格式化并单独提交一次纯格式改动，再将 `cargo fmt --all --check` 与 `cargo clippy --workspace -- -D warnings` 收紧为门禁。
- **AOT 构建已纳入门禁**：改动代码后需确认 native AOT 仍可构建，且与解释器输出一致。验收命令对：

  ```powershell
  .\target\debug\wang.exe run examples\tour.wang
  .\target\debug\wang.exe build --target native examples\tour.wang -o dist
  .\dist\tour.exe
  ```

  两次 stdout 必须逐字节一致（diff 为空）。门禁以稳定快照为准。

- **Wasm 门禁**：改动 parser / checker / interp 后必须重建 `wang-wasm` 并把 `target\wasm32-unknown-unknown\release\wang_wasm.wasm` 复制到 `crates\wang-core\assets\wang_wasm.wasm`，再重建 CLI；否则产物仍跑旧语言。冒烟命令：

  ```powershell
  .\target\debug\wang.exe build examples\tour.wang --target wasm -o dist\wasm-tour
  node tests\wasm_smoke.mjs dist\wasm-tour
  ```

- **站点门禁**：改 `site/` 后必须本地起 HTTP 服务检查首页、`/docs/`、`/playground/` 无 404，并跑 `node tests\site_smoke.mjs`。部署只允许 `cf` CLI 的 assets-only Worker（`.\scripts\deploy-site.ps1` / `cf deploy wang`），禁止 wrangler；cf 1.0 已移除 legacy Pages 的 `pages deploy`。发布后 `.\scripts\sync-releases.ps1` 刷新 `site/releases.json`，保证 GitHub API 限流时下载区仍可用。

- **交叉编译门禁**：发布前 Linux 必须是 `x86_64-unknown-linux-musl` 与 `aarch64-unknown-linux-musl` 静态产物；Windows 为 `x86_64-pc-windows-msvc`；macOS 同时出 `aarch64-apple-darwin` 与 `x86_64-apple-darwin`。静态验证用 `file`，必须显示 `statically linked` 或 `static-pie linked`；禁止发布依赖 glibc 的 Linux 二进制。
- **async 冒烟**：改动语言语义后，`run examples\async.wang` 必须输出 `player = Neko, score = 427` 与 `async/await ok`：

  ```powershell
  .\target\debug\wang.exe run examples\async.wang
  ```

- **`.wanglib` 冒烟**：`build-lib` 归档后 `run` 装载执行，输出须与解释器 tour 7 行一致：

  ```powershell
  .\target\debug\wang.exe build-lib examples\tour.wang -o build\tour.wanglib
  .\target\debug\wang.exe run build\tour.wanglib
  ```

- **Wasm 冒烟**：`build --target wasm` 后必须用 Node 实际执行 bundle，不能只看文件是否生成：

  ```powershell
  .\target\debug\wang.exe build examples\hello.wang --target wasm -o dist-wasm
  node tests\wasm_smoke.mjs dist-wasm
  ```

  修改 `crates/wang-wasm` 后必须重建并更新内嵌运行时资产：`cargo build -p wang-wasm --target wasm32-unknown-unknown --release`，再把 `target\wasm32-unknown-unknown\release\wang_wasm.wasm` 复制到 `crates\wang-core\assets\wang_wasm.wasm`。
- **构建入口**：`build-bin` 出原生二进制；`build-lib` 出 `.wanglib` 源码归档；`build` 保留 `--target native|wasm` 兼容入口。文档不得把三者混写。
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
  3. AOT 与解释器 stdout 逐字节一致；Wasm Node 冒烟通过
  4. 文档中的特性状态与矩阵一致，无把 `partial` / `planned` 写成已可用
  5. 版本号、CHANGELOG、tag 三者对齐
  6. draft release 中五个平台产物齐全，`SHA256SUMS` 可校验
  7. 三平台安装脚本各实跑一次，`-List` / `--use` 回滚切换成功；发布后用 `gh workflow run verify-release.yml -f tag=vX.Y.Z` 复验（Windows x64 / macOS arm64 / Linux x64）
  8. `site/` 首页、docs、playground 与下载版本选择器在 `wang.neko233.com` 验证通过
  9. Linux 产物为静态 musl；三平台产物在 workflow 产物中可见
- 发布后如需回滚：切换旧版本目录或撤回 release 并重新打 tag；禁止覆盖已发布版本的产物文件。

## 官网与分发

- 官网源码在 `site/`，静态托管到 Cloudflare Workers 静态资产，域名 `wang.neko233.com`；配置在 `deploy/cloudflare.config.ts`。
- 部署工具只允许 `cf` CLI（Cloudflare 官方 CLI）；禁止 wrangler。cf 1.0 的 `cf pages deploy` 已废弃，使用 `.\scripts\deploy-site.ps1` 或 `cf deploy wang`。
- 下载源由站点前端自动测速选择 GitHub 直连 / `ghfast.top` / `gh-proxy.com`，并允许手动切换；版本列表来自 GitHub Releases，旧版本必须可选。
- 安装脚本 `scripts/install.ps1` 与 `scripts/install.sh` 必须保留已安装版本目录，支持 `-List` / `--list` 与 `-Use` / `--use` 回滚。
- 资产命名固定为 `wang-<version>-<target>.zip`（Windows）或 `.tar.gz`（Unix），安装脚本依赖该命名，不得随意改动。

## 禁止清单

- 不得引入未在 spec 中声明的语法糖。
- 不得把 `[planned]` 的 async 状态机/调度器、所有权/无 GC 内存模型写成已支持；`async fn`/`await` 同步求值、`.wanglib`、`build-bin`/`build-lib` 已落地，但其边界（无状态机、无增量热替换）须如实标注。
- 不得让 `extern` 声明或未知注解静默失败：未实现 / 未识别项必须显式报错。
- 不得在 stdlib 新增命名空间而不更新 `docs/stdlib.md`。
- 不得改动 `.rs` / `Cargo.toml` / `Cargo.lock` / 构建脚本（文档类任务期间）。
- 不得执行未经授权的 `git init` / `commit` / `push`；发布由维护者通过 tag 触发 `.github/workflows/release.yml`，或明确授权后执行。
