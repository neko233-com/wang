# Wang Script 短任务基准（Windows x64）

![同任务进程时间与峰值工作集](comparison.svg)

[原始样本与版本](samples.json) · [中位数及时间范围](summary.csv) · [基准源码](../../benchmarks/script/run.ps1) · [图表生成](../../benchmarks/script/chart.ps1)

2026-12-13，AMD Ryzen 9 7900X3D。以下为各任务进程耗时中位数（毫秒）与该任务峰值工作集的中位数（MiB）。两列各自取中位数，不一定来自同一次运行。

| 运行方式 | 启动 ms / MiB | 计算 ms / MiB | 管道 ms / MiB |
|---|---:|---:|---:|
| Wang Script 1.0.0 | 9.14 / 6.91 | 68.85 / 6.93 | 47.91 / 8.72 |
| Rust 1.100.1 | 6.88 / 4.78 | 7.99 / 4.78 | 14.82 / 4.78 |
| Go 1.27.4 | 9.36 / 6.38 | 11.69 / 6.46 | 16.17 / 6.77 |
| TypeScript（Node 26.13.1） | 71.34 / 75.40 | 75.62 / 75.61 | 80.01 / 76.17 |
| pwsh 7.7.0 | 228.80 / 78.14 | 516.32 / 127.59 | 422.30 / 116.11 |

在这台机器上，Wang Script 启动与 Go 的时间范围重叠，不能据此断定谁更快。Wang Script 过滤任务约为 pwsh 耗时的 11%，但同一任务仍比预编译 Rust 慢约 3.2 倍。该比较不涉及 Wang AOT；长时间服务或纯计算吞吐不能从短任务外推。

## 方法与复跑

```powershell
cargo build --release --locked -p wang-cli
pwsh -NoProfile -File benchmarks/script/run.ps1 -Runs 9
pwsh -NoProfile -File benchmarks/script/chart.ps1 -Samples docs/script-benchmark/samples.json
```

- 需要 rustc、Go、支持直接执行 .ts 的 Node 和 pwsh 7.4+。每项每个引擎先预热一次，再交错轮换执行九轮。每次为新进程，非清空系统缓存的冷启动。135 个有效计时样本，不计入语言测试数。
- 启动：输出 42。计算：从 1 开始，按 `s = (s*31+i) % 1000000007` 迭代 200,000 次，预期 823661264。管道：stdin 20,000 行，去两端空白，仅保留以 `ERR ` 开头的 2,000 行，逐字比对顺序和内容。三项均验证退出码和完整 stdout（统一换行）。
- Rust -O、Go build -trimpath 在计时前编译；TypeScript 由 Node 直接运行；pwsh -NoProfile；Wang 用 Release CLI 的 script 解释执行。计时包含启动、标准流读写和进程退出，不含外层 pwsh 启动及比对。未减去空启动时间。
- Windows 在进程退出后保留句柄读取 PeakWorkingSetSize，包括运行时和共享驻留页，不等于堆占用。macOS 路径使用 /usr/bin/time -l，计时包含该包装器，结果须单独展示；未取到内存时为 N/A。此页没有 macOS、Linux 或远端 CI 的实测值。
