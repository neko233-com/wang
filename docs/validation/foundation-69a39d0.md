# 基座本地验收 · 2026-12-14

候选 `69a39d0a06af4dc5bace0708ce63bdc478d01ebc`，本地 main。测试在整批源文件写完后进行，随后按模块拆成四次提交，数字只适用于四次提交的最终组合。未操作远端，未发布。工具：Rust 1.100.1 MSVC，pwsh 7.7.0，Kiri Docker Server 27.5.1。

## Windows x64

```powershell
pwsh -NoProfile -File ./scripts/verify-main.ps1 -Stable -Jobs 8
cargo check --workspace --locked
cargo test --locked
./target/debug/wang.exe test . --list --json
```

- 首轮检查发现插值子解析器的字段移动次序错误（E0382），已先读取深度错误标志再移动高度表。修复后的集中验收及基础 Cargo 命令均返回 0；仍有既有 Rust 警告。
- 工作区 Rust 全目标与文档测试合计 750 通过。另 1 个默认忽略的输入专项由稳定脚本单独执行并通过。OpenSpec 126 项、Wang 格式 419 文件。生成用例与 README 检查通过。
- `wang-tests/1` 发现 177 个文件，56,222 项。VM 串行、8 路及严格 native 逐项匹配 56,218 个通过项。VM 另跳过 1 个显式 skip、3 个 Linux 专项；native 运行 176 个非空文件、0 失败、0 unsupported。另核对 51,968 条生成用例的两端串并行身份，不重复计数。内置包单跑 VM/native 各 4,094 通过。
- F1/B02、A-tools：21 个差分样例、32 个 worker。包括无符号最高位、短路、同步 await 和 SoA。订单报表与房间定时器专项通过 VM、归档、Cranelift。不是异步状态机或统一可执行 CFG 证据。
- F3：粒子种子 233，10,000 行状态摘要均满足独立闭式断言。Windows VM 与原生 stdout SHA256 同为 `1BC58C62A8B27610F76601A735ADE0E8FE4258B1FDF7CA6501E276CF6D402C7E`。
- B01/G3：[输入专项](../input-robustness.md)种子 `0x5eed1214`，100,000 轮，进程采样峰值 6.37 MiB，未触发时限。采样不等于操作系统强制内存配额。
- C02/C04：两个 VM 各 100 轮、1,600 条事件；热更 1,000 次成功，每轮分别注入字段类型错误和初始化失败，2,000 次拒绝后校验旧服务。不是服务长稳或在途请求无损切换证明。

本地日志 `build/stability/local-main4.log`，清单目录 `build/stability/cases-f5c319af90c94cb6b37547ff9ff9a0f9/`，不提交生成物。CLI SHA256：`4EC4CB63AFCCA8DEE119DCE0C82B151590AC23E5F10DD10301864C450CA876D8`。

## Kiri Linux x86_64

首次交叉构建缺少 Zig 路径，配置已缓存的 Zig 0.14.1 和仓库工具包装器后重新从源码构建：

```powershell
cargo build --locked --offline -p wang-cli --target x86_64-unknown-linux-musl --target-dir target/kiri-check
```

- `file` 确认 x86-64 ELF 静态链接。CLI SHA256：`D517F49C67C9B2172F40ED0CDDA0852112A35A032B7BC22E36DED88CA70684F4`。
- Kiri 本地 Alpine 3.20（`linux/amd64`、`--pull never --network none`），`uname -sm` 为 Linux x86_64。复制当前 CLI 与仓库 tests、examples、stdlib、tools、selfhost 到临时容器，执行 `wang test . --strict -q -j 8`，VM 56,220 通过、2 跳过、0 失败。hello、async 输出正确；粒子回放逐行对照 Windows 全部一致。容器已清理。
- 本轮未在 Linux 执行 Cranelift 输出。未进行 macOS、移动端、其余发布目标、独立服务、编辑器宿主或 72 小时验收。其余 23 个独立库缺少源码证据，仍阻塞发布。后续按 [PLAN](../../PLAN.md) 补齐，不以这些数字签收整项。
