# 本地验收 · 2026-12-14

- Windows x64 / MSVC Rust 1.100.1，基线 `f6c24a7194fc0dc0513689f018def1b59c8b38e3` 加本变更；CLI SHA256 `430AF48C6D730944B388284C08501F49CB4274472855085550850CD2BE602419`。
- `pwsh -NoProfile -File scripts/verify-main.ps1 -Jobs 8 -Stable` 退出 0。严格 VM 串行、8 路及 native 各通过 56,218 项；四项为预期 Windows 跳过，native 无失败、无 unsupported。路径与测试名清单摘要一致。
- 全量 OpenSpec 127 项通过，CLI 集成用例 43 项通过。生成语料 51,968 项各跑 VM 串行/并行与 native 串行/并行；不叠加计数。21 组差分样例、32 个 worker 通过。
- `node tests/site_smoke.mjs` 退出 0；临时 loopback HTTP 服务对 `/`、`/docs/`、`/playground/` 均返回 200。
- 只签收构建后端选择的本地改动。未签收新版本的跨平台兼容性，也未运行 BlackEngine、移动端或 freestanding Windows 插件热更。
