# Foshan Windows x64：带步幅字节行

基于 `685512ce5fc70a4d9619979c8fa3ae80859a5374` 隔离工作树。仅验 binary 和本次图集示例，不是整库或跨平台签收。

- 以保留的旧 CLI 校对原 binary.wang 全部源字节，完成新源码的独立导入检查。之后用本地专用缓存、核对后的 Windows 运行时四对象执行 `cargo build --locked --offline -p wang-cli --bin wang -j 2`（dev 无调试信息、关闭增量），保留前后 CLI 快照。新 CLI SHA-256 `66BFD701CABA83AFF67ACB485809A4FF93F2EC0AA541481F03247A60B54E1619`，已确认内嵌四个对象及新 binary.wang 全部字节。原生库编译警告未在本变更处理。
- `wang format <file> --check` 对 binary.wang、binary.test.wang 和 atlas_rows.wang 均通过。对测试及示例分别执行 `wang check <file> --json`，均为 wang-check/1、ok、两个模块、无诊断。
- `wang test crates/wang-core/stdlib/tests/binary.test.wang --strict -j 1` 及加 `--native` 的版本分别通过 16/16，包括新增 5 项。测试中的独立快照逐字节读取未改动源，枚举行宽 1–2、行数 1–4、两侧各 0–2 填充与 0–3 偏移，共 1,152 种布局，每种都验同缓冲和独立缓冲。另测覆盖方向交叉、短末行、拒绝后重试、非文本字节、空区域和 int32 边界。
- `wang run examples/atlas_rows.wang` 与 `wang build examples/atlas_rows.wang --no-plugins -o target/rowcopy-evidence/atlas_rows.exe` 生成目录内的 `atlas_rows.exe` 退出码均为 0。核对 MZ、PE 签名和 AMD64 机器类型，两个程序标准输出逐字节等于下列 74 字节（每行末尾一个 LF）。

```text
00000000ff0000ff00ff00ff00000000000000000000ff80ffffffff00000000
ffff80ff
```

- 按自有句柄等待进程退出；Cargo 期限 420 秒，其余 Wang 与示例入口 40 秒。核对 15 个进程日志和 PID，无残留。仅对 `copy-strided-byte-rows` 和 `stdlib-bytes` 运行 OpenSpec 严格校验。
