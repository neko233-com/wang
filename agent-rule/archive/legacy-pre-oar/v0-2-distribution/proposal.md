# 提案：v0.2 distribution — 官网、安装器、交叉编译与慢发布

- 变更 ID：`v0-2-distribution`
- 状态：implemented（`v0.1.0` 已发布，官网与五平台资产线上验证通过）
- 关联规格：[`../../specs/distribution/spec.md`](../../specs/distribution/spec.md)、[`../../specs/wanglib-packaging/spec.md`](../../specs/wanglib-packaging/spec.md)

## 1. 为什么现在做

语言已经具备可运行的解释器、AOT、Wasm、`.wanglib` 与运行中热重载，但对外仍缺三层：

| 缺口 | 现状 | 后果 |
|---|---|---|
| 没有官网 | 只有 GitHub README | 新用户无法在 30 秒内理解定位、看到真实代码、下载正确平台 |
| 没有安装器 | 手工解压 | 升级与回滚不可控，Linux glibc 版本会制造“能下不能跑” |
| 发布靠手工 | 无 draft 纪律 | 可能只发一半平台，或把未验证版本推给用户 |

本变更把“语言能跑”收口为“用户能拿到、能升级、能回滚、能验证”。

## 2. 变更内容（in scope）

1. **静态官网** `site/`：首页、`/docs/`、真实 `wang-wasm` playground、下载区、404、SEO。
2. **下载编排**：GitHub Releases API；平台/架构/版本选择；GitHub / ghfast.top / gh-proxy.com 自动测速与手动切换。
3. **安装器**：`scripts/install.ps1`、`scripts/install.sh`；版本目录、`current` 切换、`-List`/`-Use` 回滚、SHA256 校验。
4. **交叉编译矩阵**：Linux 双架构 musl 静态、Windows MSVC、macOS 双架构；单二进制 8 MiB 预算；静态链接硬校验。
5. **draft release**：tag 只产 draft；五平台资产、`SHA256SUMS`、安装脚本齐全后才人工 publish。
6. **Cloudflare 静态资产 Worker**：Worker `wang`、域名 `wang.neko233.com`，只允许 `cf` CLI 部署（`cf deploy wang`）。

## 3. 明确不做（out of scope）

- 不做账号系统、在线包 registry、付费/下载统计。
- 不提供移动端原生包（Android/iOS）；Wasm 已在浏览器覆盖。
- 不在本站点内嵌完整书籍；完整规格仍以仓库 `docs/` 与 `agent-rule/` 为准。
- 不用 wrangler；静态站只走 `cf` CLI 的 assets-only Worker，不引入 SSR/业务 Worker。

## 4. 影响分析

| 影响面 | 说明 |
|---|---|
| 用户 | 可自动识别平台下载；安装后可用版本目录回滚 |
| 发布 | 发布从“推 tag”变为“推 tag → 检查 draft → 人工 publish” |
| 构建 | CI 从 4 目标扩到 5 目标；Linux 改 musl，需 `cross` |
| 体积 | 官网约 1 MB（含 wasm）；CLI 仍保持静态单文件 |
| 兼容 | 不改变语言语义；不改变 `.wanglib` ABI |

## 5. 验收

- `node tests/site_smoke.mjs` 通过；首页/docs/playground 本地 HTTP 无 404。
- 首次 `v0.1.0` draft 包含五平台资产与 `SHA256SUMS`。
- Windows 10/11、macOS、Linux 各安装一次，`-List`/`-Use` 回滚成功。
- `https://wang.neko233.com` 首页、docs、playground、下载链接线上可用。
- Linux 产物 `file` 输出包含 `statically linked` 或 `static-pie linked`。
