# Windows 本机验证：预分配缓冲的帧写入

- NEKO233 Windows x64 MSVC、离线隔离树。基线 `bc1e09e010e16a49c6a33e07b4baf511a419a6dd`（CLI SHA-256 `4B5D3EB146C69ECCEB0C56B8E6E4932EEDE4A2B545AE4843AE237258DE1F3818`）对同一正常游戏事件示例 `wang check --json` 只报三个 `put_frame_*` 不存在。候选 CLI `58A3F77D09073807503D4DB09291F726FC5E54B70EC6BA94F984DB568CACE941` 检查成功。独立源码生成的忽略对象 `31BEDB42B6A3BB1B87999D61ACE5CC5DA8D8B1AE97C8881F3BF897869DD72B90`，未跟踪。
- `cargo build --locked --offline -p wang-cli --bin wang`；`wang format ... --check` 对 framing 源和用例通过；`openspec validate write-framing-into-buffer --strict` 和 `openspec validate stdlib-framing --type spec --strict` 通过。
- `wang test crates/wang-core/stdlib/tests/framing.test.wang --strict -j 2` 与带 `--native` 的同命令各 8/8，0 unsupported。已有 5 项、新添 3 项，检验多格式连续写同一缓冲、真实解帧、空帧、独立缓冲内容、失败无写、127→128 字节的变长前缀变化及精确边界。
- 独立 `pool.wang` 将同三个新增测试去掉 `@test`、在 `main` 顺序调用并输出一行。分别执行 `wang run pool.wang`、`wang build-lib pool.wang -o pool.wanglib` 后 `wang run pool.wanglib`、`wang build-bin pool.wang --no-plugins -o pe` 后 `pe/pool.exe`。三者都退出 0，stdout 完全一致（`framing: 3 caller-buffer cases\n`），归档只有正常装载信息且只含入口、framing 和 binary。
- 同一源码 SHA-256 `E7CFE5E99D7A3E26B4C0FBD903E725DF85A69B3B3B33DB837C15711BF00F2D35`；归档 `5D0B86C7EF6197EE6F5657D9CAE1C9F165FB40809EC20741D639AF41373466FE`；PE `AB4F0398EB32C34823C577EF61D732479B248B27EC3562CCEE74FA030EDB33CD`。实读 PE x64 标识，确认 manifest 的 `target=bin-aot` 与 `retention.pe_runtime`，没有 VM 回退。

以上是局部 Windows 验收，不是性能阈值、全量门禁、跨平台或发布证据。
