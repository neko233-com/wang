# 任务：v0-2-distribution

> 勾选规则：任务必须可观察地通过才能勾选；验收命令在仓库根目录执行。
> `v0.1.0` 已发布；官网、五平台资产、下载区与三平台安装器线上验证通过（`Verify Release` run 47664685890）。

## 阶段 1 — 静态站

- [x] **T1-1** `site/index.html`：首页定位、执行模型、热重载、语言、标准库、下载、docs CTA、404
- [x] **T1-2** `site/styles.css` / `site/app.js`：深色编辑风、响应式、代码 tab、复制、reveal
- [x] **T1-3** `site/docs/`：安装、第一段、CLI、语法、class、注解、泛型、async、热更、wanglib、构建、包、测试、状态边界
- [x] **T1-4** `site/playground/`：由 `scripts/build-site.ps1` 生成真实 wasm playground，`node tests/wasm_smoke.mjs site/playground` 通过
- [x] **T1-5** `site/assets/`、`404.html`、`robots.txt`、`sitemap.xml`、`_headers`
- [x] **T1-6** `node tests/site_smoke.mjs` → `site smoke ok`

## 阶段 2 — 下载与安装

- [x] **T2-1** `app.js` 读取 GitHub Releases，平台/架构/版本选择；无 Release 时显示待发布，不伪造链接
- [x] **T2-2** 镜像自动测速（GitHub / ghfast.top / gh-proxy.com）与手动切换
- [x] **T2-3** `scripts/install.ps1`：Windows 安装、SHA256、版本目录、junction、`-List` / `-Use`
- [x] **T2-4** `scripts/install.sh`：macOS/Linux 安装、SHA256、版本目录、symlink、`--list` / `--use`
- [x] **T2-5** `scripts/build-site.ps1`：重建 wasm → 复制资产 → 重建 CLI → 生成 playground → 复制安装器
- [x] **T2-6** 首次 Release 后三平台安装器实跑，回滚切换通过（`Verify Release` run 47664685890：Windows x64 / macOS arm64 / Linux x64 均安装并运行；Windows junction 切换本地复测）

## 阶段 3 — 交叉编译

- [x] **T3-1** `.cargo/config.toml` 强制 musl `+crt-static`
- [x] **T3-2** `rust-toolchain.toml` 声明 wasm 与双 musl target
- [x] **T3-3** `cargo check -p wang-cli --target x86_64-unknown-linux-musl` 通过
- [x] **T3-4** `release.yml` 五平台矩阵、`cross`、strip、8 MiB 预算、`file` 静态校验、draft release
- [x] **T3-5** 首次 tag 后 workflow 五 job 全绿（`v0.1.0` 实测）
- [x] **T3-6** `docs/cross-compilation.md`、`docs/install.md`、AGENTS 交叉编译门禁

## 阶段 4 — 发布与线上

- [x] **T4-1** `AGENTS.md` / `PLAN.md` §10 慢发布 checklist 与官网/分发章节
- [x] **T4-2** 打 tag `v0.1.0`，检查 draft 五平台资产与 `SHA256SUMS`（五资产齐全，Windows zip SHA256 实校）
- [x] **T4-3** 人工发布 draft，官网下载区出现 v0.1.0 与旧版本选择（Chrome 渲染验证下载 href）
- [x] **T4-4** `.\scripts\deploy-site.ps1` 以 cf CLI assets-only 部署到 Worker `wang`（cf 1.0 已移除 legacy Pages 部署）
- [x] **T4-5** 绑定 `wang.neko233.com`，验证 HTTPS、首页/docs/playground、404
- [x] **T4-6** 线上下载 Windows/macOS/Linux 各一次，安装器回滚一次（`Verify Release` run 47664685890 三平台安装并运行；Windows `-Use` 切换回滚通过）

## 验收命令

```powershell
node tests\site_smoke.mjs
cargo check -p wang-cli --target x86_64-unknown-linux-musl
.\target\debug\wang.exe build examples\tour.wang --target wasm -o site\playground
node tests\wasm_smoke.mjs site\playground
```

```bash
cf deploy wang
curl -I https://wang.neko233.com
```

> cf CLI 1.0 已移除 legacy Pages 的 `pages deploy`；静态站走 assets-only Worker。
> 仓库内使用 `.\scripts\deploy-site.ps1`，配置在 `deploy/cloudflare.config.ts`。
