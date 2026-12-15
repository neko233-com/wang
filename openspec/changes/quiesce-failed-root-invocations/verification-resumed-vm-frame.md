# VM 续体帧归属：定向验证

根调用失败收尾提案的局部证据，与[普通任务](verification-ordinary-vm-ledger.md)和[直接计时任务](verification-direct-vm-deadline.md)的回执分开。仍只由私有测试入口签发初始归属凭据；没有启用默认根归属、关闭、取消或错误清理。

## 实际执行

Windows x64 MSVC，两个独立空目标目录，编译调试信息 0，进程中无 WANG_* 开关。两个 Cargo 根均在执行前进入各自有界的 Windows Job，启动时没有其他 Cargo 根；都取得真实退出、stdout/stderr EOF 和自然 Active=0，未强制停止任何进程。

1. 源码 685e5deab9c9ac777fa7dcc63b043300fcbbc486，树 9ffe0520753a707a0e1b570e5fb39d317d2e9abe。PID 123480，exit 101；筛中两项：**PC0 计时子任务通过，重复帧的夹具在 checker 阶段被拒，174 项过滤**。拒绝码 E_TASK_RESUME_UNPROVEN：夹具尾部使用了不属于封闭续体尾的 Assert，没有执行该夹具的续体。

       cargo test --locked --offline -j2 -p wang-core --lib interp::ordinary_ownership_tests::resume:: -- --test-threads=1

2. 仅修改私有重复测试夹具及其 Rust 终态校验，移除不支持的 Assert；产品、验证器和已经通过的 PC0 用例不变。受测源码 9d86c6122cca54a342dac2502210eb1fd3e94fc4，树 980f5805bb7110cc0cdc4f5ae22111556fdc3901。PID 18688，真实 exit 0；**1 通过、0 失败、0 忽略、175 过滤**。只跑原来未通过的一项，未重跑 PC0 或之前的四个账本用例。

       cargo test --locked --offline -j2 -p wang-core --lib -- interp::ordinary_ownership_tests::resume::one_admitted_frame_survives_repeated_park_and_winning_handoff_tail --exact --test-threads=1

## 两次验证分别观察到的事实

- **真实重复续体**：同一个 Task 标识与单张帧票真正进入等待，从不同外部 Task 槽收到完成，经历四次 PC2 和最后一次 PC3 投递。最终成功、帧体清理后，取得帧的那次接棒尚未退出，故账本行仍活跃；它归还尾票后才退账。测试驱动的四个真实依赖 Task 独立完成，未被认领。
- **实际 PC0 计时子任务**：受检 PC0 路径实际创建独立、有归属且保留结构父链接的 timer Task，真实终态唤起同一帧的 PC1。帧先完成，timer 行仍在自己的服务活跃扣减隔栏中；扣减后只退自己的票，同池另一个无归属 timer 仍挂起。最后测试通过原有取消接口清理自己的对照 timer，不是根取消。

## 回执与边界

| SHA-256 | 初次两项 vm-resume-frame-685e5dea | 只重测原失败项 vm-resume-frame-9d86c612 |
|---|---|---|
| sha256.txt | D68A4C0EE46245B7C7049F6F4767C589676205BB448EFCA2E1436CE1CB4251B5 | 0A8ED0E47C9CBCA1422C16B52F987DE95B8E2035DCB6E5ABF486BCC54C6CA4C5 |
| Cargo 实际单测映像 | C1D5BC414FA20ACD6BF7D5315A1C65113B76C7EF2726FF2A7134D635B39D2C6D | 22CF0D0932201C3903D7CD28EC7D58861B778EE5564D7ABF51325E9BCBBB4C52 |
| 同次依赖文件 .d | 2B3B36156BDD906DE27059D0DA1CCAB1ABCDA2B4E2D4886D33E55F8CF8A8CD49 | BF3D4B9DD079792533A368E203E5EF6B9C6848FBDFCDC9173F73E2732D9C19DF |
| core.out | 76C32FFBA83B92592ED0BC9C72C28ADD83377BD9F3CCD99D44DB43C1F3E5EDF7 | D0070AC61A60DCF39EF3A82D437E949DBBC5B3B69051B4AF76E1F642E3DA8525 |
| core.err | 592525F8ECE90BD5B741BA5A4A467FF5DF05B72ED893E9F40FC000E204DBA19F | CB950EFAC87EABAD0868C1923B39F97898786F72A313A3977FBED99234B1F84D |
| core.result | EC3FDC5D4006401F12590EA8BB1F647F54F608925133EEE9B43C97C382A1A401 | 71A3F128F911453DF45905284076ADCCD2A0656E45D495367CB20957A1A1A2B8 |

记录的是分开通过的两条局部路径，不是一次 2/2 通过。没有测试容量拒绝、回调竞态的全部排列、默认根入口、根域关闭或取消、超时、宿主/重启语义、CLI 或原生后端。历史 TaskSlot 不由此清理，单项退账也不是整个根域的静止证明。
