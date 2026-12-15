# 直接 VM 计时任务归属：定向验证

根调用失败收尾提案的局部证据。受测提交 d9ce9db4aa679a06bcfb0e20d3d9e79877834a1f，树 544ae66b7c89d3fd61e5595ab6eca6de54398315。与[普通 VM 任务的三个定向用例](verification-ordinary-vm-ledger.md)分开记录；本次没有重跑它们。只由私有测试入口签发归属凭据，默认入口与错误、取消、汇合行为不变。

Windows x64 MSVC，独立空目标目录，默认功能与编译调试信息 0，进程中无 WANG_* 开关。只运行一次：

    cargo test --locked --offline -j2 -p wang-core --lib -- interp::ordinary_ownership_tests::deadline_receipt_retires_after_service_active_decrement --exact --test-threads=1

实际 **1 通过、0 失败、0 忽略、173 过滤**。Cargo 根 PID 129044 在执行前进入专有 Windows Job，启动时无其他 Cargo 根；真实 exit 0，stdout/stderr 均到 EOF，退出时 Active=0，未强制停止任何进程。

该用例在同一真实计时队列中观察了两个任务：从普通 worker 发起的有归属、结构化挂接的直接 Task.AfterMs，与另一 VM 发起的无归属计时任务。受控隔栏确认有归属项的真实 Task 已发布 Completed，服务 active 仍为 2，归属账本未退这项。释放隔栏后，active 为 1，有归属项已退账，另一项仍未结束且未被认领。随后测试才通过原有取消接口清理自己的对照计时任务；没有触发根域取消或按池取消。

## 工件定位

本机回执目录 vm-direct-deadline-d9ce9db4。以下为 SHA-256，索引按实际文件名绑定原日志和冻结工件。

| 项 | SHA-256 |
|---|---|
| 回执 sha256.txt | 40F7153F98B2A3F1A0581B77C906C6E7DEFF06A3A4A46EFDABB8402709A0BC8B |
| 守卫脚本 gate.ps1 | 2FA4C0BDA634CBCDC8EF65E1711189A3EFEDE27AA01E3B49CEB66E0023AA0234 |
| 启动前 Job 帮助脚本 owned-pid.ps1 | 154359B928D43E3E02D8182747C8898E5D12F98F7DE32C84689DC01AED27EBEF |
| Cargo 实际单测映像 wang_core-2f0902cb067af24b.exe | 49EE3495C3E8B35F94B3F403A79AACF5B2D4E9877BFC9DCAD46589F717BE8B50 |
| 同一次构建的 wang_core-2f0902cb067af24b.d | 120B8582DE37D2C6F036EFDCBB29DFCFC4A71899AA5DFCA2B230AE37E594F69C |
| core.out | 202C4FE8BDD65ED8F3883FEB29F3A00FFC90AFC6E76889051BA15BAAAAB5EAF8 |
| core.err | EC72D439E0EEB50FDCC594E75006899258C7C18313D2ABEDE900365875285DC3 |
| core.result | 31383762AD5A2540013735DFE831F059721BC50537CF1F4F80BF1E51DD390801 |
| core.cleanup | 2B1355854E71ABB82F87E0396241700C3EC77E9ED7C965D59CD45F03384CE129 |

未执行验证或登记拒绝、续体、续体内建计时器、默认根撤销、超时或停止，也未运行 CLI、冷包或原生程序。单项退账不是服务或根域的静止证明；历史 TaskSlot 不由此回收。
