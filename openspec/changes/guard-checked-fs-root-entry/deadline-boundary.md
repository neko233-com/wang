# ENTRY_V1：60,001 ms 边界与观察者错误（私有）

2026-12-15，Foshan Windows x64。沿用[上一次证据](entry-validation.md)中 B 的真实测试镜像与五个对象。
本次只链接一次、运行该新 PE 一次，两个 Job。没有重建 Rust、C 或汇编，没有重跑 0 ms、
旧单元组或提前安装资源，也未启用默认路径、Hosted 或缓存。

## 唯一变量与结果

- 来源：`b8d08a25c3289da3cf7f533d1bfa37ec965f854b`（tree `0c347a28f57746d06203bbe062c8a08a71279ba1`）。
  工作树 `54c448c16b4f7781dd5073d0f36a2509277ab1dd` 相对它只有前一份收据。
- 用 B 的 `input/main.wang`，只把唯一一行 `let interval: int32 = 0;` 中的 0 换为 60001，
  256 B、UTF-8 LF，SHA-256 `4F0E36572CB11D6953A5EE2B60C3CB32543E49D88738EE0DC19669D6C9B1EF40`。
  `input/wang.toml` 不变：`3A49EA25B53A818AF99018D81E279E60820EA8EC670902D131C7D81DD2B0FC26`。
- 复核 B 的真实测试镜像与同名 .d、归档副本、原 38 份原始输入、ENTRY/栈/Types/Sync/Log。
  受控测试 `linker::coff::checked_fs::tests::fs_root_pair_link_checked_source` 1/1，过滤 93。
  检查了 marker、完整闭包以及独立 PE 头、入口所在可执行节和导入表。新旧 FS-CLOSURE 行相同，
  而生成代码、链接输入摘要和 PE 均不同。新 PE32+ AMD64 为 64,000 B，入口 RVA 0x31E0，七节，
  与原来相同的 23 个 kernel32.dll 导入。
- 独立空目录直接运行新 PE，无参数。根退出 **0**；stdout 为空，stderr 唯一 27 字节
  `wang: task panic: observer\n`（最后一个字节 LF）。这是观察者得到 Join(false) 后的真实业务 Panic，
  不是根报错，也不代表工作任务成功。代码中的上界拒绝产生真实 Failed 句柄；**不是**既没有
  Task 也没有错误，更不是实际等了 60 秒。该分支未受理定时服务工作。
- 两个 Job 在恢复执行前各自仅含对应的一个进程。均真实等待退出，双流 EOF，未强收，最终
  Active=0，无工作目录残留。执行后重新核了原始证据、所有输入与新 PE。运行 Job 在退出和 EOF
  时仍观测到 Active=1，稍后自然归零，不对这一成员作身份推断。

| 独立 Job | PID | 限时 | rc | 退出/双 EOF/归零 (ms) |
|---|---:|---:|---:|---:|
| 仅链接 | 82868 | 30 s | 0 | 232 / 237 / 238 |
| 新 PE | 131224 | 15 s | 0 | 66 / 66 / 98 |

**证据边界**：此处证实越界参数下的实际可见输出及进程退出；不把静态路径推导写成对内部计数的独立观测。
没有测试已接纳的长定时器、实际双索引挂起、取消、工作线程或服务线程的 Wait/Close，以及独立 T/F/R/N
清账。没有启用额外观测或输出协议。

## SHA-256 索引

| 项 | 值 |
|---|---|
| FS-GENERATED | `9882660E637015BE22DCD3DC5CAFE66F88579740ACA3CEDB41305BBD3BCAFBCB` |
| FS-LINK-INPUT | `896ABCAD74D4A7C6E48E50601F366F1060258A92614D2DBA650214A6BD3289BD` |
| checked.exe | `AFF3A43A6C0EF3E3FE2CEA333E3B1F5D0E2BEF3BE9A964904809A3E69C3B4F4F` |
| bound.admitted.json | `9828710E19E91D81D808033F1582EE21CCA52A89F70DE66649490562345FBE94` |
| bound.err | `D9586625DF1DAE4699A585D34A777EB055773F460625146A7F4544AF2C5FBFB7` |
| bound.json | `0BBB6C447E7AF0804390F1AFB5007835A269E48439453F911680A3575E19EB34` |
| bound.out | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| bound.start.json | `1AF4E81C1F8D5D085C0C82A84FFE250BDADD91B549A9ABB0BF2836B691EAC764` |
| gate.ps1 | `B41648EC71311739E2AA5621E2D51ADEF7788AB4174A5FFC63FB705F8048A7BA` |
| link-inputs.json | `9674882809009B1439BE2EED3AD3C00F279888F3ADBCDB20DDE75A24FEDCD7CF` |
| link-only.json | `BF6AF8D5F62B6BE8DFF146FF6138904002A7AF973A2D26A7040DA3B318AEBFD9` |
| link.admitted.json | `E5F7BDAC6C92ACAF297B6EDAB5CC117843543C4B05E0BE57D7D97F4E096F3336` |
| link.err | `E3B0C44298FC1C149AFBF4C8996FB92427AE41E4649B934CA495991B7852B855` |
| link.json | `B2F67E1420B013AF9170D5F3DD2887CD0E4637E22632767448355355A4FE6193` |
| link.out | `43382C5247760D94DAFA57784272EB9B7B91586DCF59DB2E766BDC18A3F28602` |
| link.start.json | `D034A11635641DB8D67D417678758E8143DAD87818CC999A43D332107D19E214` |
| result.json | `322F7FC68841DFA5A1DB556C1652CB8E424883A6FDAA38ED5B5701F010F74699` |
