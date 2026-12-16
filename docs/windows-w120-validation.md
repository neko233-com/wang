# W120 Windows 局部验收

Foshan / Windows x64 MSVC。主线基线 `dcf9ae482fca0d9cd87f7075cd49444ccf1d83ce`；实际产品候选 `05c30edf3256ae59bb0a62f64f66b8960d8d8cbf` / `f168ab1f4028bcdb5581ff82f287cc286de67a3e`；仅边界夹具的最终候选见下。

- **VM 任务和收包。** 终态仍可查询，历史任务槽不再拥有取消令牌及祖先链；实际 worker 和在途观察拥有各自持有期。受管 Channel 停驻接收在已有 Channel→Task→账本次序下核对当前取消凭据，失效或关闭不得消费 FIFO。未实现历史任务槽的回收或新的原生任务支持。
- **借用、热更新、编辑器。** 受检 List/Array First 与 Where 跟踪引用元素借用，Where 的新容器仍可改写。热候选仅在提交后按序发布 stdout/stderr，失败丢弃且不能提前消费输入；不承诺一般宿主 I/O 回滚。泛型类型使用导航到本作用域参数，不猜测同名模块类型。
- **浮点和纯 Wang JSON Wire。** 有界字符串编码、重叠窗口安全写入和不改词法拼写的压紧在实际 VM 中验证。受检同步 SIMD 新增按位确定的 binary32 减除；算术 NaN 统一，其余位保留，Windows VM 与原生对拍。

## 实际本机证据

- 第一次真实编译因三个旧取消字段引用报 Rust E0609，未产生测试结果；原始 Job `50258000DFCC01AA5E7A8855FB03B5BF0247C88E1F4BE19AD4EDEAB9DA6BFF5F`。修正实际代码后，单次锁定离线编译通过，收据 `C17F1846992A51C3CF900280EF231246BD0ADC1980C3125B7C8DE282263171D8`，正常 CLI `307A31CD20607BBACE9460BD6FFE3FF2C481A6A2BD6C19BAD03686294B24408A`。真实进程退出 0，双 EOF；根退出后仅另行回收确认的同 Job 编译器辅助进程，不计自然退出。
- 首轮 15 个定向 Rust 精确用例的聚合 `05D0B9BCADFEC3199194EDF0308364660D76CEEAA1B8066C7623018C10135B5F`：14 通过，1 项夹具失败。该夹具两个拒绝／回滚路径的断言已通过；最后测试成功发布到新代后才误调用新代源码未定义的 `current()`。原失败 `398492C21A5B7D16720B43AFFCF51100192862B4D6EB6815ADFF7D640392DF0A`。只给该夹具补定义，代码与断言不变，最终 `6905f70f678fdfeea51d489e9589759f1cdb409a` / `44679ed7597fcd75d725ac2bbd72662bfd856a1c` 只重编一份测试并实际重跑该用例一次通过，编译收据 `D23A677DA3FB0E4187F97967F6000CB63C47452BD551602342B388E3A7D3F0B5`、单项结果 `1D3CD31366C4F206AA7E3D4D0AC8A104AAA3AA97321ADC592F5DC699813C03A0`。原 14 项没有重跑。所有定向 Rust 进程双 EOF、自然归零，无强制清理。
- 实际 JSON Wire VM 定向 **3/3**，收据 `5F03ABF1285478E5A62A4B064514FE38104A4121E90C4D7687719B466A31C927`。SIMD 实际 VM、无插件 Win64 构建和移除松散源码后的独立 PE 均退出 0，双 EOF、自然归零。VM 与 PE 标准输出逐字节相同（`float32x4: canonical sub/div` 加 LF），stderr 为空；PE `E3275486E99E5D608982A02B17E4379FCC0BCCCA48A7BF648C3EEA53FCD7A1FF`，对拍 `C4C9FC87E4B2376105F9C93DDACDEFC32E77113B915613DE835015C0B2E27018`。
- 三项变更范围严格 OpenSpec 均通过。热更新规范第一次因要求段落超过 500 字符失败（`9C703A28A5C44F92A137BCCA3D64E4097EEA2BF11672F3C8DB21B5B636E70658`）；仅重述相同规范后，单项实测通过（`84EFF4D43D6FCFB0D63345D7E4D9DB1E4ABF9BF4754D80B99FBADA620A392D98`），未复跑已有通过项。

未使用 GitHub Actions。无全仓、正式 72 小时、独立 MSI 或其它平台验收。仅按新增本机证据调 Wang 库工具域能力估分 +0.22 个百分点；Windows 核心估分不变，完整基础契约仍 7/25。
