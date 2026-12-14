# Foshan Windows x64：相对资源键

基于 `714c75075938385c7a87d2df5d9fe5244d40ffd3` 的独立工作树。只验证 E04 的纯词法契约，没有验收宿主 VFS、文件权限或其他平台。

1. 保留基线的 FS 对象（DAC4518C…EC56）；按完整 SHA-256 核对本机已重建的 types、sync、log 对象，再复用隔离依赖缓存。关闭增量和 dev 调试信息，执行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`。单独复制本次 CLI 并逐字节确认嵌入本次 fs.wang 和四个 Windows x64 运行时对象。CLI SHA-256：`854E341E7BB31F6ABC22BE25F0E2FD42F8FFEB9273771BAAE4201A5F401E8448`。
2. `wang format` 对 fs.wang 与下方测试文件分别执行 `--check` 均无需改动。该测试的 `wang check ... --json` 返回 ok、2 个模块、无诊断。
3. `wang test crates/wang-core/stdlib/tests/fs/virtual_path.test.wang --strict -j 2` 与加 `--native` 的同组命令各 8/8，零跳过、失败或不支持。用例包含两类分隔符、原文和幂等、盘符和 UNC、控制字符、设备别名、父级越界、根键单位元、输入和合并时的 UTF-8 字节边界。
4. 逐个等待自有进程句柄，Cargo 期限 420 秒，五次 CLI 调用各 40 秒；全部正常退出，复核相应 PID 无残留。
5. `openspec validate validate-virtual-path-keys --strict` 通过。
