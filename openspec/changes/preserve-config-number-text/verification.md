# Foshan Windows x64：配置到 JSON 数字原文

基于 `0c714601a2c088565fb3f96ca48c3800a1ca9d8c` 的独立工作树。验证了受限配置入口及原调用者；不表示 JSON 数值实现、保序容器、整库或跨平台已验收。

- 对照：默认入口将 `+42` 读成整数 42、`4.20` 读成浮点数；显式入口保留两者的字符串拼写。嵌套价格、超过 64 位的数量和带符号指数经过 Json.Stringify / Json.Parse 后仍逐字符相同。
- 复用隔离依赖缓存和本机生成的 sync、types、log 对象，按摘要核对对象及受跟踪的 FS COFF。关闭增量和 dev 调试信息，运行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`。复制独立 CLI 并核对确实嵌入本次 yamlconfig.wang 及四个运行时对象。CLI SHA-256：`DCAB2B6FD428EFC280822291A550ED6C7275369CCB3404E9386F6CEA49A1BD37`。
- `wang format` 对包源和测试加 `--check` 均无需改动。`wang check crates/wang-core/stdlib/tests/yamlconfig.test.wang --json` 返回 ok、2 个模块、无诊断。
- `wang test crates/wang-core/stdlib/tests/yamlconfig.test.wang --strict -j 2` 及同命令加 `--native` 各 9/9，其中新增 6 项。覆盖单值、映射与序列、非数字值、预算优先级、混合换行、注释与缩进、非 ASCII 标量、失败重试及空文档。
- `wang test examples/order_report/tests/report.test.wang --strict -j 2` 及同命令加 `--native` 各 5/5。两组均无失败、跳过或不支持。
- Cargo 期限 420 秒，七次 CLI 入口各 40 秒，均以自有句柄逐个等待，保存本机日志并复核无对应 PID 残留。`openspec validate preserve-config-number-text --strict` 通过。
