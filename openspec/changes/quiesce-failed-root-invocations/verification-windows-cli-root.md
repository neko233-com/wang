# Windows 非 watch CLI：根错误关闭验收

入口改动 `2fe6f5edd60d1f8819dc685acaa3ab8162259d32`。实际使用同一次 Windows x64 MSVC 共享构建的 CLI，测量提交 `f2378869e656d5541093773aacf7d1b333ac3302`，树 `dac6a12c73ae92079403b12e6136bd2a36ba3433`。无私有运行开关、未重编译 CLI。仅记录本机真实六个 Job，不重复核心测试。

| 入口或准备 | 根 PID | 实际退出 | 结果 |
|---|---:|---:|---|
| 正常样例 `build-lib . --target server` | 77176 | 0 | ABI2、一个模块、`src/main.wang` |
| 挂起样例 `build-lib . --target server` | 80368 | 0 | ABI2、一个模块、`src/main.wang` |
| 正常源码 `run . --error-format json -- nonzero` | 119952 | 37 | stdout/stderr 均空 |
| 正常冷包 `run healthy.wanglib -- zero` | 66080 | 0 | stdout 空；stderr 仅原安装提示 |
| 挂起源码 `run .` | 59064 | 1 | stdout 空；原 text 诊断及旧末行摘要 |
| 挂起冷包 `run dormant.wanglib --error-format json` | 131576 | 1 | stdout 空；stderr 仅一条 LF 结尾 JSONL 诊断 |

每个进程在恢复执行前已进入各自专属 Windows Job；打包上限 30 秒，运行上限 20 秒。六个根退出码均为实际读回；均双 EOF、自然 Active=0、无强制停止和遗留 PID。每个冷目录独立且只含真实打包出的归档，同名的可见源文件和清单在对应运行前从测试路径移走；归档头、ABI、模块数、实际嵌入源码 SHA 及复制后归档 SHA 均核对过。

挂起样例使用有限的 5 秒真实计时器、同域已登记的挂起续体，以及正常完成时才会输出标记的等待 worker。源码 text 保留 `runtime error: assertion failed`、绝对源码路径、7:13 起的 `Assert(false);` 全跨度，跟随 `stop`（16:5）、`main`（1:1）两条原栈注记；冷包 JSONL 保留 `severity=error`、`code=null`、相同消息、`src/main.wang`、第 7 行列 13–27 与同序两条注记，不加 text 摘要或安装提示。两次均没有正常完成标记或 `E_ROOT_DRAIN_TIMEOUT`。耗时不是验收条件，也不替代已有内部账本实际退休证明；本门禁不验证其他任务、嵌入宿主、watch/hot、重入、未知效果、原生程序或一般 OS 线程退出。

第一版实际调用脚本 v2 在类型初始化前停止，未启动任何 CLI 进程（无 PID、无退出码、未恢复执行），没有运行过夹具，也没有覆盖该回执。唯一 v3 准备更正是初始化已固定的 Job helper 和在独立新目录记录回执，六条原定命令不变。上表是首次真实消费；其后未重跑。

## SHA-256 归档

回执根为本机 `.codex/wang-foshan-receipts/`。这些是独立二进制、封存程序原始结果和证据索引，而非重新构造出的输出。

| 项 | SHA-256 |
|---|---|
| 共享产物 `shared-w70-cli-host-f2378869e6/wang.exe` | 0B8A7FC7140D954864DB2A635591FE353A446B73D279E6D7969296733E7353BC |
| 同次 `wang.d` | BA5B939BDF43C0029D1528467596239D74798B3AD5D5F2EF5432D5B8AB9CC44C |
| 同次 `wang_core.d` | 8AF4EFE1B56F9C16AEFBBF07175B32530D7B6F18A6E32B1C9A3F796C97F72CF5 |
| 共享构建 `build.job.json` | C8B62680940CA637E02B141923131C4CD24F80CD259BA2E666D6469769511A8C |
| 共享构建 `receipt.json` | 90FF1D6B073FBCEDA02EFDC48532C94EE246DA1C2BE2BF65C8284EAAC3B896B6 |
| `w70-cli-input-2fe6f5ed/sha256.txt` | CAD7CF098005442E16E53254972EBDBF7FD6DB87A824315CCBBD84CC5F8682E1 |
| v2 启动前失败 `w70-cli-consumers-f2378869e656/sha256.txt` | 31554DFF741048C80FE9A8BC958FBFF81CCCB8A0BC39DE251B0EF5A0B27B3196 |
| 门禁 `w70-cli-consumer-gate-2fe6f5ed/gate-v3.ps1` | 1F053224EF5BFDACDA8B3927E2D79B7CCDB7120AB16210D54D6C1E03006F90B9 |
| 实际消费 `w70-cli-consumers-preenrolled-f2378869e656/sha256.txt` | 50A146B0B6F29BB4AE0A9BE3A8C296F6B44DC4005A50B4E13695C972323B16D1 |
| 同目录 `jobs.json` | EEC90F9B38273A15C9D97494B73F83E845DA0CA5A6838C6D5B4AFF7B8BA06280 |
| 同目录 `packed/healthy.wanglib` | A6FF620A27D223474335EE5FFE40B8FB8CE0118DF884F13FCFA2C9208DB298F1 |
| 同目录 `packed/dormant.wanglib` | 45BD29520F21FA8F506A8353F5FCACF3469C186F0DD95459527B372983D5F3B2 |
| 同目录 `05-dormant-source-text.err` | 41B37892C0D0EBFF0D0591177A02D51D1A492839B68B452C163E0A1BCD06774A |
| 同目录 `06-dormant-cold-jsonl.err` | B597111AC3A5165D02FEC056687402050FA3682B9D2542E28BE81DD7AA3EBCB0 |
