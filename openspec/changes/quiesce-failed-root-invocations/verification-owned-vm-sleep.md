# 普通自有 VM worker 睡眠：定向验证

私有受测提交 `864f6b78ac6985d99f93ed9a242a82dc8239bdd7`，树 `885858cd23a2d8e99675426dea52342677b85ac5`。仅 Windows x64 MSVC 核心定向用例；未构建或执行独立 CLI，不据此声明生产入口或其他等待路径通过。

    cargo test --locked --offline -j2 -p wang-core --lib interp::ordinary_ownership_tests::sleep:: -- --test-threads=1

实际 **2 通过、0 失败、0 忽略、193 过滤**。独立空目标、调试信息 0、WANG_* 覆盖移除。Cargo 根 PID 74008，在开始运行前加入专有 Windows Job（180 秒），启动时无其他 Cargo 根；真实 rc 0，两条流均 EOF，退出时和清理前自然 Active=0，无遗留 PID 或强制终止。

- `closed_sleep_retires_only_the_authenticated_worker_without_a_later_marker`：用实际普通 Job 的账本确认其已完成一次真实宿主睡眠片，不仅是已入队；私有根关闭保留原断言错误，观察到同一任务的 Cancelled 终态、body 完成和最终退票，且没有该 worker 的睡眠后标记。同池另一个域也经过真实睡眠片，独立域任务和无归属任务都实际 Completed，只收到这两个正常标记。用例随后只回收自己创建的有限 worker 池。没有以耗时替代退票或声称强制抢占。
- `sleep_proof_requires_the_worker_role_and_exact_leaf_without_touching_custom_main`：只为解析后的 `Time.SleepMs` 与已检 `int32` 实参加入 worker 证明；同一 helper 在根端或冷初始化的路径仍不能使用该证明，extern 实参保持未知、宽型误传仅做静态拒绝。自定义宿主的主调用实际接收原来的三次请求 `[0, 0, 7]`，保留负值归零和零值。未执行任何拒绝的程序。

实现以真实普通 worker 和同一直接账本信号为前提。正值切片只为检查这个私有关闭信号，正常节奏仍依据单一单调时间界限；不是可配置截止期、新 Task、共享 wake、取消令牌传播或睡眠服务。未测原生、Wasm、watch、外部阻塞、公共宿主覆盖或陌生工作域。

## 工件

本机回执根为 `.codex/wang-foshan-receipts/`；运行目录 `w71-owned-sleep-864f6b78` 和独立脚本目录 `w71-owned-sleep-gate-864f6b78`。下列均为 SHA-256。

| 项 | SHA-256 |
|---|---|
| sha256.txt | 9217831B2E1F3E83D31266EAD97E044EE45125847A899EDEADC81D54495407C5 |
| gate.ps1 | F4292CFA54A87ADFB551E9A4BC2A2A5742DFA58FF0E67AAB93970FA41A82E96B |
| Cargo 实际单测映像（x64） | 5FE6CD230FB47CBFFBB93244673967C749D7B29FC29BA36E29E36DF57DDF42E5 |
| 同次 .d | 71CA6163936B5AFA848484F31056A357100D7B08338114E0A49B3DEB230176C3 |
| wang_core.artifact.json | F6206BD9EEAF602BBB4850FD5D96EC6A0A81AC878382B817F530D621710CDA6E |
| core.out | 36E425A70C1B61CCE4D4EE4517C8E973ED06B85C5399CF89A4CEE4DCFF5F6E73 |
| core.err | C362FF20E1A5FA63B526F09B2138785FA9C87E192ED0EE6EB7C6AE74488D7624 |
| core.result | 314331BF0AF9CD413FC9EC4A02CA2E871D6F2483F12B8D9B2ED1AFC06DBAA018 |
| core.cleanup | 9433C5462A552A8D9AF9B19483E34B2AFB862ADED4368011BEF4862355A5804C |
