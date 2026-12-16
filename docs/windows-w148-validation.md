# W148 Windows 局部验收

Foshan / Windows x64 MSVC。基线 `57cbfd405c8a6c0aa3e08c91ad31871682572bdf`；普通实测候选 `a844f5d6d829680904c6ecdab55accf93c655c5b` / `a9ad18c1fbdb54629510f579eef74f90603c8280`；可选发布器实测修正候选 `f13c7dbd2e13a80cff6415cc35e6ff0d7194f3ff` / `3e8adfaa1bdba3c36b20b003efa90b7333b9e858`。

- **可选正式原生入口。** 仅在开启 `win64-stock-deadline-native` 的 CLI，以本地 Win64 MSVC Console、无插件、准确受检单源与有效包权限走 `--publish-new`。不替换已存在的版本，不回退到普通原生、VM 或外部链接器。三份从 Wang 源码实际生成的独立 Win64 PE，仅携带各自 PE 在无源码目录运行：7 输出 `7\n` 并退出 0；-1 报 `E_TYPED_TASK_FAILED`，真实有效的 60,000 ms 计时器按观察预算报 `E_TYPED_TASK_TIMEOUT`；后两者没有 stdout。分别受控退出，不能用进程退出来冒充原句柄回收。
- **正式 CLI 验收入矩阵。** 统一起跑门先验证普通 stock 的真实 Cargo 绑定，再同时恢复受检来源证明和一个新的 stock CLI 场景。两个外层测试进程实测共同运行约 81 ms，均通过。实际唯一内层 stock CLI 另由 CreateProcess 之前的精确 Job 归属与进程上限证明，输出恰好为 `0\n`；不把外层进程重叠当作内层重叠。通过后释放原普通 CLI 的写入保护，再允许可选特性的编译。
- **分开输入与验证。** 普通 C／ASM 临时重建与仓库的 stock 字节一致 `F364A0765F2EE21F1C593F21BCF973DE74C9FB0549E216A0774BE2DC3481E6B3`，独立生产角色另行实编 `67FE8C3FCCDBD761449D1A2251DE8C7764A8DA3DCC25F1F0495BDC9668A4D216`。普通编译后，经单一共享运行目录的一次可选编译，确认正常 stock 不含替代对象；可选 stock 才包含经实测、固定的生产与栈对象。

## 本机证据

- 首轮普通编译报告仅 Win64 crate 内部类型导出的条件编译错误，真实失败保留 `46C734CFE046C4ABAA9D73FBDF57682460D31381C422077E450B9C5A573F259D`。修复后普通编译 `9AAFAF1F1D3E556BDEC39229EBD25793768650A25A8E42CD99EFD7F1FAC15A35` ；混合共同起跑 `E7F2DF94993D6AD6174ECE5DA00140FEA193ED28D8A1722A0A09BDFD894A51FC`。
- 可选 CLI 离线编译 `499BF5065381CAAD1135C2870A46AEA3A2989619493061FEFBDCB73F2878DE94`；初始可选用例的命令拼写错误留存，没有启动 PE。修正后模式拒绝和不覆盖原版本通过；首次正例到达真实发布，因子文件句柄仍开导致 Windows 拒绝目录改名，原始 `1C0141458F4BD5026BBD1A112F836EA341558C91F6A954F1C68808EF679C7DBE` 保留。修正发布器在一次不覆盖提交前重新验证并关闭子文件句柄，提交后再核对子文件身份和内容；该正例在可选修正编译 `75DDA892E5F344207F280AFA98817388DC5D53C443F1BB962ADB8AB1ED164D99` 上通过 `B4BBE27B69ADE8F86EDA0D3961753191EBD8A2A3DA1C8D811E51ABF27A86632A`，三个 PE 均实跑。只补失败正例，未重跑已通过的准入拒绝或普通矩阵；不承诺同用户恶意修改或操作系统崩溃时的事务。
- 单项严格 OpenSpec `6493AB6A082F8B086A78CA77F32CE7D3DFD01A9F0E3F4FFCC273E571D1E37E89`，实际双 EOF、自然归零。规范来自同一已核对改动的文档候选，没有为文档重复编译。

不启用普通构建的原生 deadline 默认路径。只做受影响 Windows 局部验证；未做整仓、正式 72 小时、真实 MSI 或跨平台，不用 GitHub Actions。PLAN 总估算 79.30%，Windows 核心能力估算 99.98%，完整基础契约 7/25。
