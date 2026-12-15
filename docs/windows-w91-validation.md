# W91 Windows 局部验收

- Foshan / Windows x64 MSVC。基础为 `a3c753cfa374d9a999123eadb743e298525d6557`。编译、Rust 用例和局部 OpenSpec 的产品提交为 `099f987f8564fe50ae35de44739374b67724d0d9`；三路运行使用夹具修正提交 `cf992f04f1cb8a1276ab516ce34ba1acd545e0df`，树 `f67ee49f40aa95856bf205d7fefd227031d987f5`。后者只改一个测试夹具的五条断言，编译输入及规范未变，沿用已核定的同一 CLI，并未在夹具修正后重编或重跑 Rust。
- CLI SHA-256：`EF369EE52633FD8A9C8CC96B6197BB7F16234325F4E7C0B969F0D201A7FFCB6D`。本机 Cargo 锁定、离线、每次最多两个编译 jobs；没有 GitHub Actions。构建的唯一同 Job MSVC 辅助进程经核验后单独清理，不算自然退出。随后独立暖确认正常退出、双流结束、自然归零，五个编译单元均复用，产物未重编；确认收据 `EC4326FB698E6147A942D73AF0AC2DFA6EDC2D8E92FF5ABB57B29A0EE72AD168`。

## 实测

| 范围 | 实际结果 | SHA-256 |
|---|---|---|
| 源码 VM、无松散源码的冷 ABI2、独立 Win64 PE | 同一个 SoA 浮点点积夹具，三路 20 行、76 字节完全相同。验证浮点结果、错误顺序、原输入位型、异标签比较、带符号零相等和 NaN 不等。两份 PE 均为真实 AMD64、自链接、不加载插件，各在空运行目录执行。 | 标准输出 `F69315ED103A01112B5EE825642E27B7AF65E6DC9C25C244DE53A4EC19B3A980` |
| 新 ABI2 与新 PE | `wang build-lib main.wang -o app.wanglib`、在仅含包的目录中 `wang run app.wanglib`，另以 `wang build main.wang --no-plugins -o native` 生成并独立运行；四份源码及四条包边核对一致，必需包为 soa、soa_float、binary、Simd，权限表为空。 | ABI2 `99D00675DB3B42D4BBDEA34E30366076DAD54A579B87BB6D2F50CA5554BD6C1B`；PE `19FAB02D4413387357E2C568B5ECB5C6ADE8EF0E33C2D589273CA45867DCC662` |
| 原 `dot_bits` | 用新 CLI 重建未经修改的旧示例并实际运行 Win64 PE，25 行、155 字节逐字节匹配历史金样；未重复执行旧示例的 VM 和 ABI2。 | 标准输出 `3D0FAADEBAC6B8328BB26DF71EBB0F252E93E1831C32252333CEC0A9510DB897` |
| Rust Core 3 项 | 两项 binary32 Result 核对载体、类型传播及拒绝其他形状和所有权扩大；一项现有 Float Option 用例核对兼容性。三个精确测试均返回 0、双流结束、自然归零。 | Result 收据 `9C2E39115C6A255593F27F98D2B6105AA72AC0F93AFA1952D412C1BC3A463A35`；Option 收据 `24AD82D459E7AEB5C86E50C1263A5D3C6320099E946F38C01AF2BE136DBBE978` |
| 局部 OpenSpec | 仅运行 `openspec validate --type change --strict return-checked-binary32-scores` 并核对规范新增要求与主规范对应内容一致；不宣称跑了整仓 OpenSpec。 | Job `12A1EB3B019FD4F581A814A638E445D8250F56EC41D79F7C28AA3A373A183288` |

七个应用相关进程均在运行前纳入各自 Windows Job，退出码 0、双流结束、自然归零。冷包 stderr 仅为四模块装载提示，其余应用执行 stderr 为空。完整应用收据：`599688445DEC27E861BEEF8867C85E8719DDCDFBF2DE0F3053A8FDB717E25A56`。

首个源码夹具曾把 Result 直接传入通用断言，实际产生 5 条 `E_RESULT_CONTEXT`，其余阶段当时没有启动。改成对 `==`/`!=` 的布尔结果作断言，保留编译器的拒绝边界和原输出；首轮失败记录 `2686E9963FCFA4EEEA2E528BFA4CA703E292A3F3787E2A1B0EE50C2F379E56B7` 独立保留。首次规范包装器在校验器恢复前终止，实际校验只运行一次。

不扩大其他 Result 布局、载荷所有权、公开 ABI 或旧编译器兼容性。完整契约仍为 7/25；未运行全量、MSI 安装/升级/回滚、正式长稳或其他平台验收。
