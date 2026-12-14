## 1. 文档依据

- [x] 1.1 对照 W25 的真实 init/body、失败出口、发帧和 CLI 校验位置，区分 W2 私有交接证据与生产代码。
- [x] 1.2 定义创建域、预约、R/N、域内外通知、截止、停止及未运行计数；明确后续拒绝范围。

## 2. W3a.1 私有真实入口与普通任务

- [ ] 2.1 校验整图、镜像版本和缓存。默认及独立 PE 不导入私有符号。受检普通任务仅从已证明根进入，借用通道须另证类型、存活期和不逃逸。缺元数据或未覆盖操作拒绝整个 opt-in。
- [ ] 2.2 真实生成的初始化、同步 helper、本体各触发不同首错；下一个初始化器、本体、实参及 cleanup 的副作用计数符合退出边。检查空消息、内嵌 NUL 和超过 1023 字节的消息逐字节只一次，第二次失误、worker Failed 不替换首因。
- [ ] 2.3 同一 PE 以独立 ready 握手和等待点回执证明本域已阻塞 Receive 及满 Send；根错误不再开门，协作退出后下一例正常。另验普通完成、无回执、真实 Failed、TLS 失败、先预约或先封闭，逐项核捕获释放、发布、通知和最后退票顺序。
- [ ] 2.4 注入本域唯一未回收票及单调时钟，验证截止前后最后归还、迟到确认、根清理耗时、Stop 不再 OR、不重置 mock、不再 init/body 或 global drain。开例前失败无假行。

## 3. W3a.2 挂接和外域

- [ ] 3.1 验证 worker 继承，LaunchWith 的同 token 外来 epoch 0 及其后代不取消、不等、不写首错；只让外域持票时，失败的本例能 Quiet 并进入独立下一例。外部工作由独立有限路径回收。
- [ ] 3.2 用屏障逐一触发无线程父 R 先、N 先、多层挂接与并发兄弟。每项只发一次终态、确认一次通知、最后退一张域票；不得伪增 pending。
- [ ] 3.3 在通知持源期间暂停、交接后让外域继续、再反向投递。跨代、重复及晚到回执不抵本域票；来源释放前不得静止，交接后不得再等外域整个本体。
- [ ] 3.4 分别证明 Join、Select 等阻塞边和 fallible worker 退出；未证组合、分离、任意 FFI、timer、resume 明确不进入该镜像。

## 4. W3b 有界真实 runner

- [ ] 4.1 验证 Win64 实际 `run_file` 挂起归属、并行排管、进程树超时和归属失败回收；同名无关进程不受影响。文件截止不是域退票证据。
- [ ] 4.2 真实 CLI 验帧和汇总：正常、失败后继续、首例前 Stop、中间 Stop、末例 Stop；选中未运行不算失败或通过，stderr 首因先于解释。检验半行普通输出、重复/伪造/缺失/乱序帧、异常退出、超时与残缺结果的区别。
- [ ] 4.3 记录 Windows 精确源、私有对象和 PE 摘要、模式、实际通过数、每个 Job 的时限和零残留。新旧 COFF 或缓存不匹配必须拒绝。W4/W5 验收与 W6 推广另审。

## 复核入口

仅文档校验：`openspec validate design-win64-native-case-domains --strict --type change --no-interactive`。

以下为**后续**本机 Windows 局部组，第一条仅作既有行为对照；后两条为待实现过滤器，须另配真实 PE / CLI 受控输入和有界 Job，不可执行已知会挂起的旧反例，不可把零匹配当作通过。

```powershell
cargo test --locked --offline -j 2 -p wang-cli --test native_first_failure
cargo test --locked --offline -j 2 -p wang-aot --lib win64_case_domain_
cargo test --locked --offline -j 2 -p wang-cli --bin wang native_test::tests::case_domain_
```
