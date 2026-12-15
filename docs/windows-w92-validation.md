# W92 Windows 局部验收

- Foshan / Windows x64 MSVC。基础 `9988ce01eab15d18e5e51ace2f37ce7475982eca`；CLI、首次 AOT 基准组及应用源 `f0db02dd92a897ad1b035bd0e4338e8c194e19fb`（树 `da080710ec2fbfb2518bf32265daba9bec7161b7`）。后续专测私有任务计划的夹具修正 `832ab90c6b4246cf49e9b91ea447625fdfdbdb44`（树 `2dfb510db149e085d5aeabb3f50b80e2222ab069`），只在受 Windows 测试条件保护的 Rust 模块更改一个 Wang 测试参数，不改变产品代码，不重编 CLI。
- 本机锁定离线 Cargo，两编译 jobs；此次只构建 CLI 和选中的 AOT 库测试，不构建 Host/Embed，也没有 GitHub Actions。CLI SHA-256 `C812D3E7B9297C3AB22DF83290513CE28A451A19E58E52153B25A2BA395D9621`。首次构建仅单独回收已核验的同 Job 编译辅助进程，不作自然退出；独立暖确认实际自然归零，177 条编译产物事件均复用，三单位及构建脚本实物未重编。确认收据 `EF2E4C961ABAD160AE6BC309D3E39254A5E68961855A327B086F6B4A89E2C5CB`。

| 精确范围 | 实际结果 |
|---|---|
| Win64 默认共享标量 `while` | 四项 Rust 定向断言通过。正例确认默认编译器确实生成已验证寄存器 CFG 的操作，并核对条件真假、只在进入循环体时轮询取消、`continue`、`break` 和提前返回。含调用或除法、嵌套、缺实际回边及选择性原生测试保持原结构化路径。 |
| 同一 Wang 夹具三路输出 | `wang run main.wang`、真实打包后只含 ABI2 的目录中 `wang run app.wanglib`，以及 `wang build main.wang --no-plugins -o native` 后在空目录直接执行的 AMD64 PE，得到同一 4 行 11 字节输出 `41BEC71E5277909D617D636FBC148C6970DA2C958A6155F4BD5B5B25770493FD`。ABI2 仅一份内含源码，无包边或必需包；SHA-256 `E22E80E9C2D28E78CEA66B9AC43CAE4BFEF112984C0B0893AE8BDEABA6706F8A`。独立 PE `38C9D6D6A98A617E3C60280D805927EA1622247F9022B61A8CBA6D7FB0AD9B77`。五个实际 Job 执行前纳管、退出 0、双流结束且无强制清理，自然归零。总收据 `52DCA7A9F756889709E5EFE9DBCFD22D33EBD4B89C5CFEE7ED002A57F7C38961`。 |
| 普通任务参数交接的私有计划 | 两项数据测试分别验证受检标量/Arc 参数的固定槽位与逆序撤销持有、以及未经证明形状不获得授权。首次六项中的五项通过，唯一私有正例以未定宽字面量请求有类型的计划，真实测试进程返回 101；原 Job `7B627771371EF06DF704D7D6BAA0818D9825BD587B96EF6C43FEF6F151676339` 留存。改用已有明确的 `int64` 局部后，仅复验该项并自然通过；修正收据 `C00FA065B534A315EEB90EFCE86DAADD6911A154881E3E8F5461CFDE81428AB9`。五项已通过用例及应用均不重跑。 |

任务计划尚未启用新的启动、清理、终态或回收行为。不宣称完成完整共享 IR 或任务契约；完整契约仍为 7/25。未进行 Windows 全量、实际安装/升级/回滚、正式长稳或其他平台验收。
