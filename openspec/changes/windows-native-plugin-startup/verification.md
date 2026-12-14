# Windows x64 本机验收 · 2026-12-14

- 使用 MSVC Rust 1.100.1、MSVC 14.44.35207，基线 `e35ed25` 加本变更。CLI SHA256: `9D901C40AAF0610776390C73706A774E1C37F01C7C1AA1045D96E0B972B8B2EC`；freestanding COFF SHA256: `62E43127679E87D30EDB348E17725D840B31EA13A2656D71B349DCCEF322833A`。
- 基线在 `WANG_PLUGIN` 指定 v1 时直接输出原生 hello，而不是插件 v1。修复后通过 `pwsh -NoProfile -File scripts/verify-windows-player.ps1 -Wang target/debug/wang.exe`。构建清单确认 `bin-aot` 与自链接 PE，而不是 hosted 链接路径。
- 确认默认和空值执行原生入口、中文路径单次加载、插件关闭、错误 ABI 和归档目标拒绝、当前工作目录不参与宿主搜索、同目录宿主和内嵌宿主分别可用。内嵌模式保持同一进程，从 v1 输出切换到 v2 并正常退出。
- `pwsh -NoProfile -File scripts/verify-main.ps1 -Jobs 8 -Stable` 退出 0。VM 串行、并行及 native 各 56,218 项；native 无失败、无 unsupported；VM 有四项预期跳过。生成语料 51,968 项按两端串并行对照。OpenSpec 128 项。Rustfmt 定向硬门禁通过。
- 这里没有签收 Windows 图形应用或进程窗口行为，也不签收 BlackEngine、Linux、macOS、移动端或 WeChat 的运行结果。
