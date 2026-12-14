## 1. 先冻结调用边界与探针（P01/P03）

- [ ] 1.1 共同评审 R4 可恢复错误例外、宿主重入、独立 PE 非返回路径和超时隔离策略。见 [验收矩阵](specs/coroutines/spec.md)。
- [ ] 1.2 约定私有域、预留和回收接口；先用屏障、假钟和按域计数证明取消/入场竞态及延迟归还，不把静态证书当运行期身份。

## 2. 核心实现（P01）

- [ ] 2.1 在 VM 顶层入口固定首错，区分 worker、内联调用、可恢复请求、冷初始化和 reload。传递归属并关闭失败域，不改变正常 drain。
- [ ] 2.2 接入普通任务、休眠/就绪续体和计时器；保证单次清理、终态发布和收尾确认，覆盖未入场、晚入场及超时后的晚到回收。

## 3. 原生用例（P03）与交接放行

- [ ] 3.1 独立实现 Win64 可恢复用例的域、首因保护与安全重用门；核对独立 PE 不变，重建必要运行时对象并验证缓存身份。
- [ ] 3.2 分开记录 VM 源码/冷包、宿主、Win64 同进程测试、独立 PE 的结果；再对照 C1 私有交接丢失与已返回 Failed 句柄。不得以单个交接样例替代根错误证明。
- [ ] 3.3 补齐语言参考、测试边界与证据，审查通过后再更新现役规范。本提交仅验证提案格式。

拟议局部入口（待实现，不得把零匹配计为通过）：`cargo test --locked --offline -j 2 -p wang-core --lib root_quiescence`、`cargo test --locked --offline -j 2 -p wang-aot --lib native_case_tests::root_quiescence`。另以 `wang test <聚焦文件> --strict --native -j 1` 核对真实包装器并和 VM 比较。每项需有独占临时目录、已归属的 Windows Job、有限超时及回收复核。无整仓回归要求。

提案格式复核：`openspec validate quiesce-failed-root-invocations --strict`。
