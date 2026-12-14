# H2 私有 VM 根错误收尾：W41 重放回执

仅记录本地候选，**不是默认启用或发布验收**。本页以实测代码为锚，不以附加本页后的提交为锚。

- 基线：`9cac14cb742e270196a608074d23497544f50575`（W41）。原五段实验截至 `f13e07d259778b3d8106bc745170004cc255bc00`，私有重放落点 `0c5eaf1414c2d57c7a2f42ebb1c808c6c9e810e9`。保留 W41 初始化顺序与首错定位。
- 本次仅 Windows x64 MSVC、独立 Cargo 缓存、dev/test debug=0。清除 `WANG_*`；依赖记录确认未设置 `WANG_VM_ROOT_QUIESCENCE`。仅单元测试经 `cfg(test)` 在各自 VM 设置私有预算，并非一次环境开关开启的发布构建。
- 仅一次：`cargo test --locked --offline -j 2 -p wang-core --lib root_quiescence -- --test-threads=1`。实跑名称与事先清单吻合：19 通过、0 失败、0 忽略、111 过滤，测试体 0.17 秒。stderr 保留原有三条 Rust 警告。
- 启动前另有一个 Cargo 根，私有目标无占用。已预先纳入有 115 秒硬限的独立 Windows Job；根 PID 13484 自然退出，exit=0、waited=True、activeAtRootExit=0。确认 Job 已关闭、PID 已退出，无需终止任何进程。对照前后七份历史固定件的 SHA-256 全部未变。

## 19 项的边界

| 过滤模块 | 数量 | 观察到的行为 |
| --- | ---: | --- |
| `builtins::root_quiescence` | 11 | 普通根、具名宿主、内存合成请求的失败归属；接收与满发送保留首错和通道状态；迟入场、孙任务继承、独立与 detached 工作隔离、超时后的重用与 reload 屏障、正常非零返回仍 drain。请求覆盖恢复外层归属、超时停止分派，以及在实参求值前拒绝 detach，不经过真实网络或套接字。 |
| `scheduler::root_quiescence_frames` | 4 | **旧续体**暂停、队列、绑定前和 epoch 交接处关门，PC2 不重放；已拒子任务仍为 Failed，正常完成仍 drain；真实根错误后定时器与帧在 VM 重用前退出。 |
| `scheduler::root_quiescence_timers` | 4 | 定时票跨 worker 返回；只唤醒本域尾部，不消耗独立计时器；范围、容量和晚绑定拒绝无丢票。终态可见不等于服务或调用已收尾。 |

## 本地留存件 SHA-256

| 文件 | SHA-256 |
| --- | --- |
| `wang_core-64e4988fee0bbc3b.exe` | `FBBA1682E495233F272882583B52D17920F179A124BE50BEA9C7FBAC139EFD45` |
| `wang_core-64e4988fee0bbc3b.d` | `EEF35594E7125FF8615AA793F9BD91FFF05D8DF71512234C07BE4BBA1098ED66` |
| `root-quiescence.out` | `FEFA95394E8B2C8AC0FA9723D36F5F3397ACC7BCFBB7112C89C8535AABD5CED6` |
| `root-quiescence.err` | `0CA00F6119D75029DFE583ED0AB6640A99C07F17C5DA9B8DD19539002CA8D106` |
| `jobs.txt` | `377A321B63D43F4978F724A828A0CA4FB281BB3A4DEFFD201D8E37A113831844` |

## 合入前仍缺的证据

1. 本树未合并 S3 typed 续体。须另证父票跨实际 PC/epoch，首次 bootstrap、普通与串行子任务各自预留、绑定及容量失败；父 waiter 先于子启动或失败发布，晚回调核验 target 和 epoch，不能重复退休。还需在 worker 装载前传递归属，覆盖取消、装载失败、截止票及专用提交路径。
2. 需用真实运行见证区分已交接 Failed 句柄与未承诺交接，分别核对终态、pending 归零及 permit/serial 归还；静态证书不能代替这些时序观察。超时隔离不是强停；正常等待没有新增全局时限。
3. 本次不覆盖正式默认行为、CLI 源码或冷包、真实网络、外部 DLL、AOT 或独立 PE。待 Win64 W2/W3 收尾证据确认后再评估生产移植和两端一致性，本页不勾选提案任务。
