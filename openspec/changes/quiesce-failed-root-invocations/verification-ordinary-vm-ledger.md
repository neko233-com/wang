# 普通 VM 任务归属账本：定向验证

这是根调用失败收尾提案的局部证据，不是 P01、根取消或排空功能的验收。受测提交为 80ee716a9730de43053aebc180541077dd5f2453，树为 d1e2f238aa662d3d4da9616bf6b0a51a74bad189。只有私有测试入口签发初始归属凭据；默认入口不启用账本，不改变现有错误、取消、汇合、watch 或宿主调用行为。

## 实际执行

Windows x64 MSVC，独立空目标目录，工具链默认选项，编译调试信息为 0，进程中无 WANG_* 开关。只运行一次：

    cargo test --locked --offline -j2 -p wang-core --lib interp::ordinary_ownership_tests:: -- --test-threads=1

实际 **3 通过、0 失败、0 忽略、170 过滤**。Cargo 根 PID 77932，启动前加入专有 Windows Job；启动时只有一个其他 Cargo 根。真实 exit 0，stdout/stderr 均到 EOF，退出时 Active=0，未强制停止任何进程。

| 定向用例 | 已观察 |
|---|---|
| actual_ordinary_routes_keep_invocation_ownership_distinct_from_linkage | 单 worker 上真正的普通任务产生三个有归属的任务：显式挂接、非挂接、带令牌的非挂接。挂接父体已归还时，其终态仍须等真正挂接子任务；非挂接任务各自持票，不决定该父任务的终态。所有有归属项在体清理和终态发布完成后退账，保留数和活跃项均回到零。同池外部 VM 的普通任务及 wang func 分离路径（含其再启动的任务）实际送达有界信号，但没有被认领。 |
| ordinary_receipts_do_not_change_the_existing_first_error_or_cancel_a_finite_job | 仍返回原 assertion failed 的唯一诊断及源码位置；已开始办理归属的有限任务正常 Completed，随后归属票退账。 |
| unbound_reservation_rolls_back_without_a_dispatch_or_terminal_observation | 绑定实际任务标识前放弃两个预留，只退预留数，不制造排队或终态事件。 |

## 工件定位

本机回执目录名为 vm-ordinary-root-ledger-80ee716a，以下是 SHA-256；索引按回执中的文件名绑定原日志和冻结工件。

| 项 | SHA-256 |
|---|---|
| 回执 sha256.txt | 3F31C53888D73398633E5AABC481C7C30FDB6F1986FD0D742C9702194D11E383 |
| 守卫脚本 gate.ps1 | 82B01AD5680E9041129F7CF34A0CD9CD4F7DA5E4320A3B042DF37913CA3C1828 |
| 启动前 Job 帮助脚本 owned-pid.ps1 | 154359B928D43E3E02D8182747C8898E5D12F98F7DE32C84689DC01AED27EBEF |
| Cargo 实际单测映像 wang_core-2f0902cb067af24b.exe | 42992ABBCEFBD04506FB5362CCA0617EE4512D8C68927BF8BAF7E39659C50458 |
| 同一次构建的 wang_core-2f0902cb067af24b.d | 6285784BB573CC5D184799BFAD2CDF7BF262853A739DC3EED422A22BF38E9705 |
| core.out | EA44737DA10392A46E5EF43029DDA39C7ECDD709038FA6556510B47924757627 |
| core.err | 374D16532AA2CD3533176FE82AC2A91CFAB3A13DD86E468473451C245147D22E |
| core.result | 02122572121B91F5BDABD63FB047A1607447DB51B126F0A7AFE1271A56BFDF42 |
| core.cleanup | C71304C3F2563AEBCC1F7D7B26E4FA42EE136B9496092EE026C8001C5901485C |

未测调度队列的真实拒绝、续体、计时器、撤销、超时或停止；未运行 CLI、冷归档或原生程序。账本移除自己的活动行，不回收历史 TaskSlot。它不能证明整个调度域静止，也不能作为默认失败收尾的开关。
