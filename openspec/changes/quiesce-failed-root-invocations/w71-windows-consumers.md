# W71 Windows 真实入口：自有 worker 睡眠

共同构建源码 `dea587fecdd677c19642cf798c12f5a774c3f511` / `2ecbfc8f05b1e38531f618b6390b9cf308b36ae7`，Windows x64 MSVC，正式 CLI SHA-256 `9E94545723F1B4413E138E8B8782C27AB2E1CC2E612501C74B5B01775D5595B3`。每个局部执行均入独立 Windows Job，双流自然结束、主动进程归零；没有强制停止。仅测试普通非 watch 的源码／冷包入口。

| 局部步骤 | 实际结果 |
|---|---|
| 同一份受检源码打包 | 真实 ABI 2，仅一个模块，内嵌源码与输入字节相同 |
| 健康源码运行 | rc 0，stdout 恰好一行 `worker completed`，stderr 空 |
| 普通源码入口遇有限断言错误 | rc 1，stdout 空，stderr 保留原始断言与栈注记 |
| 只含归档、无源码的新目录运行同一包 | rc 1，stdout 空，stderr 只有相同语义的一条 JSONL |

两条失败均保留断言 6:13–27、`stop` 20:5 与 `main` 1:1，无后续 worker 标记或第二错误。单独的[核心测试](verification-owned-vm-sleep.md)实测已进入宿主睡眠片、自有任务终态和最终退票，并验证同池的其它任务不受影响；CLI 的耗时不能替代内部清理证据。未验证未证明调用、第三方阻塞、外部取消、watch、宿主或原生根。

- CLI 构建回执 SHA-256: `211D9266951A7F549BFECBFD58468745F3422B2350CCBBD1BBC1F927DC63D1E8`
- 局部进程回执 SHA-256: `FE971FCA8B6CC92D04A531E32EF4DED9C80C148E61DD869E6FA271543F5C2A11`
- 真 ABI 2 包 SHA-256: `500C44DC135E36116973D37E4CB2DFBA726459BEB5A6406A48C67F4342041BAE`
