# 私有 VM 根关闭：定向验证

受测提交 1527917daa7ec3c32536ce3b95c335867794312d，树 518750031ebdc2386cb5f8f3f48441a544343469。仅测试内部主动取得且一次性消耗的关闭权限。默认入口、原有全池等待和失败处理未启用此路径；没有测量 CLI 入口、宿主、watch、原生运行时或全局 TaskSlot 回收。

Windows x64 MSVC，独立新目标目录、调试信息 0、无 WANG_* 私有开关。单次执行：

    cargo test --locked --offline -j2 -p wang-core --lib interp::ordinary_ownership_tests::closing:: -- --test-threads=1

实际 **3 通过、0 失败、0 忽略、181 过滤**。Cargo 根 PID 101336，启动前纳入专有 Windows Job，当时无其他 Cargo 根。Job 上限 180 秒；实测根退出码 0，stdout/stderr 双 EOF，离开时及清理前 Active=0，无强制停止。此前独立验证未重跑。

- `accepted_reservation_binds_late_and_preserves_foreign_task_and_token`：真实的关闭前保留票在零预算内仍未完成，不给静止回执。拒绝新的保留票；已受理而迟绑定的真实任务继承本域关闭信号、终态 Cancelled 并实际退票。共享用户 token 仍未取消，另一真实任务虽保留原父链接并共享该 token，仍正常 Completed。
- `close_cancels_only_real_owned_work_and_returns_the_original_error`：通过受检调用取得正常的 `Assert(false)` 首错；实际停在 Channel.Select 的任务、休眠续体和延迟计时器均属于该域，分别真实 Cancelled 并完成退票。诊断的消息、代码、源码位置和原注记保留。共享通道 epoch 未改变，同服务下另一计时器不受影响；后续只按正常接口清理夹具自身。
- `true_terminal_with_service_tail_is_not_a_quiet_certificate_after_timeout`：真实零延迟计时器已经 Completed，服务尾部仍持有 active 计数，20 ms 的有界关闭不算静止；保留首错，仅追加超时注记 `E_ROOT_DRAIN_TIMEOUT`。实际释放尾部并扣除 active 后才退票；无关计时器仍为 Pending，直至夹具自行清理。超时不产生可重用许可。

## 工件

本机回执根为 `.codex/wang-foshan-receipts/`。下列均为 SHA-256；`vm-scope-close-1527917d/sha256.txt` 另外绑定原参数、退出码、来源标记和构建输入。

| 路径（相对于回执根） | SHA-256 |
|---|---|
| vm-scope-close-1527917d/sha256.txt | 27885236B7910D91210F6E607C9093926DA6F5DCB167A596B6F2E7E816B1AC0E |
| vm-scope-close-gate-1527917d/gate.ps1 | 6C04B68EA52EA37E3B25C5882D161105E87761FE9FD18F551562FC01D1D036A9 |
| vm-scope-close-1527917d/wang_core-2f0902cb067af24b.exe | 11D779A7E68E5D7BD191AF94502415BB2AF1A955B02CB0E6C89E56CCF976AC07 |
| vm-scope-close-1527917d/wang_core-2f0902cb067af24b.d | AC23AB4C1CC1C10D8694EBDB1093E635585621AEA9C0BD4327C941181817B9A0 |
| vm-scope-close-1527917d/wang_core.artifact.json | 3165519FD42F0035D36D0F2927E48685E4D195FB7989AF65722F5D734C4800D9 |
| vm-scope-close-1527917d/core.out | 947B869A737ADA8963D552C0E6A544D94E8D294FA94F6B0EBC4CBFB1D0020EC6 |
| vm-scope-close-1527917d/core.err | 31377B0E0E27310368D559F8055FF7ED3B352504B773E46CC0D331EAE421596C |
| vm-scope-close-1527917d/core.result | 12982B690378726D70A40B54BD2A6FA35A8100761EC9DA98ED4176769AB3337A |
| vm-scope-close-1527917d/core.cleanup | 8F920C401727D931C1D39A0B1B67A3F4D37C68DEFF87782D9D5C056BDDBD1BAC |

这不是根入口通路的实测。仍需针对新鲜外层调用辨认真正的已检入口、载入和宿主来源，只在封闭域发生实际错误时启用；不能借此把未证明的执行路径、用户 token、主机调用或整个工作池纳入关闭。
