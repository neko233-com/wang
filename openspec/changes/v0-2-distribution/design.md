# 设计：v0-2 distribution

## D1. 站点形态：纯静态 + 运行时下载解析

不使用 SSR / 业务 Worker。首页与 docs 是手写 HTML + CSS；`app.js` 只做三件事：平台/架构检测、GitHub Releases 解析、镜像延迟探测。静态资产直接由 Cloudflare Workers assets-only 部署托管，无构建链、无运行时费用、无 wrangler 依赖。

## D2. Playground：真实 wasm，不用假截图

`scripts/build-site.ps1` 先重建 `wang-wasm`，复制到 `crates/wang-core/assets/wang_wasm.wasm`，再重建 CLI，最后 `wang build examples/tour.wang --target wasm -o site/playground`。产物是自包含的三件套；页面上的 Run 调真实 `wang_run_bundle`。

风险：语言 parser 改动后忘记刷新 wasm 资产，会跑旧语法。对策：构建脚本固定顺序；AGENTS 写死门禁；`site_smoke` 检查 wasm 大小下限。

## D3. 下载源：自动测速但不阻塞

资产名固定 `wang-<ver>-<target>.<ext>`，前端按 target 精确匹配，不做模糊猜测。`auto` 对同一 URL 的三个前缀发 `HEAD`（no-cors），3.6s 超时，取最快；全部失败回退 GitHub。选择写入 localStorage，避免每次刷新重复探测。

## D4. 版本与回滚：文件系统是事实源

安装器不覆盖旧目录，布局固定：

```
<prefix>/versions/v0.1.0/wang
<prefix>/versions/v0.2.0/wang
<prefix>/current -> versions/v0.2.0
```

回滚只改 `current`；断网也能切。Windows 用 junction（`cmd rmdir` 只删链接），Unix 用 symlink。`-List` / `-Use` 不需要重新下载。

## D5. 安装器不引 Rust HTTP 依赖

安装阶段不能依赖语言自身，也不能把 reqwest/tls 打进 CLI。PowerShell 用 `Invoke-WebRequest`；Unix 用 `curl`。校验 `SHA256SUMS` 后才切换 current，失败保留旧版本。

## D6. 交叉编译：Linux 必须 musl

Linux 目标机的 glibc 不可控，静态 musl 是发行约束。CI 用 `cross` 构建 `x86_64/aarch64-unknown-linux-musl`；`.cargo/config.toml` 强制 `+crt-static`；release 步骤用 `file` 硬校验（`statically linked` 或 `static-pie linked`），单二进制 > 8 MiB 直接失败。

## D7. 慢发布：draft 是闸门

Tag 只触发 draft release。这样即使 CI 成功，官网 API 也不会把半成品当 latest。人工核对五平台、SHA256、安装器与站点后才 publish。已发布资产不可覆盖，回滚靠旧版本目录或撤回 release 后重打 tag。

## D8. 部署：cf CLI

Cloudflare Workers 静态资产 Worker `wang`，自定义域 `wang.neko233.com`。部署命令固定 `cf deploy wang`（仓库封装为 `.\scripts\deploy-site.ps1`）；禁止 wrangler。cf 1.0 已移除 legacy Pages 的 `pages deploy`。部署后检查首页、`/docs/`、`/playground/`、`/404.html` 与 Release 下载 href。
