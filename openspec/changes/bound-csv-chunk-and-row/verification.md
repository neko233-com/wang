# Foshan Windows x64：CSV 单块与单行标量限额

基于 `32f310967ee63b26cd513d2b0585d13cc08c0428` 的隔离工作树，仅验证 csvstream，不作为跨平台、整库、NoAlloc 或生产签收。

- 本机复用既有依赖缓存（保留先前 CLI 快照）；先核对底层源码不变、三个自建对象摘要与受版本控制的 FS 对象。运行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`，关闭增量和 dev 调试信息。检查候选 CLI 实际嵌入本次 csvstream 源码及四个运行时对象；SHA-256 为 `AF9E7DC7BEA852C9A3B08DE86548D21AB906DF4569702E1B74E5C8D9A890B008`。
- `wang format` 对包源和测试分别加 `--check`，均无需改动。`wang check crates/wang-core/stdlib/tests/csvstream.test.wang --json` 返回 ok、2 个模块，无诊断。
- `wang test crates/wang-core/stdlib/tests/csvstream.test.wang --strict -j 2` 与同命令加 `--native` 各 15/15，跳过、失败、不支持均为 0。仅新增 5 项：整块计数、跨 CRLF 和引号重试、终态优先级、Unicode 和转义后的精确输出预算、单空字段与引号的边界。
- 每个 CLI 入口使用独立进程句柄和 20 秒截止时间，逐个等待并确认正常退出。未使用驻留进程。
- `openspec validate bound-csv-chunk-and-row --strict` 通过。
