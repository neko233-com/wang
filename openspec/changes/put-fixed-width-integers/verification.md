# 定宽 put：Foshan Windows x64 局部验证

基于 `5b7e7da874339edcfa04708467669c1f8cd80a10` 的隔离工作树。仅验证受影响的三个包，不计作整库或跨平台签收。

- 保留受版本控制的 Windows FS 对象；复用本机同一运行时源码与生成脚本编译出的 types、sync、log 三个对象，并核验摘要。以 `CARGO_PROFILE_DEV_DEBUG=0`、`CARGO_INCREMENTAL=0` 运行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`。候选 CLI SHA-256 为 `35E516B892D8DE28E81042A763D59F46540CE42A44DEC09A2351681F91AB5106`，实查包含上述四个对象和修改后的 binary.wang 全部字节。
- 对 binary.wang 和 binary.test.wang 执行 `wang format <file> --check` 均无需改动。`wang check crates/wang-core/stdlib/tests/binary.test.wang --json` 返回 `ok=true`，无诊断。
- `wang test crates/wang-core/stdlib/tests/<包名>.test.wang --strict -j 2` 及其加 `--native` 的版本：binary 双端各 11/11（新增 3 项），binary_float 各 3/3，framing 各 8/8，共计每端 22 项，0 失败、跳过或不支持。
- 新增测试验证全部 1–7 字节有符号上下限、无符号上限、超出一位的拒绝，8 字节 int64 极值及 uint64 最高位，非对齐大小端向量、非法偏移与宽度、短窗和窗口外哨兵。每个 CLI 入口按所有者进程句柄等待，20 秒限时，均正常退出。
- `openspec validate put-fixed-width-integers --strict` 通过。没有整仓测试、跨平台、发布或跨字段事务保证。
