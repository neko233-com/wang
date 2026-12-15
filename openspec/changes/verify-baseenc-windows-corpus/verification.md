# W50 · Base32 与 Base64 的 Windows 局部记录

Foshan，2026-12-15，Windows x64 MSVC。实测输入来自 `30f174c49582a19e6f45b16a2cc1a4823f037782`，直接父提交是 [W49 实测源码](../align-json-i64-coercion/verification.md) `b9456c7136172dece00e51e697a650cb8585b0a3`。两者之间只有本组规格文件和 [Wang 夹具](../../../tests/fixtures/baseenc-vectors.wang)，未改编码库或构建链。复用了 W49 冻结的默认 CLI 和依赖清单，未再次构建 CLI 或运行时。

## 实测

- 已核对 CLI 内嵌的 [baseenc](../../../crates/wang-core/stdlib/baseenc.wang) 源码与[独立参考及门禁](validation.md)所列输入相同。新夹具格式检查通过，原五项测试 VM 和严格原生各 5/5；无跳过、不支持或回退。
- 四套字母表（Base64、Base64URL、Base32、Base32hex）各测试带填充和不带填充两种模式。每种模式 19 个输入，包括空串、ASCII、UTF-8、二进制前缀和全部字节。编码与独立位串参考逐字节比较，解码直接读取基准拼写，不以自身编码结果作唯一判断。每路均输出 152 行、6064 字节。
- 每路同一夹具内另有 96 个预期的值级拒绝：32 个窗口或预算错误、16 个字符或长度错误、48 个尾位或填充错误。核对返回码、绝对偏移、无部分结果和输入不变。这是原程序内部断言，不是 96 个失败进程。
- [库存示例](../../../examples/inventory_code.wang)保留原源码与内置导入，三路分别得到 `-_8\n7P7Q====\n`（13 字节）。两个入口均运行源码 VM、无源码 ABI 2 冷包和真实自链接 AMD64 PE，分别与独立参考比较。每份归档只有入口和 baseenc 两模块；冷目录只放归档，使用独立空 Wang 主目录，stderr 仅有安装通知。
- 首次静态预检有参数位置错误，仅修正只读预检；真实命令各执行一次。变更 `verify-baseenc-windows-corpus` 和 `stdlib-baseenc` 严格校验均通过。15 个 Job（格式 1、测试 2、两个入口各 5、规范 2）在执行前登记，各限 30 秒，均退出 0、自然归零并完成等待回收，无强制停止。

## 可复核的 SHA-256

| 产物 | 八种模式夹具 | 库存示例 |
|---|---|---|
| 三路 stdout 及各自参考 | `1EBB061BCA70631C91AABA7B6B48BC53F5A94F55D6A2C9D32E79EE733F12A3B9` | `2E71C719B47FC418255526A01AB2B7C7E0B7C503B2EE9418D31B5A69AF856D4D` |
| ABI 2 冷包 | `26DEFBB1DFF9B62277CCB9F5E0CDE8A955BC8353501CCAB0963F676E95708711` | `4C7C54CE5180B78AEBDE26F23AC49C3734D4E9E60A80E1FBB4BF66DB19959FF7` |
| 自链接 PE | `85BFF046F3C8692C366D84CD823FFEF8227AEDF23C9F657E4A9D09199E41F76B` | `C1AF6C8D9D02572AAE9665AFE43FA1F9F0A2D738DBF93338DF1AD8E3C84E239B` |
| 原生包清单 | `235E33325AFEC4A80BBDB6756A94C7C90B9549361C3A98AA10754B3BEF95D0FB` | `6AD91D93659A05841AD9A5A2C6169B612800E8AA8DE1297EB5B7C77A1B3AB62E` |

本机收据：`final.json` 的 SHA-256 为 `85113A14ADF381B37CB92B765C41A807CA788E09347D3AF5B4D5E1D900C0A27C`，99 项索引 `index.json` 为 `211579F27C6AD3CB38E388AEA198A454F8AEFFB3D7DA14AF1D829BDAC0D2C16A`。只证明上述 Windows 字节编码和消费者，不证明包别名授权、模块裁剪、性能、发布流程或其他平台。
