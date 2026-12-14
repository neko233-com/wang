## 1. 设计证据（本次仅文档）

- [x] 1.1 对照 W20 现有 Win64 发射和用例收尾，标明 N2a/b/c 三份隔离证据的适用范围及不可移植的试验代码。
- [x] 1.2 区分静态捕获计划、一次性交接、动态域票、Task 观察记录，列清首批文件和后续拒绝边界。

## 2. 最小独立合并批（未实现）

- [ ] 2.1 `crates/wang-aot/src/ordinary_task.rs`：由现有分类器生成唯一不可变计划，保存实际启动变体、目标、实参顺序/同型与获取和释放策略。区分不在范围与矛盾元数据，移除重复分类逻辑。
- [ ] 2.2 `crates/wang-aot/src/lib.rs::emit_task_spawn`：在原有 Win64 普通入口消费，输出槽、符号及引用操作不变。不得另建发射器或仅在测试中读取计划。
- [ ] 2.3 Windows 组 W1：0/4 参数、借用/构造/普通函数返回、同值多次捕获、错误目标/序号/类型、5 参数、Channel/Clone 和非普通变体边界；核对既有受检 VM 与新生成默认 PE 输出、引用数和槽顺序，确认没有新增运行时导入或对象更新。

## 3. 真实交接与用例域（未实现）

- [ ] 3.1 发射与 freestanding 运行时共用一个私有版本约定；暂存清理覆盖初始化、测试本体、帮助函数与 worker 退出，不移植 N2a 原始回滚或 N2c 全局暂存。分别核对标量空析构和混合 Arc 有类型析构。
- [ ] 3.2 W2：消费前的实参失败、上下文拒绝，消费后的无回执、真实 Failed 拒绝、TLS 失败、取消跳过与正常完成。逐项观察副作用、释放数、弱观察、别名及“释放先于终态，通知先于退票”。无故障测试走同一生产算法。
- [ ] 3.3 W3：域覆盖真实测试 init/body；较早被阻塞的 Send/Receive、Join/Select，父子逆序和多级父链、同 token 外来项、已封入场、失败不污染下一例、单一超时停止。对 `LaunchWith`、挂接、受检叶、fallible、分离及仍未证明的载荷逐项登记适用性，未覆盖者不准默认切换。
- [ ] 3.4 `crates/wang-cli/src/native_test.rs` 与生成的原生测试 main：W3 同验原始诊断在前、状态帧不伪造、后续例未运行、非零退出、有限等待与精确进程回收。独立 PE 仍按既有致命退出处理。

## 4. 域完整性与切换（未实现）

- [ ] 4.1 W4 计时器：零/长延迟、外来早到项、本域晚到项先撤销、容量拒绝、入场对关闭。核实共享服务不受损，本域 active/pending/回调都归还。
- [ ] 4.2 W5 续体：休眠与重挂、真实内部 deadline 子票、初始化 spill 与捕获、就绪/撤销竞态、迟到投递、容量边界。核实一个逻辑帧只退一次及外来目标不受影响。
- [ ] 4.3 W6 切换前在同一候选上合批：源 VM、默认自链接 PE、真实原生测试 CLI、分配计数和编译器/COFF/缓存匹配；拒绝新旧混用。记录既有调用方覆盖，更新用户文档及现役规范前独立评审。不可把私有试验或零匹配折算为通过。

## 复核入口

本次只检查本变更：

```powershell
openspec validate unify-win64-task-invocation-ownership --type change --strict --no-interactive
```

下列为后续 Windows 局部组入口，**本提案未执行**。每组使用独占工作目录、有硬截止且先归属后启动的 Job，核对实际用例数、退出码、原始诊断和零残留。W2–W5 的新增过滤器与最小文件须随实现提供，不能拿下列已有回归作为替代。

```powershell
# W1：已有计划和顺序对照
cargo test --locked --offline -j 2 -p wang-aot --lib ordinary_plan_classifies_exact_operands_without_claiming_legacy_channel_or_clone
cargo test --locked --offline -j 2 -p wang-cli --test resumable_task_parity checked_ordinary_task_
# W3：已有原生首错与帧边界对照
cargo test --locked --offline -j 2 -p wang-cli --test native_first_failure
# W4/W5：已有计时和重挂对照
cargo test --locked --offline -j 2 -p wang-cli --test resumable_task_parity local_deadline_prologue_and_ready_result_agree_on_source_archive_and_pe
cargo test --locked --offline -j 2 -p wang-cli --test resumable_task_parity second_pc_parks_owns_its_spills_and_releases_the_same_ticket
# W6 [planned]：$CaseFile 指向新增的本地受控源文件
wang test $CaseFile --strict --native -j 1
```
