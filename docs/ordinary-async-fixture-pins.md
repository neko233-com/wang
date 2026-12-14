# Windows P01：29 对续体夹具的源码固定清单

**隔离切换材料，不是已发布语义，也不是整合运行回执。** 原先的行为要求见[逐例账本](ordinary-async-cutover.md)。本清单只固定当前源码。它不替换两个同步调用方、不启用任何编译或运行时选项，也不批准删掉旧入口。

## 来源与用法

- 旧槽根为 `crates/wang-cli/tests/support/`，原提交 W41 `9cac14cb742e270196a608074d23497544f50575`。29 个旧 blob 与 W40 `a6bea5a674610486540b6c0c422f4a75c1a9658c` 以及下述 S3 相同。
- 新源根为 `crates/wang-core/tests/support/`，取自 S3 `dad59596171b35142d6e4d259b1a6d96e7913eb6`；同名 29 个 blob 自 E3 `ceec7fcb1e8a278e9937db07e0b331980a743910` 未变。表中对象名是 Git blob ID，不是工作区的换行转换后散列，也不是可执行文件摘要。
- 第一提交固定新源，不改旧测试路径；第二提交**仅**把新 blob 放到原有槽位。整合时若已有完全相同的新源，复用即可。提交前后可用 `git ls-tree -r <commit> -- <完整路径>` 逐一确认；不从输出倒推迁移。现有 W41 编译器不能直接接收第二提交。
- 第二提交不得单独发布。它不修改 `include_str!` 路径、脚本选择、测试断言、预期输出或文档中的历史证据。若放弃，整合前撤回第二提交即可恢复原槽；语言切换后必须连同对应编译器、运行时与归档整体退回，不能只恢复夹具或改包头。

| 组 | 原槽 | 旧 blob | 直启源 | 新 blob | 启动处 | 等待处 |
|---|---|---|---|---|---:|---:|
| A | `resumable_task_join.wang` | `a5a836eb2c9baac174ad692e44a1986876d5ad8d` | `typed_unit_join.wang.txt` | `b33131e5a357e18f60eb015e1cbaefd686cffb7d` | 8 | 4→4 |
| A | `resumable_task_workers.wang` | `db073e0bd17fc635f835b7669a46c1ee005c5cd0` | `typed_unit_workers.wang.txt` | `7af0745419fc3095b3f5026ae8bdbfd0cd9e1e85` | 1 | 1→1 |
| A | `resumable_task_race.wang` | `7462efca9fab395dc0a0622669d0ca4cd6d3668b` | `typed_unit_race.wang.txt` | `d3a74869c02617ca4fd40139f5d42ef61f076a30` | 1 | 1→1 |
| A | `resumable_task_limit_drain.wang` | `a435f2b514f5731da704c0ffb83ecc1aa2279423` | `typed_unit_limit_drain.wang.txt` | `fbb5dc44c16fd152d47448f147e5caf0a432e9dc` | 3 | 1→1 |
| B | `resumable_task_two_joins.wang` | `516f8cb93c59d217cf01da6a30f0b380e362bcf1` | `typed_unit_two_joins.wang.txt` | `a7a8306fee80964724ff64341cca01f7eb190de4` | 8 | 8→8 |
| B | `resumable_task_two_race.wang` | `dcbbd6137b166648a203b25401bf2bc858a21fb5` | `typed_unit_two_race.wang.txt` | `058d114acd57e1e0ee8aafa8f5a6aa276520f332` | 1 | 2→2 |
| B | `resumable_task_two_workers.wang` | `915d93323c9426aece6d1280240456a7641a0402` | `typed_unit_two_workers.wang.txt` | `38baad23a5e4e4a786b62e148913add7aa84640c` | 1 | 2→2 |
| B | `resumable_task_chain.wang` | `576e26d74ed2747a89a4eaf8804bf6b1707a86ee` | `typed_unit_chain.wang.txt` | `376e4dc1cbc6a9e018679bbbd6a5b3358c06d30d` | 3 | 6→6 |
| B | `resumable_task_chain_workers.wang` | `09e319c74d07789f4e0463cda71869284497544f` | `typed_unit_chain_workers.wang.txt` | `c22bf74ddfe04be9061fc754bd933c199b5328e2` | 1 | 3→3 |
| B | `resumable_task_sequence_limit.wang` | `1e46593f0e5cdfe23edfd436612df2eff2fe52e9` | `typed_unit_sequence_limit.wang.txt` | `40e06a2f25ce2d0d3ef4d1517d53159851e471f2` | 1 | 8→8 |
| C | `resumable_task_scope.wang` | `245b8184f63c6a596131c185703c7fc53dfee6a3` | `typed_unit_scope.wang.txt` | `785114786a429a2a125c05791102c61b582ff856` | 6 | 7→6 |
| C | `resumable_task_scope_race.wang` | `0e3aaebbad0383c2b4d326314fcf742673c7d816` | `typed_unit_scope_race.wang.txt` | `5d5f4b2024857a2b09f51f1ac90b28294c4aaabe` | 1 | 1→1 |
| D | `resumable_task_branch.wang` | `06ccb6b653c4ff520dfd40f4b56872cd55a0e8c8` | `typed_unit_branch.wang.txt` | `a746ad4d659d3a2b769a9f0fcb4276aaa445c3f9` | 1 | 4→4 |
| D | `resumable_task_branch_workers.wang` | `76a4d6c2249e1504e38590125290fdd8cd9aa8a4` | `typed_unit_branch_workers.wang.txt` | `f41742a6d8219839932b84b754ad6893de4e971a` | 1 | 4→4 |
| D | `resumable_task_branch_scope_race.wang` | `26b40b523202f53266f26c624bcbb3a57f179144` | `typed_unit_branch_scope_race.wang.txt` | `79f2116932592488a5bfa8a7547fc18f9d4ac1e6` | 1 | 4→4 |
| D | `resumable_task_graph.wang` | `5066b3587b2a17e2b9ff7524ea308f27ea0d3e02` | `typed_unit_graph.wang.txt` | `229b4f7210ad829fb37932b5c276e0eea270e63d` | 1 | 8→8 |
| D | `resumable_task_graph_workers.wang` | `f430410fc45b9a053c30f6efd11225ce7e194f98` | `typed_unit_graph_workers.wang.txt` | `ea52ad65da33e3f90531fa0fb8b3e6badce18d64` | 1 | 7→7 |
| D | `resumable_task_nested_graph.wang` | `1c36971e1a119ab3d422a81408815b045a2f2b14` | `typed_unit_nested_graph.wang.txt` | `2e52754aa750f6861ce11551cc50ca6193ce00da` | 1 | 8→8 |
| D | `resumable_task_nested_workers.wang` | `ad34a3271dc61b3f8e26e69b815f7af9c51f6571` | `typed_unit_nested_workers.wang.txt` | `e7d209b0f203d277b7d3497cdc05e2622d2d54bc` | 1 | 7→7 |
| E | `resumable_task_counted_loop.wang` | `eec5b00e63eb59f20b3b7788c5ae76204eb904e7` | `typed_unit_counted_loop.wang.txt` | `a5bc3625503e306c12885ac0d91e986a89c12c04` | 1 | 3→3 |
| E | `resumable_task_guarded_break.wang` | `39714dabb5486b99c97bb1f594b9b5a60f6a1997` | `typed_unit_guarded_break.wang.txt` | `5c693e381ad2a51d8d494dc62f776b97a35dd143` | 1 | 3→3 |
| E | `resumable_task_accumulator.wang` | `4df4204223784e80d783e258a349977560669e48` | `typed_unit_accumulator.wang.txt` | `e7c0441ab4772a2ce58950b6ce58a5e628eba733` | 1 | 3→3 |
| E | `resumable_task_loop_workers.wang` | `cd05611c846117e4c8e90d14f63ab21aba4dee76` | `typed_unit_loop_workers.wang.txt` | `0d3d68622f807e1299674ce38b4e40ecf6cbef80` | 1 | 3→3 |
| E | `resumable_task_alternating_workers.wang` | `c9aaacc121888a73067d23330065365dd1b68e7e` | `typed_unit_alternating_workers.wang.txt` | `61862db3baee60dc31b2d37c5a5ec14be364205c` | 1 | 3→3 |
| E | `resumable_task_scheduled_workers.wang` | `704fc7f4e4dee3ac22a668e8e208ec955f5b282f` | `typed_unit_scheduled_workers.wang.txt` | `e1b9a17c2bf3ae0355d8f32d06b8e8bf443cf11b` | 2 | 3→3 |
| F | `task_after_ms.wang` | `87e83a3e1a1340a885975501f089ef074efe3286` | `typed_unit_task_after_ms.wang.txt` | `f318217daee073fd9e8f80099eb2fd68fb4e54dd` | 3 | 2→2 |
| F | `task_after_ms_dynamic.wang` | `31c078b229805487c8b31bd112687a19880c4897` | `typed_unit_task_after_ms_dynamic.wang.txt` | `e5a4a5f756cf2cd04f20a9630b8344ada17e6200` | 1 | 1→1 |
| F | `resumable_local_deadline.wang` | `6df9af03ec600fd234b464684bb629456bab373c` | `typed_unit_local_deadline.wang.txt` | `e30b513c2ba99da8d887bd4ada351d38f5b05798` | 3 | 1→1 |
| F | `resumable_local_deadline_workers.wang` | `4c4e8276bdefe94fe94224b355f1d91612f41041` | `typed_unit_local_deadline_workers.wang.txt` | `124aaa11beaf050a194e0d7928a280abffeaae2b` | 1 | 1→1 |

## 静态差异与保留项

- 共 42 个 async worker、57 处启动（45 处绑定、4 处嵌套发送、8 处丢弃 Unit 句柄）。由旧启动改为原位置的具名直调，不改变实参次序；发送句柄不转移作用域，丢弃不等于分离。新源没有 `Task.LaunchResumable`。两处基于 match 的任务选择仍在原条件处选取，不能预先等待两端。
- 109 处旧等待对应 108 处名义三态投影。106 处仅 Ready 为真；另两处是更强断言而非通用布尔转换：`deadline_cancelled` 的 `must(!success)` 只接受 Cancelled，`observe_failure` 的 `must(!ok)` 只接受 Failed，保留原因码 1。
- 唯一去掉的挂起点位于完整 `resumable_task_scope.wang` 的 `constrained`。祖先的显式同步 `Join()` 必须立即返回 false，父任务没有因此失败。配对负例必须在真实 `await ancestor` 的位置拒绝环，不能留下等待票或伪造 Failed/Cancelled。两项都不可省略。四个拆分探针（exercise_scope、scope_ancestor、scope_drain、scope_failure）不是完整场景，未拿来顶替它。
- 保持现有控制流、标记、接收、Arc 计数、失败和取消断言。以上为源码差异审阅，不是对生产运行行为的证明。不得为迁移缩小负例、跳过未覆盖路径或把同步等待当作挂起。

## 联验矩阵（未执行；必须在整合候选上完成）

| 范围 | 当前入口与保留条件 | 待接线与放行 |
|---|---|---|
| A 至 E，25 份 | `scripts/verify-windows-resumable-tasks.ps1` 的 `$suite`、`$want` 与各阶段文件门；16 份非外控、9 份 worker。脚本默认 VM、PE、Hosted；保留原轮数、每轮 100 次竞态和各分支线程观测。 | 真 `wang run <source>` 和 `wang build <source> --no-plugins -o <pe>` 用同一组诊断/标记。VM、默认 PE 必须与原基线一致；Hosted 的正控阻塞见下，不能通过过滤模式获得 Stable。 |
| F，3 份非外控 | `crates/wang-cli/tests/resumable_task_parity.rs` 的 `after_ms_ordinary_wang_can_join_resume_cancel_inherit_and_drain`、`after_ms_runtime_i32_has_explicit_bounds_failure_without_unstructured_trap`、`local_deadline_prologue_and_ready_result_agree_on_source_archive_and_pe`。 | 保留原 stdout、stderr、原因码、末句柄 drain 以及独立的容量和无启动定时器控制。该组原本不支持 Hosted，继续查明确拒绝，不能推断为 Hosted 正控。 |
| F，1 份外控 | `scripts/verify-windows-local-deadline-resume.ps1` 只观察 PE。保留 timer baseline、两条中段标记（任意序）、相同线程身份与 scope cancelled and drained。 | 源 VM 与冷运行复用同一门序；独立工作目录、60 秒上游原值、先实际挂起再触发取消，不以睡眠代替证据。旧脚本本身不是执行前入 Job 的证明。 |
| 全部 29 份冷读 | 现有脚本不是冷读全覆盖。 | 每份以同一源码 `wang build-lib <source> -o <cold>/<stem>.wanglib`，在无松散源码的独占目录 `wang run <archive>`，仅允许已知安装提示，复用各自断言、文件门和退出预期。不得用源码成功替代。 |

**合并阻塞：Hosted。** W41 的 `scripts/verify-main.ps1` 将脚本默认三模式作为 Stable 正控。S3 的 `crates/wang-aot/src/lib.rs` 在设置 `WANG_AOT_CC` 时明确拒绝 typed Unit；因此 A 至 E 这 25 份换槽后不能沿用当前 Hosted 正控。须在同一调度器上实现支持并验证，或另行评审、明确版本化改变此契约并保留旧版证据及其它合法 Hosted 控制。当前 **没有** 改名、删模式、放宽断言或批准该变化。无论哪种方案，运行前均须在私有 Windows Job 内有界执行并核实退出、输出完整及归零；不能裸跑等待外部标记的样例。
