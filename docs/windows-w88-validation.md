# W88 Windows 局部验收

- 候选：`2c52d4a0588839a067c326f2eb90fd7ac3d71808`，树 `e7da3d6e3c99dfcf6075421e1b3b4a80887576ea`；基础：`a1b13b3171da948d4b7e6528fadfd0007008be5d`。
- Foshan，Windows x64 MSVC；本机离线定向验证，未调用 GitHub Actions。局部通过不等于 Windows 已生产签收。

| 已验证路径 | 实际边界 | 凭证 SHA-256 |
|---|---|---|
| 自有 Channel 的关闭 | 真实进程内 Core 测试分别验证根取消先发生、关闭先发生及独立使用者持有的 FIFO 值不丢失。不是通用等待或 native 根取消证明。 | `6BBDEEDD4FF671D6665108DD6366BCE143E0A229FDA41DECE29E271AEBE3B576` |
| Rust 宿主恢复与去重 | 实际宿主先拒绝不合法的初始化，再恢复完全相同的 v1 字节。看到 v1 重新入队后旧根继续执行，根和 worker 没有重启；确实不同的 v3 成功，原 worker 仍按 v1 结束，16 个 worker 和 watcher 全部退出。重用有真凭证的 W87 ABI2 样本，不声称重新打包。 | `D7CBD3C9A6AC3631F1873E1C86AF9A5AA79B3C179901AFA2DE594386F7E032D9` |
| 临时强引用经过一个合格的标量读取函数 | 编译器边界测试仍拒绝未证明或多跳借用；正常样本的源码 VM、真冷 ABI2 和独立 AMD64 PE 一致输出 19 字节，不扩展为任意借用或通用逃逸。 | `E543CE537FD9DB94C2A960BB16A30DE46BFE7437DAD9B19EFE384DC588E4A402` |
| Windows 原生产物新目录发布 | 显式新选项写入真实 PE、COFF 和报告；两次实际发布、旧版保护与晚到冲突分开验证。这个用例只验证发布完整性，不执行两份生成的程序、不作跨卷或非 Windows 承诺。 | `6BBDEEDD4FF671D6665108DD6366BCE143E0A229FDA41DECE29E271AEBE3B576` |
| OpenSpec | 只跑新增的两个 `--type change --strict`；未跑全库规范。 | `6B3095BD53B4E264FFA21FFFB2E5D591170EA176DAFC22A9FDA6EB7C42D335A8` |

七项 Rust 定向选择器共用已验证的一次 Cargo 测试编译和实际六个测试产物。第一轮的两项已真实通过；宿主正常拒绝坏候选时输出预期诊断，展示门禁随后停止。原结果保留，续跑只执行从未启动的另外五项，没有重新编译或重放已经通过的用例。

构建结果经独立自然退出的暖确认：五个实际 Cargo 编译单元均明确为 fresh，CLI、Host、Embed 以及对应输入和 AOT 脚本产物逐字节相同。确认凭证 `3F9901A14C5AAD5BD0154E1B978346139D04DC50878731994D6F4EA46069BEED`。原始构建返回 0、双流结束后，唯一同 Job 编译辅助进程单独核验并清理，不把它记作自然退出。

Windows 全量、MSI 安装和卸载、正式性能与长稳，以及 Linux/macOS/iOS/Android 均未验收。
